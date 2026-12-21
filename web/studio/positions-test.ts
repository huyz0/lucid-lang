import { visibleBox } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testPositions(page: Page) {
  const load = async (source: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(source);
    await page.click("#validate");
    await page.click("#graph");
    await page.waitForSelector('#canvas [data-state="0"]');
  };
  const source = () => page.locator("#editor .cm-content").innerText();
  const node = page.locator('#canvas [data-state="0"]');
  const pos = () => node.getAttribute("transform");
  const spec =
    "var n: 0..2 = 0\naction Up:\n    when n < 2\n    n += 1\ndone when n == 2";
  await load(spec);
  const original = await pos();
  const box = await visibleBox(node);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(
    box.x + box.width / 2 + 30,
    box.y + box.height / 2 + 40,
    { steps: 5 },
  );
  await page.mouse.up();
  await page.click("#saveLayout");
  await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  const saved = await source();
  const moved = await pos();
  assert.notEqual(moved, original);
  assert.match(saved, /view:\s+graph as positions/);
  await page.reload();
  await load(saved);
  assert.equal(await pos(), moved);
  await load(saved.replace(/"S0": "[^"]+"/, '"S0": "-120, 200"'));
  assert.equal(await pos(), "translate(-120 200)");
  await page.click("#autoLayout");
  assert.equal(await pos(), original);
  assert.equal((await source()).trim(), spec);
  await page.reload();
}
