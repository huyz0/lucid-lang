import { visibleBox } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testFlow(page: Page) {
  const click = (s: string) => page.click(s),
    submit = () => click("dialog .primary");
  const source = () =>
    page
      .locator(".cm-line")
      .allTextContents()
      .then((l) => l.join("\n"));
  const menu = page.locator(".file").first().locator("button").last();
  const row = page.locator(".file:not(.chosen)").first();
  for (let theme = 0; theme < 2; theme++) {
    await row.locator("button").first().hover();
    const colors = await row.evaluate((el) =>
      [el, ...el.children].map(
        (node) => getComputedStyle(node).backgroundColor,
      ),
    );
    assert.notEqual(colors[0], "rgba(0, 0, 0, 0)");
    assert.deepEqual(colors.slice(1), ["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)"]);
    await click("#theme");
  }
  await menu.focus();
  const r = await visibleBox(menu),
    svg = await visibleBox(menu.locator("svg"));
  assert.ok(svg.x >= r.x && svg.x + svg.width <= r.x + r.width);
  await click("#examples");
  await page.waitForSelector("#sample .tok-keyword");
  await page.waitForSelector("#lessonStats .ok");
  await page.screenshot({ path: "dist/examples.png" });
  await page.locator(".lessonStep").last().click();
  assert.equal(
    await page
      .locator("#sample .cm-lineNumbers .cm-activeLineGutter")
      .textContent(),
    await page.locator(".lessonStep").last().locator("small").textContent(),
  );
  await click("#showGraph");
  await page.locator("#lessonGraph .node").first().click();
  await click("#showModel");
  await click("#openExample");
  await page.waitForSelector("#badge.ok");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/flow.png" });
  assert.equal(await page.locator(".flowNode.if").count(), 2);
  await click("#theme");
  await click("#wide");
  await page.screenshot({ path: "dist/flow-light.png" });
  await click("#wide");
  await click("#theme");
  await page
    .locator(".statement .grip")
    .first()
    .dragTo(page.locator(".else > .flowChildren > .append").first());
  assert.match(await source(), /ready = false\n +attempts \+= 1/);
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  await page
    .locator(".then .grip")
    .first()
    .dragTo(page.locator(".statement > .flowRow").first());
  assert.ok(
    (await source()).indexOf("then inspect_result") <
      (await source()).indexOf("attempts += 1"),
  );
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  await page.locator(".if>.flowRow .flowText").last().dblclick();
  await page.fill("#expression", "attempts == 2");
  await submit();
  assert.match(await source(), /if attempts == 2:/);
  await page.waitForSelector("#badge.bad");
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  await page.locator(".branch").first().click();
  await submit();
  assert.match(await source(), /elif false:/);
  await page.waitForSelector("#badge.ok");
  await click("#undoEdit");
  await click(".loop>.flowRow [data-op=inside]");
  await page.selectOption("#blockType", "for");
  await page.fill("#expression", "i in 1..2");
  await submit();
  assert.match(await source(), /for i in 1..2:/);
  await click("#undoEdit");
  await page.press(".then>.flowRow .flowText", "Enter");
  await click("#wrap");
  await page.selectOption("#wrapper", "if");
  await submit();
  assert.match(await source(), /if true:\n\s+then inspect_result/);
  await click("#undoEdit");
  await click(".cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    'model "Test"\nactor A:\n    process:\n        match true:\n            case true:\n                assert true # keep\n            case false:\n                stop',
  );
  assert.equal(await page.locator(".flowNode.case").count(), 2);
  await page.dblclick(".statement .flowText");
  await page.fill("#expression", "assert 1 == 1");
  await submit();
  assert.match(await source(), /assert 1 == 1 # keep/);
  await page.waitForSelector("#badge.ok");
  for (let i = 0; i < 6; i++) {
    await click("#examples");
    await click('[data-lesson="' + i + '"]');
    await click("#openExample");
    await page.waitForSelector(i === 4 ? "#badge.bad" : "#badge.ok");
  }
  await page.reload();
}
