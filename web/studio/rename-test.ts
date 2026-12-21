import { visibleBox } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import { initSync } from "./pkg/lucid_wasm_viz.js";
import { readFileSync } from "node:fs";
initSync({
  module: readFileSync(
    new URL("./pkg/lucid_wasm_viz_bg.wasm", import.meta.url),
  ),
});
import assert from "node:assert/strict";
import { renamePlan, atCursor } from "./rename.ts";
import { parse } from "./machine.ts";

export async function testRename(page: Page) {
  const shared = [
    "var countA: 0..1 = 0",
    "actor A:",
    "    var value: bool = false",
    "    process: # preserve",
    "        value = true",
    "        then ready",
    "        assert me.value",
    "actor B:",
    "    var value: bool = true",
    "    action Reset:",
    "        value = false",
    'expect "A.value": always (all x in A: x.value) # A.value',
    'expect "ready": possible A is at ready',
    "view:",
    "    show values = (A.value, B.value)",
  ].join("\n");
  const doc = parse(shared);
  function planFor(line: number) {
    const plan = renamePlan(doc, line);
    assert.ok(!("blocked" in plan), "Expected a rename on line " + line);
    return plan;
  }
  const renamed = planFor(2).render("active");
  assert.match(renamed, /me\.active/);
  assert.match(renamed, /x\.active\) # A\.value/);
  assert.match(renamed, /A\.active, B\.value/);
  assert.match(renamed, /actor B:\n    var value/);
  assert.match(renamed, /expect "A\.value"/);
  assert.match(planFor(5).render("awake"), /A is at awake/);
  assert.match(planFor(3).render("Run"), /process: # @name Run # preserve/);

  const nested =
    "# 🧭 α\nvar value: 0..3 = 0\ndef twice(value: 0..3) = value + value\naction Increase:\n    let delta = value + 1\n    if true:\n        let value = delta\n        assert value > 0\n    value = delta";
  const outside = atCursor(nested, nested.lastIndexOf("value"));
  assert.ok("ranges" in outside);
  assert.equal(outside.ranges.length, 3);
  assert.match(outside.render("countA"), /let delta = countA/);
  assert.match(outside.render("countA"), /let value = delta/);
  assert.ok(outside.error("delta"));
  const invalid = atCursor("var x: =", 4);
  assert.ok("blocked" in invalid && invalid.blocked);
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(nested);
  await page.keyboard.press("Control+End");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("F2");
  const widget = page.locator(".cm-nameEdit [contenteditable]");
  await widget.waitFor();
  assert.equal(await widget.textContent(), "delta");
  await page.keyboard.type("value");
  await page.keyboard.press("Enter");
  assert.equal(await widget.getAttribute("aria-invalid"), "true");
  await page.keyboard.press("Escape");
  await widget.waitFor({ state: "hidden" });
  assert.equal(await page.locator("#editor .cm-content").innerText(), nested);
  await page.keyboard.press("F2");
  await widget.waitFor();
  await page.keyboard.type("increment");
  await page.keyboard.press("Enter");
  assert.equal(
    await page.locator("#editor .cm-content").innerText(),
    nested.replaceAll("delta", "increment"),
  );
  await page.keyboard.press("Control+z");
  assert.equal(await page.locator("#editor .cm-content").innerText(), nested);
  await page.reload();
  const edit = page.locator('[contenteditable="plaintext-only"]');
  const source = () => page.locator("#editor .cm-content").innerText();
  await page.dblclick("#filename");
  await page.keyboard.insertText("Signals");
  await page.keyboard.press("Enter");
  assert.match(await page.locator("#filename").innerText(), /Signals.lucid/);
  const change = async (selector: string, name: string, key = "Enter") => {
    await page.locator(selector).first().dblclick();
    await edit.waitFor();
    assert.equal(await page.locator("dialog[open]").count(), 0);
    await page.keyboard.insertText(name);
    await page.keyboard.press(key);
  };
  await change("[data-key=red] .stateBody [data-rename]", "halted");
  assert.match(await source(), /halted: "red"/);
  assert.match(await source(), /when light == halted/);
  assert.match(
    await source(),
    /expect "Red is reachable": possible light == halted/,
  );
  await change("#outline [data-kind=state] span", "green");
  assert.equal(await edit.getAttribute("aria-invalid"), "true");
  await page.keyboard.press("Escape");
  await change("#outline [data-kind=state] span", "stopped");
  await page.waitForSelector("[data-key=stopped]");
  await change("#declarations [data-kind=type] span", "SignalColor");
  assert.match(await source(), /SignalColor as colours/);
  assert.match(await source(), /var light: SignalColor = stopped/);
  await change("#declarations [data-kind=expect] span", 'Can "stop" now?');
  assert.match(await source(), /expect "Can \\"stop\\" now\?":/);
  await page.locator("#outline [data-kind=expect]").first().click();
  await change(".expressionName span", "Stop reachable");
  assert.match(await source(), /expect "Stop reachable":/);
  await page.click("#statesMode");
  await change("#declarations [data-kind=var] span", "signal");
  assert.match(await source(), /when signal == stopped/);
  await change(".edgeLabel [data-rename]", "Advance");
  assert.match(await source(), /Advance as transition/);
  await change("#outline [data-kind=action] span", "Discard", "Escape");
  assert.match(await source(), /action Advance:/);
  await page.click("#files .file:nth-child(5) button");
  await change("[data-key=Client] .member.var [data-rename]", "phase");
  assert.match(await source(), /eventually c.phase == served/);
  assert.match(await source(), /state when Client\[1\].phase/);
  await change("#outline [data-kind=action] span", "RequestNow");
  await page.locator("[data-key=Client] .sysHeader").press("F2");
  await page.keyboard.insertText("RequestingClientWithALongIdentifier");
  const bounds = await visibleBox(page.locator("#board"));
  const nameBox = await visibleBox(edit);
  assert.ok(
    nameBox.x >= bounds.x &&
      nameBox.x + nameBox.width <= bounds.x + bounds.width,
  );
  await page.keyboard.press("Escape");
  await change("[data-key=Client] .sysHeader span", "RequestingClient");
  assert.match(await source(), /RequestingClient.RequestNow as transition/);
  await change("#outline [data-kind=channel] span", "back");
  assert.equal(await edit.getAttribute("aria-invalid"), "true");
  await page.keyboard.press("Escape");
  await change("[data-key=net] .sysHeader span", "network");
  assert.match(await source(), /on network/);
  await page.click("#undoEdit");
  assert.match(await source(), /on net\n/);
  await page.click("#files .file:nth-child(4) button");
  await change(".member.process [data-rename]", "TransferFunds");
  await change('[data-step="1"] [data-rename]', "readBalance");
  await page.click("#flowMode");
  await change("#processLabel span", "Transactions");
  assert.match(await source(), /process: # @name Transactions/);
  assert.equal(
    await page
      .locator("#outline [data-kind=process] span")
      .first()
      .textContent(),
    "Transactions",
  );
  await page.reload();
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    "var total: 0..2 = 0\naction Up:\n    when total < 2\n    total += 1",
  );
  await page.keyboard.press("Control+Home");
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowRight");
  for (let i = 0; i < 5; i++) await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.insertText("amount");
  assert.equal((await source()).match(/\bamount\b/g)?.length, 3);
  assert.equal(
    await page.locator("#declarations span").first().textContent(),
    "amount",
  );
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    'const Limit = 3\ntype Phase = waiting | active\nvar x: 0..Limit = 0\ndef within = x <= Limit\nexpect "Limit": always within\n# Limit\ncheck:\n    Limit in 1..3',
  );
  await change("#declarations [data-kind=const] span", "Capacity");
  assert.equal((await source()).match(/Capacity/g)?.length, 4);
  assert.match(await source(), /# Limit/);
  await change("#outline [data-kind=def] span", "bounded");
  assert.match(await source(), /expect "Limit": always bounded/);
  await page.reload();
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Home");
  for (let i = 0; i < 3; i++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Home");
  for (let i = 0; i < 13; i++) await page.keyboard.press("ArrowRight");
  for (let i = 0; i < 3; i++) await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.insertText("crimson");
  await page.waitForSelector("[data-key=crimson]");
  assert.match(await source(), /crimson: "red"/);
  await page.keyboard.press("Control+z");
  await page.waitForSelector("[data-key=red]");
  await page.reload();
}
