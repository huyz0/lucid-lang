import assert from "node:assert/strict";
import type { Page, Route } from "playwright-core";
import { testWalkWithFiles } from "./debugger-test.ts";
import {
  linkTo,
  modelFolders,
  pageOf,
  parseAddress,
  resolvePath,
  type Repo,
} from "./github.ts";

/** A folder as deep as they get in Java, without a place to wrap. */
const deep =
  "services/pointofsaleterminals/src/main/java/com/example/enterprise/pointofsaleterminals/registers/implementation";
const commit = "0123456789abcdef0123456789abcdef01234567";
const at = { host: "github", owner: "a", name: "b" } as const;
assert.deepEqual(parseAddress(" a/b "), at);
assert.deepEqual(parseAddress("a/b.git"), at);
assert.deepEqual(parseAddress("a/b@v1/x"), { ...at, ref: "v1/x" });
assert.deepEqual(parseAddress("github.com/a/b"), at);
assert.deepEqual(parseAddress("https://www.github.com/a/b/"), at);
assert.deepEqual(parseAddress("https://github.com/a/b/issues/3"), at);
for (const [view, version] of Object.entries({
  "tree/v1/x": { rest: ["v1", "x"] },
  "blame/main/x.qed": { rest: ["main", "x.qed"] },
  "raw/refs/heads/main/x.qed": { rest: ["refs", "heads", "main", "x.qed"] },
  "commits/main": { rest: ["main"] },
  commits: {},
  tree: {},
  ["commit/" + commit]: { ref: commit },
  "releases/tag/v1/x": { ref: "v1/x" },
  releases: {},
}))
  assert.deepEqual(parseAddress("github.com/a/b/" + view), {
    ...at,
    ...version,
  });
assert.deepEqual(
  parseAddress("https://github.com/a/b/blob/main/my%20specs/x.qed#L3"),
  { ...at, rest: ["main", "my specs", "x.qed"] },
);
const there = { ...at, host: "bitbucket" };
assert.deepEqual(parseAddress("a/b", "bitbucket"), there);
assert.deepEqual(parseAddress("github.com/a/b", "bitbucket"), at);
assert.deepEqual(parseAddress("Bitbucket.org/a/b@v1/x"), {
  ...there,
  ref: "v1/x",
});
for (const same of ["bitbucket.org/a/b", "https://me@bitbucket.org/a/b.git"])
  assert.deepEqual(parseAddress(same), there);
for (const [view, version] of Object.entries({
  "src/feature%2Fx/my%20specs/x.qed#lines-3": {
    rest: ["feature/x", "my specs", "x.qed"],
  },
  ["src/" + commit + "/x.qed?at=feature%2Fx"]: { rest: [commit, "x.qed"] },
  "src/": {},
  "annotate/main/x.qed": { rest: ["main", "x.qed"] },
  "raw/main/x.qed": { rest: ["main", "x.qed"] },
  ["history-node/" + commit + "/x.qed"]: { rest: [commit, "x.qed"] },
  "branch/feature/x": { ref: "feature/x" },
  "commits/": {},
  ["commits/" + commit]: { ref: commit },
  "commits/branch/feature/x": { ref: "feature/x" },
  "commits/tag/v1": { ref: "v1" },
  "pull-requests/7": {},
}))
  assert.deepEqual(parseAddress("https://bitbucket.org/a/b/" + view), {
    ...there,
    ...version,
  });
for (const bad of [
  "",
  "a",
  "a/b/c",
  "../b",
  "a/..",
  "https://gitlab.com/a/b",
  "https://github.com.evil.test/a/b",
  "https://github.com/a",
  "github.com/a",
  "bitbucket.org/a@x",
  "git@bitbucket.org:a/b.git",
  "https://github.com/a/%2e%2e%2fuser",
  "https://github.com/a/%zz",
])
  assert.equal(parseAddress(bad), null, bad);

assert.equal(resolvePath("specs/bank.qed", "simple.qed"), "specs/simple.qed");
assert.equal(resolvePath("specs/bank.qed", "../src/./a"), "src/a");
assert.equal(resolvePath("bank.qed", "../src"), null);
assert.equal(resolvePath("specs/bank.qed", "../../src"), null);
assert.equal(resolvePath("specs/bank.qed", "/src"), null);
assert.equal(resolvePath("specs/bank.qed", "..\\src"), null);

const repo: Repo = {
  ...at,
  ref: "main",
  commit,
  files: new Map(
    [
      "tests/t.qed",
      "z/z.qed",
      "top.qed",
      "vendor/v.qed",
      "z/target/t.qed",
      "z/a.QED",
      "z/a.rs",
    ].map((path) => [path, 1]),
  ),
  links: new Set(),
  partial: false,
  texts: new Map(),
};
assert.deepEqual(modelFolders(repo), [
  ["", ["top.qed"]],
  ["z", ["z/z.qed", "z/a.QED"]],
  ["tests", ["tests/t.qed"]],
]);
assert.equal(
  pageOf({ repo, path: "a b/#1.qed" }, 7),
  "https://github.com/a/b/blob/" + commit + "/a%20b/%231.qed#L7",
);

assert.equal(
  pageOf({ repo: { ...repo, host: "bitbucket" }, path: "a b/#1.qed" }, 7),
  "https://bitbucket.org/a/b/src/" + commit + "/a%20b/%231.qed#lines-7",
);

/** Answers for GitHub, so that the tests neither need nor load it. */
export async function testRepositories(page: Page) {
  const simple =
    'model "simple"\nvar n: 0..2 = 0\naction Up:\n    when n < 2\n    n += 1\ndone when n == 2';
  const texts: Record<string, string> = {
    "specs/simple.qed": simple,
    "specs/detailed.qed":
      simple.replace("simple", "detailed") + '\nrefines "simple.qed"',
    "specs/lib/counter.qed": 'use "../simple.qed" as Inner',
    "specs/modules.qed": 'use "lib/counter.qed" as Lib\n' + simple,
    "specs/broken.qed": simple + '\nrefines "../../secret.qed"',
    "specs/<img src=x>.qed": simple,
    "src/Bank.java":
      "package shop;\nclass Bank {\n    boolean pay() { return true; } // <img src=x>\n}\n",
    // Parsers need more memory for this than for the other files together.
    "src/Large.java":
      "package shop;\nclass Large { // unlike Bank\n" +
      Array.from(
        { length: 4000 },
        (_, i) => "    int m" + i + "() { return " + i + "; }\n",
      ).join("") +
      "}\n",
    [deep + "/Till.java"]: "class Till { void pay() {} }",
    "specs/deep.qed":
      '@location("../' +
      deep +
      '")\nmodel "Till"\nvar n: 0..1 = 0\naction pay:\n    n = 1 - n',
    "specs/slow.qed":
      '@location("../slow")\nmodel "Bank"\nvar n: 0..1 = 0\naction pay:\n    n = 1 - n',
    ...Object.fromEntries(
      Array.from({ length: 30 }, (_, i) => [
        "slow/F" + i + ".java",
        i ? "class F" + i + " {}" : "class Bank { void pay() {} }",
      ]),
    ),
    // Each package is looked up by itself.
    "specs/rounds.qed":
      'model "Rounds"' +
      "\nvar n: 0..1 = 0" +
      ["one", "two"]
        .map(
          (name) =>
            '\n@location("../rounds/' +
            name +
            '", package="' +
            name +
            '")\n@bind("Host")\nactor ' +
            name.toUpperCase() +
            ":\n    action go:\n        n = 1 - n",
        )
        .join(""),
    ...Object.fromEntries(
      Array.from({ length: 80 }, (_, i) => {
        const name = i % 2 ? "two" : "one";
        return [
          "rounds/" + name + "/H" + i + ".java",
          "package " + name + "; class H" + i + " {}",
        ];
      }),
    ),
    ...Object.fromEntries(
      Array.from({ length: 70 }, (_, i) => [
        "more/G" + i + ".java",
        "class G" + i + " {}",
      ]),
    ),
    "specs/bound.qed":
      '@location("../src")\nmodel "Bank"\nvar n: 0..1 = 0\naction pay:\n    when n == 0\n    n = 1\naction refund:\n    when n == 1\n    n = 0',
    "specs/wide.qed":
      '@location("../lots")\nmodel "Bank"\nvar n: 0..1 = 0\naction pay:\n    n = 1 - n',
    ...Object.fromEntries(
      Array.from({ length: 61 }, (_, i) => [
        "lots/F" + i + ".java",
        i ? "class F" + i + " {}" : "class Bank { void pay() {} }",
      ]),
    ),
    "tests/lfs.qed": "version https://git-lfs.github.com/spec/v1\noid 1",
  };
  const listed = Object.entries(texts);
  texts["specs/unlisted.qed"] = simple;
  const requests: string[] = [];
  let limited = false,
    broken = false,
    failing = false;
  const cors = {
    "access-control-allow-origin": "*",
    "access-control-expose-headers": "x-ratelimit-remaining, x-ratelimit-reset",
  };
  const answer = async (route: Route) => {
    const url = new URL(route.request().url());
    const path = decodeURIComponent(url.pathname);
    requests.push(path);
    if (broken) return route.abort();
    const reply = (status: number, body: string, headers = {}) =>
      route.fulfill({ status, body, headers: { ...cors, ...headers } });
    if (limited)
      return reply(403, "{}", {
        "x-ratelimit-remaining": "0",
        "x-ratelimit-reset": "1700000000",
      });
    // GitHub reads a plain slash here as the start of something else.
    if (url.pathname.split("/").length > 6 && path.includes("/commits/"))
      return reply(404, "{}");
    if (path.startsWith("/repos/a/b/commits/"))
      return ["HEAD", "main", "feature/x"].includes(path.slice(19))
        ? reply(200, commit)
        : reply(422, "{}");
    if (path === "/repos/a/b/git/trees/" + commit)
      return reply(
        200,
        JSON.stringify({
          truncated: true,
          tree: [
            { path: "specs", mode: "040000", type: "tree" },
            { path: "specs/link.qed", mode: "120000", type: "blob", size: 9 },
            ...listed.map(([file, text]) => ({
              path: file,
              mode: "100644",
              type: "blob",
              size: text.length,
            })),
          ],
        }),
      );
    const text = texts[path.replace("/a/b/" + commit + "/", "")];
    if (failing) {
      if (path.endsWith("/F1.java")) return reply(500, "");
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    return text === undefined ? reply(404, "{}") : reply(200, text);
  };
  await page.route("https://api.github.com/**", answer);
  await page.route("https://raw.githubusercontent.com/**", answer);

  const status = page.locator("#repoStatus");
  const filename = page.locator("#filename");
  const start = page.url().replace(/#.*$/, "");
  await page.goto("about:blank");
  await page.goto(start);
  await page.waitForSelector(".node", { state: "attached" });
  // Nothing is asked of GitHub until the reader wants a repository.
  assert.equal(requests.length, 0);

  await page.click("#openRepo");
  await page.fill("#repoAddress", "nonsense");
  await page.click("#repoOpen");
  await status.getByText("Enter owner/name").waitFor();
  await page.fill("#repoAddress", "a/private");
  await page.click("#repoOpen");
  await status.getByText("No public repository a/private").waitFor();
  await page.fill("#repoAddress", "a/b@gone");
  await page.click("#repoOpen");
  await status.getByText("no branch, tag or commit gone").waitFor();
  await page.fill("#repoAddress", "a/b");
  await page.press("#repoAddress", "Enter");
  await status.getByText("12 models in a/b").waitFor();
  assert.match(await status.innerText(), /left out part of the list/);
  assert.equal(await page.locator("#repo img").count(), 0);
  assert.deepEqual(await page.locator("#repoList b").allInnerTexts(), [
    "specs",
    "specs/lib",
    "tests",
  ]);
  await page.fill("#repoFilter", "DETAIL");
  assert.equal(await page.locator("#repoList button").count(), 1);
  await page.press("#repoFilter", "Enter");
  await page.screenshot({ path: "dist/repo.png" });
  await page.locator("#repoList button").click();
  await filename.getByText("detailed.qed", { exact: true }).waitFor();
  await page.locator("#badge").getByText("All passed").waitFor();
  assert.match(
    await page.innerText("#results"),
    /each step is a step of simple\.qed/,
  );
  assert.equal(await page.innerText("#fileStatus"), "From GitHub");
  assert.equal(
    requests.filter((r) => r.endsWith("/specs/simple.qed")).length,
    1,
  );

  // The debugger reads the same files.
  await page.click("#debugTab");
  const panel = page.locator("#debugger");
  await panel.getByRole("button", { name: "Choose every step" }).click();
  await panel.locator("[data-command=next]").click();
  await panel.locator(".debugHead b").getByText("1. Up").waitFor();
  await panel.locator("[data-command=stop]").click();
  await page.click("#buildTab");

  // The list is still there, and an edited model is not replaced.
  await page.click("#editor .cm-content");
  await page.keyboard.press("Control+Home");
  await page.keyboard.insertText("# mine\n");
  const before = requests.length;
  await page.click("#openRepo");
  await page.locator("#repoList button").getByText("detailed.qed").click();
  await page.getByText("Already open.", { exact: false }).waitFor();
  assert.match(await page.innerText("#editor .cm-content"), /# mine/);
  assert.equal(requests.length, before);

  await page.click("#files .chosen button:last-child");
  assert.match(
    await page.innerText("dialog"),
    /a\/b at 0123456, specs\/detailed\.qed/,
  );
  await page.click("#close");

  await page.click("#openRepo");
  await page.locator("#repoList button").getByText("lfs.qed").click();
  await status.getByText("Git LFS").waitFor();
  await page.locator("#repoList button").getByText("<img src=x>").click();
  await filename.getByText("<img src=x>.qed", { exact: true }).waitFor();
  assert.equal(await page.locator("img").count(), 0);

  // An address of a file on a branch with a slash in its name.
  await page.click("#openRepo");
  await page.fill(
    "#repoAddress",
    "https://github.com/a/b/blob/feature/x/specs/broken.qed",
  );
  await page.click("#repoOpen");
  await filename.getByText("broken.qed", { exact: true }).waitFor();
  await page
    .locator("#results")
    .getByText("outside the repository", { exact: false })
    .first()
    .waitFor();

  // GitHub shortened the list, so a file outside it may still be there.
  await page.click("#openRepo");
  assert.equal(await page.inputValue("#repoAddress"), "a/b@feature/x");
  await page.fill(
    "#repoAddress",
    "https://github.com/a/b/blob/main/specs/unlisted.qed",
  );
  await page.click("#repoOpen");
  await filename.getByText("unlisted.qed", { exact: true }).waitFor();
  await page.click("#openRepo");
  await page.fill(
    "#repoAddress",
    "https://github.com/a/b/blob/main/specs/absent.qed",
  );
  await page.click("#repoOpen");
  await status.getByText("there is no specs/absent.qed").waitFor();
  // A path cannot climb into another repository under the name of this one.
  for (const path of [
    "../../../evil/c/main/x.qed",
    "specs//x.qed",
    "./x.qed",
  ]) {
    requests.length = 0;
    await page.evaluate((model) => {
      location.hash = new URLSearchParams({ repo: "a/b", model }).toString();
    }, path);
    await status.getByText("there is no " + path).waitFor();
    assert.deepEqual(requests, [
      "/repos/a/b/commits/HEAD",
      "/repos/a/b/git/trees/" + commit,
    ]);
  }
  await page.click("#close");

  // Annotations are followed to the source at the same commit.
  const bindings = page.locator("#bindings");
  const reads = (name: string) =>
    requests.filter((r) => r.endsWith(name)).length;
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main&model=specs/bound.qed";
  });
  await bindings.getByText("1 of 2 found").waitFor();
  assert.match(await bindings.innerText(), /Bank\.pay in src\/Bank\.java:3/);
  assert.match(await bindings.innerText(), /Missing method Bank\.refund\./);
  assert.match(await bindings.innerText(), /compares names only/);
  // The checks keep their full height above the bindings.
  assert.ok(
    await page.evaluate(() => {
      const [results, below] = ["results", "bindings"].map((id) =>
        document.getElementById(id)?.getBoundingClientRect(),
      );
      const rows = document.querySelector("#results button:last-of-type");
      return (
        results &&
        below &&
        rows &&
        rows.getBoundingClientRect().bottom <= below.top &&
        results.bottom <= below.top
      );
    }),
  );
  assert.equal(reads("/src/Bank.java"), 1);
  assert.equal(reads("/lots/F1.java"), 0);
  await page.screenshot({ path: "dist/bindings.png" });
  await bindings.getByText("Bank.pay in").click();
  assert.match(await page.innerText("#sourceView .found"), /boolean pay/);
  assert.match(
    (await page.locator("#sourceView a").getAttribute("href")) ?? "",
    /\/blob\/0123456789[a-f0-9]+\/src\/Bank\.java#L3$/,
  );
  assert.equal(await page.locator("img").count(), 0);
  await page.click("#close");
  await bindings.getByText("refund", { exact: true }).click();
  await page.locator("#cursor").getByText("Ln 7").waitFor();
  // An edit is checked again without reading the file again.
  await page.keyboard.press("Control+End");
  await page.keyboard.insertText("\n@ignore\naction other:\n    n = n\n");
  await page.locator("#badge").getByText("passed").waitFor();
  await bindings.getByText("1 of 2 found").waitFor();
  assert.equal(reads("/src/Bank.java"), 1);
  // Bindings that may need many files wait for the reader.
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main&model=specs/wide.qed";
  });
  await bindings.getByText("any of 61 files").waitFor();
  assert.equal(reads("/lots/F1.java"), 0);
  await bindings.getByRole("button", { name: "Read 61 files" }).click();
  await bindings.getByText("1 of 1 found").waitFor();
  assert.equal(reads("/lots/F1.java"), 1);
  // That answer was for those files, not for all others.
  await page.keyboard.press("Control+Home");
  await page.evaluate(() => {
    const line = document.querySelector(".cm-line");
    if (line) getSelection()?.selectAllChildren(line);
  });
  await page.keyboard.insertText('@location("..")');
  await bindings.getByRole("button", { name: /^Read 1\d\d files/ }).waitFor();
  assert.equal(reads("/more/G1.java"), 0);

  // The question counts all files of a check, however many rounds it takes.
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main&model=specs/rounds.qed";
  });
  await bindings.getByRole("button", { name: "Read 80 files" }).click();
  await bindings.getByText("0 of 2 found").waitFor();

  // One failure ends the check at once, whatever the other files do.
  failing = true;
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main&model=specs/slow.qed";
  });
  await bindings.getByText("Not checked.").waitFor();
  await page.waitForTimeout(700);
  assert.match(await bindings.innerText(), /Not checked\./);
  assert.equal(reads("/slow/F9.java"), 0);
  failing = false;
  await page.click("#validate");
  await bindings.getByText("1 of 1 found").waitFor();

  // Long paths can be read in full, also on a phone.
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main&model=specs/deep.qed";
  });
  const place = bindings.getByText("Till.pay in");
  await place.waitFor();
  const wide = page.viewportSize();
  const inside = (selector: string) =>
    page.evaluate((selector) => {
      const box = document.querySelector(selector)?.getBoundingClientRect();
      return !!box && box.left >= 0 && box.right <= innerWidth;
    }, selector);
  await page.setViewportSize({ width: 390, height: 800 });
  const { scrolls, text } = await bindings.evaluate((panel) => {
    const range = document.createRange();
    range.selectNodeContents(
      panel.querySelector(".binding button:last-child") ?? panel,
    );
    return {
      scrolls: panel.scrollWidth > panel.clientWidth,
      text: range.getBoundingClientRect().left,
    };
  });
  assert.ok(!scrolls && text >= 0);
  await place.click();
  assert.ok(await inside("#close"));
  assert.ok(await inside("#sourceView a"));
  await page.click("#close");
  if (wide) await page.setViewportSize(wide);
  // Other models say nothing about source.
  await page.evaluate(() => {
    location.hash = "example=bank";
  });
  await filename.getByText("bank.qed", { exact: true }).waitFor();
  await bindings.waitFor({ state: "hidden" });

  // Links open a model without the dialog, and a list without a model.
  page.once("dialog", (d) => void d.accept());
  await page.goto("about:blank");
  await page.goto(start + linkTo({ repo, path: "specs/simple.qed" }));
  await filename.getByText("simple.qed", { exact: true }).waitFor();
  assert.equal(await page.locator("dialog").isVisible(), false);
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main";
  });
  await status.getByText("commit 0123456").waitFor();
  for (const width of [
    320, 351, 360, 381, 390, 430, 441, 461, 491, 501, 551, 581, 731, 768, 820,
    851, 951, 1440,
  ]) {
    await page.setViewportSize({ width, height: 900 });
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth,
    );
    assert.ok(wide <= width, "Page is " + wide + "px wide at " + width);
    // The link to the docs gives way only on the narrowest screens.
    assert.equal(await page.locator("#docs").isVisible(), width > 350);
  }

  // Trying a link again opens what it names, after a lost connection too.
  const retry = async (hash: string, box: string, file: string) => {
    broken = true;
    await page.evaluate((h) => {
      location.hash = h;
    }, hash);
    await status.getByText("Cannot reach GitHub").waitFor();
    assert.equal(await page.inputValue("#repoAddress"), box);
    broken = false;
    requests.length = 0;
    await page.click("#repoOpen");
    await filename.getByText(file, { exact: true }).waitFor();
  };
  await retry(
    "repo=https://github.com/a/b/blob/feature/x/specs/broken.qed",
    "a/b",
    "broken.qed",
  );
  assert.ok(requests.includes("/repos/a/b/commits/feature/x"));
  await retry(
    "repo=a/b&ref=feature/x&model=specs/detailed.qed",
    "a/b@feature/x",
    "detailed.qed",
  );
  assert.equal(requests[0], "/repos/a/b/commits/feature/x");
  await page.locator("#badge").getByText("All passed").waitFor();
  assert.equal(requests.at(-1), "/a/b/" + commit + "/specs/simple.qed");

  // A module can use a file that only the module names.
  await retry(
    "repo=a/b&ref=feature/x&model=specs/modules.qed",
    "a/b@feature/x",
    "modules.qed",
  );
  await page.locator("#badge").getByText("All passed").waitFor();
  assert.deepEqual(requests.slice(-2), [
    "/a/b/" + commit + "/specs/lib/counter.qed",
    "/a/b/" + commit + "/specs/simple.qed",
  ]);
  await testWalkWithFiles(page);

  // A newer link wins over a repository that is still loading.
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route("https://api.github.com/repos/a/slow/**", async (route) => {
    await held;
    await route.abort().catch(() => undefined);
  });
  await page.evaluate(() => {
    location.hash = "repo=a/slow&model=m.qed";
  });
  await status.getByText("Reading the list").waitFor();
  await page.evaluate(() => {
    location.hash = "example=bank";
  });
  await filename.getByText("bank.qed", { exact: true }).waitFor();
  assert.equal(await page.locator("dialog").isVisible(), false);
  release();
  await page.evaluate(() => {
    location.hash = "repo=a/b&ref=main";
  });
  await status.getByText("commit 0123456").waitFor();
  limited = true;
  await page.click("#repoOpen");
  await status.getByText("without signing in. Try again after").waitFor();

  await page.unroute("https://api.github.com/repos/a/slow/**");
  await page.unroute("https://api.github.com/**");
  await page.unroute("https://raw.githubusercontent.com/**");
  await page.goto("about:blank");
  await page.goto(start);
  await page.waitForSelector(".node", { state: "attached" });
}
