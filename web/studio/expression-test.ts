import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testExpressions(page: Page) {
  const click = (s: string) => page.click(s),
    submit = () => click("dialog .primary");
  const source = () =>
    page
      .locator(".cm-line")
      .allTextContents()
      .then((l) => l.join("\n"));
  const edit = async (s: string) => {
    await click(".cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(s);
  };
  await click("#examples");
  await click('[data-lesson="6"]');
  await click("#openExample");
  await page.waitForSelector("#badge.ok");
  await page.waitForSelector(".exprOp");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/expressions.png" });
  const initial = await source();
  assert.equal(await page.locator(".exprOp").first().inputValue(), "or");
  await page.locator(".exprOp").first().selectOption("and");
  await page.waitForSelector("#badge.bad");
  assert.match(await source(), /majority reached\n +and/);
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  assert.equal(await source(), initial);
  await click("#flowMode");
  await click(".if .statement .fx");
  await page.waitForSelector('.exprCaption:has-text("Assignment")');
  await page.locator(".exprValue").filter({ hasText: /^1$/ }).dblclick();
  await page.fill("#exprText", "2");
  await submit();
  await page.waitForSelector('.exprPreview:has-text("yes + 2")');
  assert.match(await source(), /yes \+ 2/);
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  await edit(
    'model "🚦"\nactor A:\n    process:\n        if (\n            true and\n            not false\n        ):\n            assert true\nexpect "Safe": always true',
  );
  await click("#flowMode");
  assert.equal(await page.locator(".flowNode.if").count(), 1);
  assert.equal(await page.locator(".flowNode.statement").count(), 1);
  await click(".if .fx");
  await page.waitForSelector(".exprOp");
  await page.locator("[data-act=extend]").first().click();
  await page.fill("#extra", "1 < 2");
  await submit();
  await page.waitForSelector('.exprPreview:has-text("1 < 2")');
  assert.match(await source(), /\):\n +assert true/);
  await page.waitForSelector("#badge.ok");
  await click("#undoEdit");
  await edit(
    'model "M"\ndone when true\nexpect "ok": always (all i in 1..3: i > 0)',
  );
  await page.waitForSelector('select[aria-label="Change all operator"]');
  await page.selectOption('select[aria-label="Change all operator"]', "some");
  await page.waitForSelector('.exprPreview:has-text("some i")');
  await page.waitForSelector("#badge.ok");
  await click("#theme");
  await page.screenshot({ path: "dist/expressions-light.png" });
  await edit('expect "bad": always (');
  await page.waitForSelector("#expressions .flowEmpty");
  await edit('expect "ok": always true');
  await page.waitForSelector(".exprOp");
  await click("#exprNew");
  await page.selectOption("#exprKind", "Definition");
  await page.fill("#exprName", "threshold");
  await page.fill("#exprText", "2 + 1");
  await submit();
  await page.waitForSelector('.exprCaption:has-text("Definition")');
  await click("[data-format]");
  await page.waitForSelector('.exprPreview:has-text("+ 1")');
  await page.waitForFunction(() =>
    document.querySelector(".exprPreview pre")?.textContent.includes("\n"),
  );
  await page.reload();
}
