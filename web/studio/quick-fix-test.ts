import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testQuickFixes(page: Page) {
  const click = (s: string) => page.locator(s).first().click();
  const edit = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.waitForSelector(".fixBulb");
  };
  const source = () =>
    page
      .locator("#editor .cm-line")
      .allTextContents()
      .then((lines) => lines.join("\n"));
  const apply = async () => {
    await click("#quickFixes [role=menuitem]");
    await page.waitForSelector("#badge.ok");
    assert.equal(await page.locator(".fixBulb").count(), 0);
  };
  const draft =
    'model "Worker"\nactor Worker:\n    var ready: bool = false\n    process:\n        if reedy:\n            stop';
  await edit(draft);
  await click("#flowMode");
  await click(".fixBulb");
  await page.waitForSelector("#quickFixes");
  assert.match(await page.innerText(".fixPreview"), /if ready:/);
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/quick-fixes.png" });
  await page.keyboard.press("Escape");
  assert.equal(await source(), draft);
  await click(".fixBulb");
  await apply();
  assert.equal(await source(), draft.replace("reedy", "ready"));
  await page.waitForSelector(".if > .flowRow.linkedNode");
  assert.match(await page.innerText(".flowNode.if > .flowRow"), /ready/);
  assert.match(await page.innerText("#outline [aria-current]"), /ready/);
  await page.keyboard.press("Control+z");
  await page.waitForSelector(".fixBulb");
  assert.equal(await source(), draft);
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  await click(".fixBulb");
  await apply();
  assert.equal(await source(), draft.replace("reedy", "ready"));
  await edit(
    'var ready: bool = true\ndone when true\nexpect "🚦": always reedy',
  );
  await page.keyboard.press("Alt+Enter");
  await page.waitForSelector("#quickFixes");
  await page.keyboard.press("Enter");
  await page.waitForSelector("#badge.ok");
  await page.waitForSelector('.exprPreview:has-text("ready")');
  await edit(
    "var x: 0..1 = 0\ndone when true\ncheck:\n    memory approximate # preserve",
  );
  await page.waitForSelector("#issueSummary .warn");
  await page.keyboard.press("Control+.");
  await page.waitForSelector("#quickFixes");
  await apply();
  assert.match(await source(), /memory exact # preserve/);
  await edit("var x: bool = false\naction Up # preserve\n    x = true");
  await click(".fixBulb");
  await apply();
  assert.match(await source(), /Up: # preserve/);
  await edit("var x: bool = false\naction Up:\n    x == true");
  await click(".fixBulb");
  assert.equal(
    await page.locator("#quickFixes [role=menuitem]:not(.reviewAll)").count(),
    2,
  );
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForSelector("#badge.ok");
  assert.match(await source(), /x = true/);
  await page.reload();
}
