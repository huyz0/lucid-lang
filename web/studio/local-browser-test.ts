// Shows the built page through the local server, whose rules for the page are
// stricter than those of a file or of the site.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright-core";
import { serve } from "./local-server.ts";
import { site } from "./site.ts";

const built = new URL("./dist/index.html", import.meta.url);
const { server, address } = await serve(await readFile(built, "utf8"), 0);
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage();
  const problems: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(message.text());
  });
  page.on("pageerror", (error) => {
    problems.push(error.message);
  });
  await page.route(/^https:/, (route) => {
    const { pathname } = new URL(route.request().url());
    const headers = { "access-control-allow-origin": "*" };
    if (pathname.includes("/commits/"))
      return route.fulfill({ headers, body: "0".repeat(40) });
    if (pathname.includes("/git/trees/"))
      return route.fulfill({
        headers,
        json: {
          truncated: false,
          tree: ["bank.qed", "Bank.java"].map((path) => ({
            path,
            mode: "100644",
            type: "blob",
            size: 9,
          })),
        },
      });
    const text = pathname.endsWith(".java")
      ? "class Bank { void pay() {} }"
      : '@location("Bank.java")\nmodel "Bank"\nvar n: 0..1 = 0\naction pay:\n    n = 1 - n\nexpect "small": always n < 2';
    return route.fulfill({ headers, body: text });
  });
  await page.goto(address + "#repo=a/b&model=bank.qed");
  // The checker and the source finder each run in a worker with WebAssembly.
  await page.locator("#filename").getByText("bank").waitFor();
  await page.locator("#badge").getByText("All passed").waitFor();
  await page.locator("#bindings").getByText("1 of 1 found").waitFor();
  // A link that others can open, without the key of this Studio.
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.locator("#files .chosen button").last().click();
  await page.click("#copyOrigin");
  await page.locator("#toast").waitFor();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  assert.ok(link.startsWith(site + "#repo="), link);
  await page.evaluate(() => document.fonts.ready);
  assert.ok(await page.evaluate(() => document.fonts.check("13px Inter")));
  assert.deepEqual(problems, []);
  const reached = await page.evaluate(() =>
    fetch("https://example.com/").then(
      () => true,
      () => false,
    ),
  );
  assert.equal(reached, false);
  assert.match(problems.join(), /example\.com.*Content Security Policy/s);
} finally {
  await browser.close();
  server.close();
}
