import type { Page } from "playwright-core";
import assert from "node:assert/strict";

export async function testAutocomplete(page: Page) {
  const cm = page.locator("#editor .cm-content");
  const keys = page.keyboard;
  const menu = page.locator(".cm-tooltip-autocomplete");
  const labels = async () => {
    await menu.waitFor();
    return menu.locator(".cm-completionLabel").allTextContents();
  };
  const set = async (text: string) => {
    await cm.focus();
    await keys.press("Control+a");
    await keys.insertText(text);
    await keys.press("Escape");
    await menu.waitFor({ state: "hidden" });
  };
  const base =
    "type Phase = idle | waiting\ntype Message = Request | Response\nvar phase: Phase = idle\nactor Client count 2:\n    var ready: bool = false\n    process:\n        assert true\n";
  await set(base + 'expect "Safety": always Client[1]');
  await keys.type(".");
  assert.deepEqual(await labels(), ["ready", "id"]);
  assert.match(await page.locator(".suggestDocs").innerText(), /Line 5/);
  await keys.press("Escape");
  await keys.press("Control+Space");
  await labels();
  await menu.locator("li").first().click();
  assert.match(await cm.innerText(), /Client\[1\]\.ready$/);
  await set(base + "action Begin:\n    when phase ");
  await keys.type("== ");
  const values = await labels();
  assert.ok(
    values.includes("idle") &&
      values.includes("waiting") &&
      !values.includes("Request"),
  );
  await keys.type("wai");
  await menu
    .locator(".cm-completionLabel")
    .getByText("wai", { exact: true })
    .waitFor();
  await keys.press("Enter");
  assert.match(await cm.innerText(), /phase == waiting$/);
  await set('model "Trial"\n\n');
  await keys.type("act");
  await menu
    .locator('li[aria-selected="true"]')
    .filter({ hasText: "snippet" })
    .waitFor();
  await page.locator(".suggestDocs").waitFor();
  await keys.press("Enter");
  await keys.type("Next");
  await keys.press("Tab");
  await keys.type("false");
  await keys.press("Tab");
  await keys.type("true");
  assert.match(
    await cm.innerText(),
    /action Next:\n    when false\n    assert true/,
  );
  await page
    .locator("#outline [data-kind=action]")
    .filter({ hasText: "Next" })
    .waitFor();
  await set("actor Worker:\n    process:\n        ");
  await keys.press("Alt+/");
  const body = await labels();
  assert.ok(
    body.includes("loop") && body.includes("then") && !body.includes("actor"),
  );
  await keys.press("Escape");
  await set('def double(n: 1..3) = n + n\nexpect "Bound": always ');
  await keys.type("dou");
  await labels();
  assert.match(
    await page.locator(".suggestDocs").innerText(),
    /double\(n: 1\.\.3\)/,
  );
  await keys.press("Tab");
  assert.match(await cm.innerText(), /always double$/);
  // A `fair` line names actions, and `fair` is a word only at its start.
  const kid =
    "var fair: 0..1 = 0\naction Go:\n    fair = 1\nactor Kid count 2:\n    var n: 0..1 = 0\n    action Up:\n        n = 1\n";
  await set(kid + "fair: Kid[1]");
  await keys.type(".");
  assert.deepEqual(await labels(), ["Up"]);
  await keys.press("Tab");
  assert.match(await cm.innerText(), /\nfair: Kid\[1\]\.Up$/);
  await set(kid + "strongly fair for each k in Kid: ");
  await keys.press("Alt+/");
  assert.deepEqual((await labels()).sort(), ["Go", "Kid", "k"]);
  await keys.press("Escape");
  await keys.type("k.Up or Go");
  const words = await page
    .locator("#editor .tok-keyword")
    .filter({ hasText: "fair" })
    .allTextContents();
  assert.deepEqual(words, ["strongly fair"]);
  await page.reload();
}
