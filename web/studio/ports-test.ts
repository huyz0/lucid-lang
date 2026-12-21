import { screenPoint } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testPorts(page: Page) {
  const source = () => page.locator("#editor .cm-content").innerText();
  const load = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.click("#validate");
    await page.click("#graph");
    await page.waitForSelector("#autoLayout");
  };
  const edge = page.locator("#canvas path[data-from]").first();
  const line = async () => {
    const d = await edge.getAttribute("d");
    assert.ok(d);
    return d;
  };
  const tag = page.locator("#canvas .edgeTag").first();
  const screen = (x: number, y: number) =>
    page.locator("#canvas .map").evaluate(screenPoint, { x, y });
  const drag = async (end: number, x: number, y: number, alt = false) => {
    await tag.hover();
    const handle = page.locator('[data-port="' + end + '"]');
    const [a, b] = await handle.evaluate(screenPoint, { x: 0, y: 0 });
    const [tx, ty] = await screen(x, y);
    await page.mouse.move(a, b);
    if (alt) await page.keyboard.down("Alt");
    await page.mouse.down();
    await page.mouse.move(tx, ty, { steps: 7 });
    await page.waitForSelector(".portBoundary");
    assert.equal(
      await page.locator(".portControls .socket").count(),
      alt ? 1 : 12,
    );
    await page.mouse.up();
    if (alt) await page.keyboard.up("Alt");
    await page.waitForSelector("#autoLayout");
  };
  await load(
    'var n: 0..1 = 0\naction Up:\n    when n == 0\n    n = 1\ndone when n == 1\nview:\n    graph as positions {\n        "routing": "orthogonal",\n        "S0": "60, 100",\n        "S1": "360, 100"\n    }',
  );
  await drag(0, 62, 80);
  assert.match(await source(), /"top 50% \| auto"/);
  assert.match(await line(), /^M60,80 /);
  await drag(1, 383, 111);
  assert.match(await source(), /"top 50% \| right 75%"/);
  const saved = await source(),
    route = await line();
  await page.reload();
  await load(saved);
  assert.equal(await line(), route);
  await load(
    saved
      .replace("top 50% | right 75%", "bottom 50% | left 25%")
      .replace("orthogonal", "direct"),
  );
  assert.match(await line(), /^M60,120 /);
  await drag(0, 65, 80, true);
  assert.match(await source(), /"top 6\d(?:\.\d+)?% \| left 25%"/);
  await tag.hover();
  await page.locator('[data-port="0"]').dblclick();
  await edge.waitFor({ state: "attached" });
  assert.match(await source(), /"auto \| left 25%"/);
  await tag.hover();
  await page.locator('[data-port="1"]').dblclick();
  await edge.waitFor({ state: "attached" });
  assert.doesNotMatch(await source(), /"ports /);
  const site = page.locator('[data-site="S0.p1"]');
  await page.click("#pointMode");
  await page.mouse.click(...(await screen(60, 80)));
  await page.getByLabel("Connection point name").press("Enter");
  await site.waitFor();
  assert.match(await source(), /"point S0.p1": "top 50%"/);
  await page.click("#pointMode");
  await drag(0, 62, 80);
  assert.match(await source(), /"S0.p1 \| auto"/);
  await page.click("#pointMode");
  await page.mouse.move(...(await screen(60, 80)));
  await page.mouse.down();
  await page.mouse.move(...(await screen(50, 120)), { steps: 6 });
  await page.mouse.up();
  await site.waitFor();
  assert.match(await source(), /"point S0.p1": "bottom/);
  assert.match(await line(), /^M50(\.\d+)?,120 /);
  const modified = (await source()).replace(/"bottom [^"]+%"/, '"top 75%"');
  await page.reload();
  await load(modified);
  assert.match(await line(), /^M71.5,80 /);
  await page.click("#pointMode");
  const input = page.getByLabel("Connection point name");
  await site.hover();
  assert.equal(await page.locator(".siteNameTip b").textContent(), "p1");
  await site.dblclick();
  await input.fill("discard");
  await input.press("Escape");
  assert.match(await source(), /S0\.p1/);
  await site.press("F2");
  await input.fill("output");
  await input.press("Enter");
  const output = page.locator('[data-site="S0.output"]');
  await output.waitFor();
  assert.match(await source(), /S0\.output \| auto/);
  await output.press("Delete");
  await edge.waitFor({ state: "attached" });
  assert.doesNotMatch(await source(), /S0\.(?:p1|output)/);
  await page.reload();
}
