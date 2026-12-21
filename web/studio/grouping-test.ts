import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testGrouping(page: Page) {
  const pick = page.getByLabel("Group by", { exact: true });
  const choose = async (v: string) => {
    await pick.selectOption(v);
    await pick.waitFor();
  };
  const go = async (id: number) => {
    await page.fill(".graphFilters input", "S" + id);
    await page.press(".graphFilters input", "Enter");
    await page.waitForSelector('#canvas [data-state="' + id + '"].selected');
  };
  const source = async () =>
    (await page.locator("#editor .cm-line").allTextContents()).join("\n");
  await page.locator("#files .file button").getByText("request-reply").click();
  await page.click("#graph");
  await choose("Client[1].state");
  const bundles = page.locator("#canvas .bundle");
  assert.deepEqual(
    await bundles.locator("text:first-of-type").allTextContents(),
    ["idle", "waiting", "served"],
  );
  assert.deepEqual(await bundles.locator(".count").allTextContents(), [
    "5 states  +",
    "16 states  +",
    "5 states  +",
  ]);
  await page.locator("#canvas").screenshot({ path: "dist/group-phases.png" });
  await choose("Client[1]");
  await bundles.first().click();
  await page.waitForSelector(".groupPath [data-up]:enabled");
  assert.deepEqual(
    await page
      .locator("#canvas [data-state]")
      .evaluateAll((els) => els.map((e) => e.dataset.state)),
    ["0", "2", "7", "8", "14"],
  );
  await page.click("[data-up]");
  await go(25);
  assert.equal(await pick.inputValue(), "Client[1]");
  await page.click('[data-state="25"]');
  await page.waitForSelector('#canvas article code:text-is("served")');
  await page.click("#graph");
  await page.click(".groupPicker button");
  assert.equal(
    await page.getByLabel("New group source").inputValue(),
    "Client[1]",
  );
  await page.fill('[aria-label="New group name"]', "Phase");
  await page.click("#groupRules button:has-text('Add group')");
  assert.match(await source(), /group Phase = Client\[1\]/);
  await page.fill('[aria-label="Group name"]', "Both");
  await page.selectOption('[aria-label="Group source"]', "");
  await page.fill(
    '[aria-label="Group expression"]',
    "Client[1].state == served and\nClient[2].state == served",
  );
  await page.click("#groupRules button:has-text('Apply')");
  await page.click("#graph");
  await pick.waitFor();
  assert.equal(await pick.inputValue(), "@Both");
  assert.equal(await bundles.count(), 1);
  assert.match((await bundles.first().textContent()) ?? "", /false.*25 states/);
  await page.waitForSelector('[data-state="25"]');
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    "var n: 0..256 = 0\naction Up:\n    when n < 256\n    n += 1\ndone when n == 256\nview:\n    group Low = n < 20 # keep",
  );
  await page.click("#validate");
  await pick.waitFor();
  assert.equal(await pick.inputValue(), "@Low");
  assert.match((await bundles.last().textContent()) ?? "", /true.*20 states/);
  await go(3);
  assert.equal(await pick.inputValue(), "@Low");
  await choose("n");
  assert.equal(await bundles.count(), 8);
  await go(240);
  await page.click(".groupPicker button");
  assert.equal(await page.inputValue('[aria-label="Group name"]'), "Low");
  assert.equal(
    await page.inputValue('[aria-label="Group expression"]'),
    "n < 20",
  );
  await page.click("#groupRules button:has-text('Remove')");
  assert.doesNotMatch(await source(), /group Low|view:/);
  assert.match(await source(), /# keep/);
  await page.click('[title="Undo appearance edit"]');
  assert.match(await source(), /group Low = n < 20/);
  await page.reload();
}
