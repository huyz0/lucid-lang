import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testLinks(page: Page) {
  const start = page.url();
  const filename = page.locator("#filename");
  const follow = (hash: string) =>
    page.evaluate((h) => {
      location.hash = h;
    }, hash);

  await page.goto("about:blank");
  await page.goto(start + "#example=transfer");
  await filename.getByText("transfer.qed", { exact: true }).waitFor();
  const count = await page.locator("#files .file").count();
  await follow("example=bank");
  await filename.getByText("bank.qed", { exact: true }).waitFor();
  assert.equal(await page.locator("#files .file").count(), count);

  // Following a link again must not discard edits.
  await page.click("#editor .cm-content");
  await page.keyboard.insertText("# mine\n");
  await follow("example=transfer");
  await filename.getByText("transfer.qed", { exact: true }).waitFor();
  await follow("example=bank");
  await filename.getByText("bank (2).qed", { exact: true }).waitFor();
  assert.equal(await page.locator("#files .file").count(), count + 1);

  await follow("example=peterson");
  await filename.getByText("peterson.qed", { exact: true }).waitFor();
  await follow("example=missing");
  await page.getByText("No example named missing.").waitFor();

  // The top menu leads to the docs site.
  const docs = page.getByRole("link", { name: "Docs", exact: true });
  assert.equal(await docs.getAttribute("target"), "_blank");
  assert.equal(
    await docs.getAttribute("href"),
    "https://huyz0.github.io/qedo/",
  );

  // A link can carry the model itself. Its text and name are only text.
  const source = 'model "A & B"\n\nvar x: 0..1 = 0 # 1 + 1 <img src=x>\n';
  const link = new URLSearchParams({ name: "do/or <b>", source }).toString();
  await follow(link);
  await filename.getByText("door b.qed", { exact: true }).waitFor();
  assert.equal(
    (await page.locator("#editor .cm-line").allInnerTexts())
      .join("\n")
      .replaceAll("\n\n\n", "\n\n"),
    source.trimEnd(),
  );
  assert.equal(await page.locator("img").count(), 0);

  // A pass over part of the states must not look like a proof.
  await page.click("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    'var x: 0..50 = 0\naction Up:\n    when x < 50\n    x += 1\nexpect "small": always x < 40\nexpect "two": possible x == 2\ncheck:\n    max states 10',
  );
  await page.locator("#badge").getByText("Incomplete").waitFor();
  const results = await page.innerText("#results");
  assert.match(results, /maximum number of states.*not a proof/);
  assert.match(results, /small\s+no failure so far/);
  assert.match(results, /two\s+witnessed/);
  assert.doesNotMatch(results, /holds/);
  page.once("dialog", (d) => void d.accept());
  await page.goto("about:blank");
  await page.goto(start);
  await page.waitForSelector(".node", { state: "attached" });
}
