// Shows the built page through the local server, whose rules for the page are
// stricter than those of a file or of the site.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright-core";
import { Refusal, type Api } from "./local-api.ts";
import type { Result } from "./local-command.ts";
import { commit, fakeGitHub, withServer } from "./local-github-test.ts";
import { createApi } from "./local-hosts.ts";
import { fakeBitbucket, signedIn } from "./local-bitbucket-test.ts";
import { serve } from "./local-server.ts";

const html = await readFile(
  new URL("./dist/index.html", import.meta.url),
  "utf8",
);
const files = {
  "bank.qed":
    '@location("Bank.java")\nmodel "Bank"\nvar n: 0..1 = 0\naction pay:\n    n = 1 - n\nexpect "small": always n < 2',
  "Bank.java": "class Bank { void pay() {} }",
};
const { answer } = fakeGitHub(files);
const cloud = fakeBitbucket(files);

// A page on a server that it does not fit names the way out.
{
  const other = html.replace("<html ", '<html data-local="1" ');
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage();
    page.setDefaultTimeout(10_000);
    await page.setContent(other);
    await page.click("#openRepo");
    await page.locator("#repo").getByText("run git pull").waitFor();
    // A short address would mean a stranger's repository on GitHub.
    await page.keyboard.press("Escape");
    await page.evaluate(() => {
      location.hash = "#repo=bitbucket.org%2Fa%2Fb%40x";
    });
    const refused = page.locator("#repoStatus").getByText("cannot open repos");
    await refused.waitFor();
    assert.equal(await page.inputValue("#repoAddress"), "bitbucket.org/a/b@x");
    await page.click("#repoOpen");
    await refused.waitFor();
  } finally {
    await browser.close();
  }
}

await withServer(answer, (upstream) =>
  withServer(cloud.answer, async (cloudUpstream) => {
    let signIn: Result = "failed";
    let slow = 0;
    let trouble: Refusal | undefined;
    let twg: Result = "failed";
    const hosts = createApi(
      async (program) => {
        const answer = program === "twg" ? twg : signIn;
        await new Promise((resolve) => setTimeout(resolve, slow));
        return answer;
      },
      { github: upstream, bitbucket: cloudUpstream },
    );
    const api: Api = (path, asked, signal) =>
      trouble ? Promise.reject(trouble) : hosts(path, asked, signal);
    const { server, address } = await serve(html, 0, api);
    const browser = await chromium.launch({
      channel: "chrome",
      headless: true,
    });
    try {
      const page = await browser.newPage();
      page.setDefaultTimeout(10_000);
      const problems: string[] = [];
      page.on("console", (message) => {
        if (message.type() === "error") problems.push(message.text());
      });
      page.on("pageerror", (error) => {
        problems.push(error.message);
      });
      await page.goto(address);
      const account = page.locator("#account");
      const status = page.locator("#repoStatus");
      const open = async (repo: string) => {
        await page.fill("#repoAddress", repo);
        await page.click("#repoOpen");
      };

      // Signed out, then in, without a new start.
      await page.click("#openRepo");
      await account.getByText("run gh auth login in a terminal").waitFor();
      await open("a/b");
      await status.getByText("No public repository a/b. To open").waitFor();
      signIn = { output: "secret" };
      await account.getByRole("button", { name: "Check again" }).click();
      await account.getByText("Signed in as mira with gh.").waitFor();
      // Opening again is enough as well, and the line above follows.
      signIn = "failed";
      await page.keyboard.press("Escape");
      await page.click("#openRepo");
      await account.getByText("run gh auth login in a terminal").waitFor();
      signIn = { output: "secret" };
      await open("a/typo");
      await status.getByText("No repository a/typo that your").waitFor();
      await account.getByText("Signed in as mira with gh.").waitFor();
      signIn = { output: "ended" };
      await page.keyboard.press("Escape");
      await page.click("#openRepo");
      await account.getByText("does not accept the sign-in of gh").waitFor();
      signIn = { output: "secret" };
      await open("a/b");
      await status.getByText("1 model in a/b").waitFor();
      await account.getByText("Signed in as mira with gh.").waitFor();
      await open("a/b@gone");
      await status.getByText("no branch, tag or commit gone").waitFor();
      trouble = new Refusal(
        403,
        "Approve gh at https://github.com/orgs/x/sso?a",
      );
      await open("a/b");
      const link = status.locator("a");
      await link.waitFor();
      assert.equal(
        await link.getAttribute("href"),
        "https://github.com/orgs/x/sso?a",
      );
      trouble = undefined;
      // Chrome reports each refused question. Those were meant.
      assert.ok(problems.every((text) => /status of 4\d\d/.test(text)));
      problems.length = 0;
      await open("https://github.com/a/b/blob/feature/x/bank.qed");

      // The checker and the source finder each run in a worker with WebAssembly.
      await page.locator("#filename").getByText("bank (2)").waitFor();
      await page.locator("#badge").getByText("All passed").waitFor();
      await page.locator("#bindings").getByText("1 of 1 found").waitFor();
      // A link that others can open, without the key of this Studio.
      await page
        .context()
        .grantPermissions(["clipboard-read", "clipboard-write"]);
      await page.locator("#files .chosen button").last().click();
      await page.click("#copyOrigin");
      await page.locator("#toast").waitFor();
      assert.equal(
        await page.evaluate(() => navigator.clipboard.readText()),
        "https://github.com/a/b/blob/" + commit + "/bank.qed",
      );
      await page.evaluate(() => document.fonts.ready);
      assert.ok(await page.evaluate(() => document.fonts.check("13px Inter")));
      assert.ok(
        problems.every((text) => text.includes("status of 422")),
        problems.join("\n"),
      );
      problems.length = 0;
      const reached = await page.evaluate(() =>
        fetch("https://api.github.com/").then(
          () => true,
          () => false,
        ),
      );
      assert.equal(reached, false);
      assert.match(problems.join(), /github\.com.*Content Security Policy/s);

      // A link closes the dialog and opens it again at once.
      slow = 300;
      await page.click("#openRepo");
      await page.evaluate(() => {
        location.hash = "#repo=a%2Fb";
      });
      await status.getByText("1 model in a/b").waitFor();
      await account.getByText("Signed in as mira").waitFor();
      slow = 0;
      // A file that was in the list is not simply missing.
      trouble = new Refusal(404, "");
      await page.locator("#repoList button").last().click();
      await status.getByText("GitHub does not show bank.qed to you").waitFor();
      trouble = new Refusal(
        403,
        "Approve at https://github.com/orgs/x/sso?a=B",
      );
      await page.locator("#repoList button").last().click();
      await status.getByText("Approve at").waitFor();
      assert.match((await link.getAttribute("href")) ?? "", /a=B$/);
      await page.keyboard.press("Escape");

      // Bitbucket has the same dialog, with a sign-in of its own.
      trouble = undefined;
      await page.click("#openRepo");
      await status.getByText("1 model in a/b").waitFor();
      await page
        .getByRole("button", { name: "Bitbucket", exact: true })
        .click();
      assert.equal(await page.locator("#repoModels").isVisible(), false);
      await account.getByText("on Bitbucket, run twg login").waitFor();
      await open("a/b");
      await status.getByText("To open repositories on Bitbucket").waitFor();
      twg = signedIn();
      await open("a/b@gone");
      await status.getByText("no branch, tag or commit gone").waitFor();
      await account.getByText("Signed in as Mira K with twg.").waitFor();
      problems.length = 0;
      await open("https://github.com/a/b");
      await status.getByText("1 model in a/b").waitFor();
      await account.getByText("Signed in as mira with gh.").waitFor();
      await open("https://bitbucket.org/a/b/src/feature%2Fx/bank.qed");
      // GitHub has the same file, which is open already.
      await page.locator("#fileStatus").getByText("From Bitbucket").waitFor();
      await page.locator("#badge").getByText("All passed").waitFor();
      await page.locator("#bindings").getByText("1 of 1 found").waitFor();
      await page.locator("#files .chosen button").last().click();
      await page.click("#copyOrigin");
      await page.locator("#toast").getByText("version on Bitbucket").waitFor();
      assert.equal(
        await page.evaluate(() => navigator.clipboard.readText()),
        "https://bitbucket.org/a/b/src/" + commit + "/bank.qed",
      );
      assert.deepEqual(problems, []);
      // A short address keeps its site when the dialog opens again.
      await page.click("#openRepo");
      await status.getByText("1 model in a/b").waitFor();
      assert.equal(
        await page.locator("#repoHost [aria-pressed=true]").textContent(),
        "Bitbucket",
      );
      await page.keyboard.press("Escape");

      server.closeAllConnections();
      await new Promise((done) => server.close(done));
      await page.click("#openRepo");
      await open("a/b");
      await status.getByText("Studio has stopped on your computer").waitFor();
      // Another Studio at the same address has another key.
      const next = await serve(html, Number(new URL(address).port), api);
      try {
        await status.evaluate((element) => {
          element.textContent = "";
        });
        await open("a/b");
        await status.getByText("Studio has stopped on your computer").waitFor();
      } finally {
        next.server.closeAllConnections();
        next.server.close();
      }
    } finally {
      await browser.close();
      server.close();
    }
  }),
);
