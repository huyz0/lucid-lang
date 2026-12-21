import { atIndex } from "./guards.ts";
import { visibleBox } from "./test-helpers.ts";
import type { Page, Locator } from "playwright-core";
import assert from "node:assert/strict";
export async function testOrthogonal(page: Page) {
  await page.click("#graph");
  function points(d: string) {
    return d
      .slice(1)
      .split(" L")
      .map((pair) => {
        const [x, y] = pair.split(",").map(Number);
        assert.ok(
          x != null && y != null && Number.isFinite(x) && Number.isFinite(y),
          d,
        );
        return [x, y] as const;
      });
  }
  const routes = () =>
    page.locator("#canvas path[data-from]").evaluateAll((paths) =>
      paths.map((el) => {
        const d = el.getAttribute("d");
        if (!d) throw Error("Missing path data");
        return d;
      }),
    );
  const check = async () => {
    const paths = await routes();
    assert.ok(paths.length > 0);
    for (const d of paths) {
      const pts = points(d);
      for (const [j, [x, y]] of pts.entries()) {
        if (!j) continue;
        const [px, py] = atIndex(pts, j - 1);
        assert.ok((x === px) !== (y === py), d);
      }
    }
    return paths;
  };
  const center = async (el: Locator) => {
    const b = await visibleBox(el);
    return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
  };
  const snap = async (el: Locator, to: number, alt = false) => {
    const p = await center(el);
    if (alt) await page.keyboard.down("Alt");
    await page.mouse.move(p.x, p.y);
    await page.mouse.down();
    await page.mouse.move(p.x + 16, to + 3, { steps: 6 });
    await page.evaluate(
      () =>
        new Promise((r) =>
          requestAnimationFrame(() => requestAnimationFrame(r)),
        ),
    );
    assert.equal(await page.locator(".alignmentGuides").count(), alt ? 0 : 1);
    await page.mouse.up();
    if (alt) await page.keyboard.up("Alt");
    await page.waitForSelector("#autoLayout");
    assert.equal(await page.locator(".alignmentGuides").count(), 0);
  };
  const source = () => page.locator("#editor .cm-content").innerText();
  const load = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.click("#validate");
    await page.click("#graph");
    await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  };
  await page.click("#orthogonal");
  await check();
  const a = page.locator('#canvas [data-state="0"]'),
    b = page.locator('#canvas [data-state="1"]');
  await snap(a, (await center(b)).y);
  assert.ok(Math.abs((await center(a)).y - (await center(b)).y) < 1);
  await check();
  await page.click("#minus");
  await snap(a, (await center(b)).y, true);
  assert.ok(Math.abs((await center(a)).y - (await center(b)).y) > 1);
  await page.click("#saveLayout");
  await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  assert.match(await source(), /"routing": "orthogonal"/);
  await check();
  await page.click("#orthogonal");
  await page.waitForSelector('#orthogonal[aria-pressed="false"]');
  assert.match(await source(), /"routing": "direct"/);
  const spec =
    'var n: 0..1 = 0\naction A:\n    n = 1\naction B:\n    n = 1\nview:\n    graph as positions {\n        "routing": "orthogonal",\n        "bend S0>S1:0:0": "-35, -85 | 25, -54"\n    }';
  await load(spec);
  assert.equal(new Set(await check()).size, 4);
  await page.click("#fit");
  const handles = page.locator(".bendHandle");
  await snap(handles.first(), (await center(handles.last())).y);
  assert.ok(
    Math.abs(
      (await center(handles.first())).y - (await center(handles.last())).y,
    ) < 1,
  );
  await check();
  const saved = await source();
  await page.reload();
  await load(saved);
  assert.equal(await page.getAttribute("#orthogonal", "aria-pressed"), "true");
  await check();
  await load(saved.replace('"orthogonal"', '"direct"'));
  assert.equal(await page.getAttribute("#orthogonal", "aria-pressed"), "false");
  assert.equal(await handles.count(), 2);
  const straight = `var n: 0..1 = 0
action Up:
    when n == 0
    n = 1
done when n == 1
view:
    graph as positions {
        "routing": "orthogonal",
        "S0": "60, 100",
        "S1": "360, 100"
    }`;
  await load(straight);
  const line = page.locator("#canvas path[data-from]").first();
  const slide = async (
    index: number,
    fraction: number,
    dx: number,
    dy: number,
  ) => {
    const d = await line.getAttribute("d");
    assert.ok(d);
    const pts = points(d),
      [ax, ay] = atIndex(pts, index),
      [bx, by] = atIndex(pts, index + 1);
    const { x, y, scale } = await line.evaluate(
      (el, { px, py }) => {
        if (!(el instanceof SVGPathElement)) throw Error("Expected SVG path");
        const matrix = el.getScreenCTM();
        if (!matrix) throw Error("Missing path transform");
        const { x, y } = new DOMPoint(px, py).matrixTransform(matrix);
        return { x, y, scale: matrix.a };
      },
      { px: ax + fraction * (bx - ax), py: ay + fraction * (by - ay) },
    );
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx * scale, y + dy * scale, { steps: 6 });
    await page.mouse.up();
    await page.waitForSelector('#saveLayout[aria-pressed="true"]');
    return points(atIndex(await check(), 0));
  };
  const base = await check();
  const first = await slide(0, 0.25, 8, 65);
  assert.equal(first.length, 6);
  assert.equal(atIndex(first, 2)[1], atIndex(first, 3)[1]);
  assert.ok(Math.abs(atIndex(first, 2)[1] - 165) < 1);
  const second = await slide(1, 0.5, 40, 12);
  assert.equal(atIndex(second, 1)[0], atIndex(second, 2)[0]);
  assert.ok(Math.abs(atIndex(second, 1)[0] - atIndex(first, 1)[0] - 40) < 1);
  assert.deepEqual(second.slice(3), first.slice(3));
  const rerouted = await source();
  assert.match(rerouted, /"ports S0>S1:0:0"/);
  const savedPath = await check();
  await page.reload();
  await load(rerouted);
  assert.deepEqual(await check(), savedPath);
  const edited = rerouted.replace(
    /"bend S0>S1:0:0": "[^"]*"/,
    '"bend S0>S1:0:0": "-65, 0 | -65, 85 | 95, 85 | 95, 0"',
  );
  await load(edited);
  assert.match(atIndex(await check(), 0), /L145,185 L305,185/);
  await slide(2, 0.2, 10, -84);
  assert.deepEqual(await check(), base);
  assert.doesNotMatch(await source(), /"bend S0/);
  await page.reload();
}
