import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testValidationNavigation(page: Page) {
  const click = (s: string) => page.locator(s).first().click();
  const error = "#results button.bad";
  async function edit(source: string) {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(source);
    await page.waitForSelector(error);
  }
  const marked = page.locator("#editor .cm-linkedLine");
  await edit(
    "actor Worker:\n    process:\n        loop:\n            if true:\n                assert missing",
  );
  await click("#flowMode");
  await click(".loop > .flowRow [data-op=fold]");
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  await click(error);
  await page.waitForSelector(".statement > .linkedNode");
  assert.match(await marked.innerText(), /assert missing/);
  assert.equal(await page.locator(".loop.folded").count(), 0);
  await click("#graph");
  await click(error);
  await page.waitForSelector("#preview.building .statement > .linkedNode");
  await edit('expect "🚦": always (true and missing)');
  await click(error);
  await page.waitForSelector("#expressions .linkedNode");
  assert.equal(await page.textContent(".cm-linkedToken"), "missing");
  await edit('expect "unfinished": always (');
  await click("#systemMode");
  await click(error);
  await page.waitForSelector("#expressions .flowEmpty");
  assert.match(await marked.innerText(), /unfinished/);
  await page.reload();
}
