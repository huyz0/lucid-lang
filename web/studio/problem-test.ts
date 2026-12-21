import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testProblems(page: Page) {
  const click = (selector: string) => page.locator(selector).first().click();
  async function edit(text: string) {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
  }
  await edit(
    'model "Retry"\nactor Worker:\n    process:\n        loop:\n            if ready:\n                assert missing\n            else:\n                stop',
  );
  await click("#flowMode");
  await page.waitForSelector("#issueSummary .bad");
  assert.equal(await page.innerText("#issueSummary .bad"), "2");
  assert.equal(await page.locator(".issueMessage").count(), 0);
  assert.equal(await page.locator("#issueRuler button").count(), 2);
  await click(".loop > .flowRow [data-op=fold]");
  await click('#outline button[title="Collapse Worker"]');
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  const gutter = page.locator(".cm-issues button");
  assert.equal(await gutter.count(), 1);
  await gutter.first().click();
  await page.waitForSelector(".checkerTip");
  await page.waitForSelector(".flowNode.if > .linkedNode");
  assert.equal(await page.locator("#editor .cm-foldPlaceholder").count(), 0);
  await page.keyboard.press("F8");
  await page.waitForSelector(".statement > .linkedNode");
  assert.match(await page.innerText(".checkerTip"), /missing/);
  await page.keyboard.press("Shift+F8");
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await page.keyboard.press("Escape");
  await click("#inlineIssues");
  await page.waitForSelector(".issueMessage");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/problems.png" });
  await click("#theme");
  await click(".loop > .flowRow [data-op=fold]");
  await click('#outline button[title="Collapse Worker"]');
  await page.screenshot({ path: "dist/problems-light.png" });
  await click("#flow .loop > .flowRow .issueBadge");
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await click("#issueRuler button:last-child");
  await page.waitForSelector(".statement > .linkedNode");
  await click("#systemMode");
  await click("#world .systemCard > .issueBadge");
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await click("#inlineIssues");
  await edit('expect "Check": always (true and missing)');
  await page.waitForSelector("#issueSummary .bad");
  await click("#outline .issueBadge:visible");
  await page.waitForSelector("#expressions .issueBadge:visible");
  await edit("var x: 0..1 = 0\ncheck:\n    memory approximate");
  await page.waitForSelector("#issueSummary .warn");
  await click("#issueSummary .warn");
  await page.waitForSelector(".checkerTip .warn");
  await edit("var x: 0..1 = 0");
  assert.equal(
    await page
      .locator(
        ".issueBadge:visible, .cm-issues button,#issueSummary button,#issueRuler button",
      )
      .count(),
    0,
  );
  await page.reload();
}
