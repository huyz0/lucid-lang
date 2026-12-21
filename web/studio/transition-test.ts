import { visibleBox, pathPoint } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testTransitions(page: Page) {
  await page.click("#graph");
  const path = page.locator("#canvas path[data-from]").first();
  const tag = page.locator("#canvas .edgeTag").first();
  const line = () => path.getAttribute("d");
  const position = () => tag.getAttribute("transform");
  const source = () => page.locator("#editor .cm-content").innerText();
  const load = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.click("#validate");
    await page.click("#graph");
    await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  };
  const drag = async (
    { x, y }: { x: number; y: number },
    dx: number,
    dy: number,
  ) => {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx, y + dy, { steps: 5 });
    await page.mouse.up();
    await page.waitForSelector("#saveLayout");
  };
  const onLine = () => path.evaluate(pathPoint, 0.2);
  const original = await line();
  await drag(await onLine(), 50, 80);
  assert.notEqual(await line(), original);
  await page.click("#saveLayout");
  await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  const bent = await line();
  const box = await visibleBox(tag);
  await drag({ x: box.x + box.width / 2, y: box.y + box.height / 2 }, 50, 55);
  assert.equal(await line(), bent);
  const detached = await position(),
    saved = await source();
  assert.match(saved, /"bend S0>S1:0:0"/);
  assert.match(saved, /"label S0>S1:0:0"/);
  assert.ok(await page.locator(".edgeLeader").first().getAttribute("d"));
  await page.reload();
  await load(saved);
  assert.equal(await position(), detached);
  assert.equal(await line(), bent);
  const edited = saved
    .replace(/"bend S0>S1:0:0": "[^"]+"/, '"bend S0>S1:0:0": "14, 97"')
    .replace(/"label S0>S1:0:0": "[^"]+"/, '"label S0>S1:0:0": "35, 130"');
  await load(edited);
  assert.notEqual(await line(), bent);
  assert.notEqual(await position(), detached);
  const handles = page.locator('.bendHandle[data-route="0"]');
  const routePoints = async () => {
    const bends = (await source()).match(/"bend S0>S1:0:0": "([^"]+)"/)?.[1];
    assert.ok(bends, "Missing saved bends");
    return bends.split(" | ");
  };
  // Insert in front of an existing bend, then drag only the new handle.
  await drag(await onLine(), -35, 40);
  assert.equal(await handles.count(), 2);
  const inserted = await routePoints();
  assert.equal(inserted[1], "14, 97");
  const first = await visibleBox(handles.first());
  await drag(
    { x: first.x + first.width / 2, y: first.y + first.height / 2 },
    18,
    -20,
  );
  assert.notEqual((await routePoints())[0], inserted[0]);
  assert.equal((await routePoints())[1], "14, 97");
  const modified = await source(),
    multi = await line();
  await page.reload();
  await load(modified);
  assert.equal(await line(), multi);
  assert.equal(await handles.count(), 2);
  await load(edited.replace('"14, 97"', '"-70, 72 | 0, 90 | 14, 97"'));
  assert.equal(await handles.count(), 3);
  await handles.nth(1).dblclick();
  await path.waitFor();
  assert.deepEqual(await routePoints(), ["-70, 72", "14, 97"]);
  await handles.first().press("Delete");
  await path.waitFor();
  assert.deepEqual(await routePoints(), ["14, 97"]);
  await tag.dblclick();
  await path.waitFor();
  assert.doesNotMatch(await source(), /"label S0/);
  assert.match(await source(), /"bend S0/);
  const { x, y } = await onLine();
  await page.mouse.dblclick(x, y);
  await path.waitFor();
  assert.doesNotMatch(await source(), /"bend S0/);
  assert.match(await source(), /"S0":/);
  // Two actions with the same endpoints, each with its own self-loop.
  const parallel = `var n: 0..1 = 0
action A:
    n = 1
action B:
    n = 1
view:
    graph as positions {
        "bend S0>S1:0:0": "0, -100",
        "bend S0>S1:1:0": "0, 100",
        "bend S1>S1:0:0": "100, 0",
        "bend S1>S1:1:0": "-100, -80"
    }`;
  const routes = () =>
    page
      .locator("#canvas path[data-from]")
      .evaluateAll((paths) => paths.map((p) => p.getAttribute("d")));
  await load(parallel);
  const before = await routes();
  assert.equal(new Set(before).size, 4);
  await load(parallel.replace('"100, 0"', '"150, 40"'));
  const after = await routes();
  assert.notEqual(before[2], after[2]);
  assert.deepEqual(
    before.filter((_, i) => i !== 2),
    after.filter((_, i) => i !== 2),
  );
  await page.reload();
}
