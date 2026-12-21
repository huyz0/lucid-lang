import { visibleBox } from "./test-helpers.ts";
import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testSystem(page: Page) {
  const click = (s: string) => page.click(s);
  const fill = (name: string, text: string) => page.fill("#" + name, text);
  const submit = () => click("dialog .primary");
  const text = () => page.innerText(".cm-content");
  const edit = async (source: string) => {
    await click(".cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(source);
  };
  const drag = async (from: string, to: string) => {
    const a = await visibleBox(
      page.locator("[data-key=" + from + "] .port.right"),
    );
    const b = await visibleBox(
      page.locator("[data-key=" + to + "] .sysHeader"),
    );
    await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
    await page.mouse.down();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 12 });
    await page.mouse.up();
  };
  await click("#files .file:nth-child(5) button");
  await page.waitForSelector("[data-key=Client]");
  await page.waitForSelector("#results button");
  assert.equal(await page.locator(".messageLabel").count(), 4);
  await page.screenshot({ path: "dist/system.png" });
  await page.press("[data-key=net] .sysHeader", "Enter");
  await fill("capacity", "1");
  await submit();
  assert.match(await text(), /channel net: Msg max 1 \(lossy\)/);
  await click("#files .file:nth-child(4) button");
  await page.waitForSelector('[data-step="2"]');
  await page.waitForSelector("#results button");
  await page.screenshot({ path: "dist/process.png" });
  await page.press('[data-step="1"]', "Enter");
  await fill("stepName", "read_balance");
  await submit();
  assert.match(await text(), /then read_balance/);
  await click("#undoEdit");
  assert.match(await text(), /then read_bob/);
  await click("#add");
  await fill("name", "network");
  await page.press("#name", "Enter");
  await click("#systemMode");
  await click("#startActor");
  await fill("actorName", "Sender");
  await submit();
  await click("#addActor");
  await fill("actorName", "Receiver");
  await submit();
  await click("#addChannel");
  await submit();
  await click("#arrange");
  await drag("Sender", "net");
  await submit();
  await drag("net", "Receiver");
  await fill("statements", "active = true");
  await submit();
  await page.waitForSelector("#badge.ok");
  assert.match(await text(), /on Ping from net:/);
  await page
    .locator("#addProcess")
    .dragTo(page.locator("[data-key=Sender] .sysHeader"));
  await fill("statements", "active = true");
  await submit();
  await page
    .locator("#addProcess")
    .dragTo(page.locator("[data-key=Sender] .sysHeader"));
  await fill("stepName", "finishWork");
  await page.selectOption("#template", { label: "Set active to false" });
  await submit();
  await page.waitForSelector("#badge.ok");
  const before = await text();
  assert.match(before, /then finishWork/);
  await edit(
    before
      .replace("finishWork", "working")
      .replaceAll("net: Msg", "net: Msg")
      .replace("send Ping on net", "send Pong on net # preserve"),
  );
  await page.waitForSelector('.procStep:has-text("working")');
  await page.dblclick('.messageLabel:has-text("Pong")');
  await fill("message", "Ping");
  await submit();
  assert.match(await text(), /send Ping on net # preserve/);
  await page.waitForSelector("#badge.ok");
  await page.reload();
  await click("#files .file:nth-child(6) button");
  await page.waitForSelector("[data-key=Producer]");
  await page.waitForSelector("#badge.ok");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/pipeline.png" });
  const steps = page.locator("[data-key=Worker] .procStep");
  await steps.nth(1).dragTo(steps.nth(2));
  assert.match(await text(), /then finish[\s\S]+then execute/);
  await click("#undoEdit");
  await page.waitForSelector("#badge.ok");
  await click("#theme");
  await click("#wide");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/system-light.png" });
  await page.reload();
}
