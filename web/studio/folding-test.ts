import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testFolding(page: Page) {
  const click = (s: string) => page.click(s);
  await click("#examples");
  await click("#sample .foldChevron:visible");
  await page.waitForSelector("#sample .cm-foldPlaceholder");
  await page.locator(".lessonStep").last().click();
  assert.equal(await page.locator("#sample .cm-foldPlaceholder").count(), 0);
  await click("#openExample");
  const text = () => page.locator("#editor .cm-line").allTextContents();
  const lines = await text();
  const chevrons = page.locator("#editor .foldChevron:visible");
  assert.ok((await chevrons.count()) >= 6);
  await page
    .locator("#editor .cm-line")
    .filter({ hasText: "ready = true" })
    .click();
  await page.waitForSelector("#badge.ok");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/guides.png" });
  await chevrons.nth(3).click();
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  assert.ok((await text()).length < lines.length);
  await page.screenshot({ path: "dist/folded.png" });
  await click("#editor .cm-foldPlaceholder");
  assert.deepEqual(await text(), lines);
  await click("#editor .foldChevron:visible");
  await page.locator(".flowNode.statement .lineLink").last().click();
  assert.deepEqual(await text(), lines);
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  await page.keyboard.press("Control+Alt+BracketRight");
  assert.deepEqual(await text(), lines);
  await click("#examples");
  await click('[data-lesson="6"]');
  await click("#openExample");
  const multi = await text();
  await chevrons.last().click();
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  assert.ok((await text()).length < multi.length);
  await click("#editor .cm-foldPlaceholder");
  assert.deepEqual(await text(), multi);
  await page.reload();
}
