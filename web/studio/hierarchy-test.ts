import { visibleBox, pathPoint } from "./test-helpers.ts";
import type { Page, Locator } from "playwright-core";
import assert from "node:assert/strict";
export async function testHierarchy(page: Page) {
  const pick = page.getByLabel("Group by", { exact: true });
  const click = (selector: string) => page.locator(selector).click();
  const branch = (label: string) =>
    page
      .locator(".branchList")
      .getByRole("button", { name: label, exact: true });
  const source = () => page.locator("#editor .cm-content").innerText();
  await page.locator("#files .file button").getByText("request-reply").click();
  await page.click("#graph");
  await pick.selectOption("Client[1].state");
  await page.click(".groupPicker button");
  await page.fill('[aria-label="New group name"]', "Clients");
  const add = () => page.locator("#groupRules .addLevel").last().click();
  await add();
  await page.selectOption('[aria-label="Level 2 source"]', "Client[2].state");
  await add();
  await page.selectOption('[aria-label="Level 3 source"]', "Server.handled");
  await page.click('#groupRules button:has-text("Add group")');
  assert.match(
    await source(),
    /group Clients = Client\[1\].state, Client\[2\].state, Server.handled/,
  );
  await click('[aria-label="Move level 3 up"]');
  await page.click("#groupRules button:has-text('Apply')");
  assert.match(
    await source(),
    /group Clients = Client\[1\].state, Server.handled, Client\[2\].state/,
  );
  await page.click('[title="Undo appearance edit"]');
  await page.click("#graph");
  await pick.waitFor();
  assert.equal(await pick.inputValue(), "@Clients");
  await page.locator(".bundle").first().click();
  await page.click(".treeToggle");
  await branch("Expand waiting").click();
  await branch("Collapse waiting").waitFor();
  await branch("Collapse idle").waitFor();
  await branch("Expand idle › waiting").click();
  await branch("Collapse idle › waiting").waitFor();
  await branch("Done").click();
  const header = (name: string) =>
    page.locator('.clusterHeader[aria-label="Collapse ' + name + '"]');
  const checkLayout = async () => {
    const issues = await page.locator("#canvas .map").evaluate((svg) => {
      const failures = [];
      const rect = (el: Element) => el.getBoundingClientRect();
      const items = [
        ...svg.querySelectorAll(".node, .edgeTag, .clusterHeader"),
      ];
      for (const [i, item] of items.entries()) {
        const a = rect(item);
        for (const other of items.slice(i + 1)) {
          const b = rect(other);
          if (
            a.left < b.right &&
            a.right > b.left &&
            a.top < b.bottom &&
            a.bottom > b.top
          )
            failures.push([item.textContent, other.textContent]);
        }
        if (!item.matches(".clusterHeader")) continue;
        for (const path of svg.querySelectorAll("path[data-from]")) {
          if (!(path instanceof SVGPathElement)) throw Error("Expected path");
          const matrix = path.getScreenCTM(),
            length = path.getTotalLength();
          if (!matrix) throw Error("Missing path transform");
          for (let t = 0; t < length; t += 5) {
            const { x, y } = path.getPointAtLength(t).matrixTransform(matrix);
            if (x > a.left && x < a.right && y > a.top && y < a.bottom) {
              failures.push([item.textContent, path.textContent]);
              break;
            }
          }
        }
      }
      return failures;
    });
    assert.deepEqual(issues, []);
  };
  assert.equal(await page.locator(".cluster").count(), 3);
  await checkLayout();
  await page.getByText("Labels", { exact: true }).click();
  await page.locator(".edgeTag").first().waitFor();
  await checkLayout();
  await header("idle").click();
  const closed = page.locator('.bundle[aria-label^="Expand idle ·"]');
  await closed.waitFor();
  assert.equal(await page.locator(".cluster").count(), 1);
  await header("waiting").waitFor();
  await checkLayout();
  await closed.press("Enter");
  await header("idle › waiting").waitFor();
  await checkLayout();
  await page.getByText("Labels", { exact: true }).click();
  const state = page.locator('[data-state="7"]');
  const center = (el: Locator) =>
    el.evaluate((n) => {
      if (!(n instanceof SVGGraphicsElement))
        throw Error("Expected graphics element");
      const { e, f } = n.transform.baseVal.getItem(0).matrix;
      return [e, f] as const;
    });
  const drag = async (el: Locator, dx: number, dy: number) => {
    await page.click("#fit");
    const scale = Number(
      await page.locator("#canvas .map").getAttribute("data-scale"),
    );
    const box = await visibleBox(el);
    const x = box.x + box.width / 2,
      y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx, y + dy, { steps: 5 });
    await page.mouse.up();
    await page.locator("#autoLayout").waitFor();
    return [dx / scale, dy / scale] as const;
  };
  const moved = async (
    el: Locator,
    before: readonly [number, number],
    delta: readonly [number, number],
  ) => {
    const after = await center(el);
    for (const i of [0, 1] as const)
      assert.ok(Math.abs(after[i] - before[i] - delta[i]) < 1);
  };
  const initial = await center(state);
  const edges = () =>
    page
      .locator("#canvas path[data-from]")
      .evaluateAll((paths) => paths.map((p) => p.getAttribute("d")));
  const original = await edges();
  // These checks assert the precise pointer delta, independent of guides.
  await page.click("#snapGraph");
  await moved(state, initial, await drag(header("idle"), 35, 15));
  assert.notDeepEqual(await edges(), original);
  await moved(state, await center(state), await drag(state, 0, 20));
  const adjusted = await center(state);
  await header("idle").click();
  await closed.waitFor();
  const delta = await drag(closed, 25, 20);
  await closed.click();
  await header("idle › waiting").waitFor();
  await moved(state, adjusted, delta);
  const savedPosition = await center(state);
  await page.click("#saveLayout");
  await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  assert.match(await source(), /"@Clients" as positions/);
  assert.match(await source(), /"G0:0:5\/G1:1:4\/S7":/);
  await page.click("#validate");
  await header("idle › waiting").waitFor();
  await moved(state, savedPosition, [0, 0]);
  const newDelta = await drag(state, 12, 10);
  await moved(state, savedPosition, newDelta);
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+z");
  await page.click("#validate");
  await moved(state, savedPosition, [0, 0]);
  await page.click("#fit");
  const nestedEdge = page.locator("#canvas path[data-from]").first();
  const point = await nestedEdge.evaluate(pathPoint, 0.5);
  await page.mouse.move(point.x, point.y);
  await page.mouse.down();
  await page.mouse.move(point.x + 12, point.y - 28, { steps: 5 });
  await page.mouse.up();
  await page.waitForSelector('#saveLayout[aria-pressed="true"]');
  assert.match(await source(), /"bend G1:0:1>G2:1:3:/);
  const route = await nestedEdge.getAttribute("d");
  await header("idle").click();
  await closed.click();
  await header("idle › waiting").waitFor();
  assert.equal(await nestedEdge.getAttribute("d"), route);
  await page.click("#autoLayout");
  await header("idle › waiting").waitFor();
  assert.doesNotMatch(await source(), /as positions/);
  assert.deepEqual(await center(state), initial);
  assert.deepEqual(await edges(), original);
  await page.click(".treeToggle");
  await branch("Collapse idle").click();
  await branch("Collapse waiting").waitFor();
  assert.equal(await branch("Collapse idle › waiting").count(), 0);
  await branch("Expand idle").click();
  await branch("Collapse idle › waiting").waitFor();
  await branch("Expand level 1").click();
  await branch("Collapse served").waitFor();
  await branch("Collapse level 1").click();
  await branch("Expand waiting").waitFor();
  assert.equal(await page.locator(".bundle").count(), 3);
  await branch("Expand level 1").click();
  await branch("Expand level 2").click();
  await branch("Collapse level 2").waitFor();
  await branch("Done").click();
  await page.fill(".graphFilters input", "S25");
  await page.press(".graphFilters input", "Enter");
  await page.waitForSelector('[data-state="25"].selected');
  assert.equal(await pick.inputValue(), "@Clients");
  await page.click(".groupPicker button");
  await page.click('[aria-label="Remove level 2"]');
  await page.click("#groupRules button:has-text('Apply')");
  assert.match(
    await source(),
    /group Clients = Client\[1\].state, Server.handled/,
  );
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    "var n: 0..1024 = 0\naction Up:\n    when n < 1024\n    n += 1\ndone when n == 1024\nview:\n    group Parts = n < 12, (n, n), n >= 55",
  );
  await page.click("#validate");
  await page.waitForSelector("#badge.ok");
  await page.click("#appearanceMode");
  assert.equal(
    await page.inputValue('[aria-label="Level 2 expression"]'),
    "(n, n)",
  );
  assert.equal(
    await page.inputValue('[aria-label="Level 3 expression"]'),
    "n >= 55",
  );
  await page.click("#graph");
  await page.fill(".graphFilters input", "S999");
  await page.press(".graphFilters input", "Enter");
  await page.waitForSelector('[data-state="999"].selected');
  await page.click('[data-state="999"]');
  await page.waitForSelector('#canvas article code:text-is("999")');
  await page.reload();
}
