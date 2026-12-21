import type { Page } from "playwright-core";
import assert from "node:assert/strict";

export async function testEditorBatch(page: Page) {
  const click = (s: string) => page.locator(s).first().click();
  const menu = page.locator("#quickFixes");
  const matching = menu.getByRole("menuitem", { name: /Fix all occurrences/ });
  const file = menu.getByRole("menuitem", {
    name: /Fix all in this specification/,
  });
  const source = async () =>
    (await page.locator("#editor .cm-line").allTextContents()).join("\n");
  const edit = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.waitForSelector(".fixBulb");
  };
  const draft =
    'var ready: bool = true\nvar count: 0..3 = 1\ndone when true\nexpect "First": always (reedy and coutn > 0)\nexpect "Second": always reedy';
  await edit(draft);
  await click(".fixBulb");
  assert.equal(await matching.count(), 1);
  assert.match(await matching.innerText(), /2.*ready/);
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/editor-fix-all.png" });
  await matching.click();
  assert.equal(await page.locator("#fixReview input").count(), 2);
  assert.match(await page.innerText("#fixReview"), /ready and coutn/);
  await click("#fixReview .reviewActions button");
  assert.equal(await source(), draft);
  await click(".fixBulb");
  await matching.click();
  await click("#fixReview .primary");
  await page.waitForSelector("#results .issueFix");
  assert.equal(await source(), draft.replaceAll("reedy", "ready"));
  assert.equal(await page.locator("#results .issueFix").count(), 1);
  await page.waitForSelector('.exprPreview:has-text("ready and coutn")');
  await page.keyboard.press("Control+z");
  await page.waitForSelector(".fixBulb");
  assert.equal(await source(), draft);
  await page.keyboard.press("Alt+Enter");
  await file.click();
  assert.equal(await page.locator("#fixReview input").count(), 3);
  await click("#fixReview .primary");
  await page.waitForSelector("#badge.ok");
  assert.equal(
    await source(),
    draft.replaceAll("reedy", "ready").replace("coutn", "count"),
  );
  await click("#theme");
  const warnings =
    "actor A (may pause):\n    process:\n        stop\nactor B (may pause):\n    process:\n        stop\ncheck:\n    memory approximate";
  await edit(warnings);
  await click(".fixBulb");
  await matching.click();
  assert.equal(await page.locator("#fixReview input").count(), 2);
  await click("#fixReview .primary");
  await page.waitForSelector("#results .issueFix");
  assert.equal(await source(), warnings.replaceAll(" (may pause)", ""));
  assert.equal(await page.locator("#world .systemCard").count(), 2);
  await click(".fixBulb");
  assert.equal(await matching.count(), 0);
  await file.click();
  await click("#fixReview .primary");
  await page.waitForSelector("#badge.ok");
  await page.reload();
}
