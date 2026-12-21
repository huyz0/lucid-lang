import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testExplorer(page: Page) {
  await page.locator("#files .file button").getByText("parking-garage").click();
  await page.click("#graph");
  const canvas = page.locator("#canvas");
  const groups = canvas.locator(".bundle");
  await groups.first().waitFor();
  assert.equal(await groups.count(), 8);
  assert.equal(await canvas.locator("[data-from]").count(), 14);
  await page.mouse.move(0, 0);
  await page.locator("#preview").screenshot({ path: "dist/groups.png" });
  await groups.first().click();
  await page.waitForSelector(".groupPath [data-up]:enabled");
  assert.match(await canvas.innerText(), /S0–128/);
  await page.click("[data-up]");
  await page.waitForSelector(".groupPath [data-up]:disabled");
  await page.click("#plus");
  const scale = async () =>
    Number(await canvas.locator(".map").getAttribute("data-scale"));
  const zoomed = await scale();
  await page.click("#fit");
  assert.ok((await scale()) < zoomed);
  await page.selectOption('[aria-label="Filter states"]', "initial");
  await page.waitForSelector('[data-state="0"]');
  assert.equal(await groups.count(), 0);
  await page.selectOption('[aria-label="Filter states"]', "terminal");
  await page.waitForSelector(".graphEmpty");
  await page.click("[data-reset]");
  await groups.first().waitFor();
  await page.selectOption('[aria-label="Filter transitions"]', {
    label: "Enter",
  });
  await groups.first().waitFor();
  assert.equal(await canvas.locator("[data-from]").count(), 7);
  await page.click("#next");
  await page.waitForSelector('#controls small:has-text("S1 ")');
  await page.click("#prev");
  await page.waitForSelector('#controls small:has-text("S0 ")');
  await page.fill(".graphFilters input", "S999");
  await page.press(".graphFilters input", "Enter");
  await page.click('[data-state="999"]');
  await page.waitForSelector('#canvas article code:text-is("999")');
  assert.equal(await canvas.locator("[data-to]").count(), 2);
  await page.click('[data-to="1000"]');
  await page.waitForSelector('#canvas article code:text-is("1000")');
  await page.click("#graph");
  await page.waitForSelector('[data-state="1000"].selected');
  await page.click("#theme");
  await page.click("[data-reset]");
  await groups.first().waitFor();
  await page.locator("#preview").screenshot({ path: "dist/groups-light.png" });
  await page.reload();
}
