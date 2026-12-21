import { visibleBox } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testPanels(page: Page) {
  const box = (s: string) => visibleBox(page.locator(s));
  async function drag(id: string, deltaX: number, deltaY: number) {
    const b = await box(id);
    const x = b.x + b.width / 2,
      y = b.y + b.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + deltaX, y + deltaY, { steps: 6 });
    await page.mouse.up();
  }
  for (const [id, selector, axis, delta] of [
    ["#sideSplit", "aside", "width", 60],
    ["#sourceSplit", "#source", "width", -90],
    ["#validationSplit", "#validation", "height", 55],
    ["#filesSplit", "#files", "height", -55],
  ] as const) {
    const original = (await box(selector))[axis];
    await drag(
      id,
      axis === "width" ? delta : 0,
      axis === "height" ? (id === "#validationSplit" ? -delta : delta) : 0,
    );
    const next = (await box(selector))[axis];
    assert.ok(
      Math.abs(next - original - delta) < 2,
      id + " " + original + " -> " + next,
    );
    await page.focus(id);
    await page.keyboard.press(axis === "width" ? "ArrowRight" : "ArrowDown");
    assert.ok(Math.abs((await box(selector))[axis] - next) > 10);
    await page.keyboard.press("Enter");
    assert.ok(Math.abs((await box(selector))[axis] - original) < 2);
  }
  const content = "#editor .cm-content";
  async function edit(text: string) {
    await page.focus(content);
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
  }
  await edit("# " + "long line ".repeat(25));
  const scroll = () =>
    page
      .locator("#editor .cm-scroller")
      .evaluate((el) => el.scrollWidth - el.clientWidth);
  assert.ok((await scroll()) > 100);
  await page.click("#wordWrap");
  assert.equal(await scroll(), 0);
  await page.click("#files .file:nth-child(2) button");
  await page.waitForSelector("#editor .cm-lineWrapping");
  await page.click("#files .file:first-child button");
  await page.click("#wordWrap");
  assert.ok((await scroll()) > 100);
  await edit('expect "🚦": always (true and missing)');
  const mark = page.locator("#editor .cm-problem");
  await mark.first().hover();
  await page.waitForSelector(".checkerTip");
  assert.equal(await mark.first().textContent(), "missing");
  assert.match(await page.innerText(".checkerTip"), /not defined/);
  await page.screenshot({ path: "dist/diagnostic.png" });
  await edit("var x: 0..1 = 0\ncheck:\n    memory approximate");
  await page.waitForSelector(".cm-problem.warning");
  await mark.first().hover();
  await page.waitForSelector(".checkerTip .warn");
  assert.match(await page.innerText(".checkerTip"), /Approximate memory/);
  await edit("var x: 0..1 = 0");
  assert.equal(await mark.count(), 0);
  await page.reload();
}
