import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testSelection(page: Page) {
  const click = (s: string) => page.locator(s).first().click();
  const marked = page.locator("#editor .cm-linkedLine");
  const line = (text: string) =>
    page.locator("#editor .cm-line").filter({ hasText: text }).first();
  const outline = (name: string) =>
    page.locator("#outline").getByRole("button", { name, exact: true }).click();
  const current = page.locator('#outline [aria-current="location"]');
  await click("#graph");
  await outline("Go");
  await page.waitForSelector("#preview.building .edgeLabel.linkedNode");
  assert.equal(await marked.count(), 3);
  await click("#fold");
  await click("[data-key=yellow] .stateBody");
  assert.equal(await current.innerText(), "yellow");
  assert.ok(await current.isVisible());
  assert.equal(await page.textContent(".cm-linkedToken"), "yellow");
  await click(".edgeLabel");
  assert.equal(await marked.count(), 3);
  await click("#graph");
  await line("Red is reachable").click();
  assert.equal(await current.innerText(), "Red is reachable");
  await page.waitForSelector("#preview.building #expressions .linkedNode");
  await page
    .locator("#editor .cm-lineNumbers .cm-gutterElement")
    .filter({ hasText: /^9$/ })
    .click();
  await page.waitForSelector(".edgeLabel.linkedNode");
  await click("#files .file:nth-child(5) button");
  await click("#exprModeTab");
  await outline("Client");
  await page.waitForSelector("[data-key=Client].linkedNode");
  assert.ok((await marked.count()) > 1);
  await line("channel net").click();
  await page.waitForSelector("[data-key=net].linkedNode");
  await click("#examples");
  await click("#openExample");
  await page.waitForSelector(".flowNode.loop");
  await outline("Finishes");
  await page.waitForSelector("#expressions .linkedNode");
  await outline("Process");
  await page.waitForSelector("#owner.linkedNode");
  await click(".loop > .flowRow [data-op=fold]");
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  await outline("inspect_result");
  await page.waitForSelector(".flowNode.then > .linkedNode");
  assert.match(await marked.first().innerText(), /then inspect_result/);
  assert.equal(await page.locator(".loop.folded").count(), 0);
  await line("actor Worker").click();
  await page.waitForSelector("[data-key=Worker].linkedNode");
  await line("if attempts < 3").click();
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await click(".loop > .flowRow [data-op=fold]");
  const toggle = (label: string) =>
    page
      .locator("#outline")
      .getByRole("button", { name: "Collapse " + label, exact: true })
      .first()
      .click();
  await toggle("else");
  await toggle("if attempts == 3");
  await toggle("Loop");
  await toggle("Worker");
  await line("ready = true").click();
  assert.equal(await current.innerText(), "ready = true");
  assert.ok(await current.isVisible());
  assert.ok(
    await page
      .locator('#outline button[title="Expand else"]')
      .first()
      .isVisible(),
  );
  await page.waitForSelector(".statement > .linkedNode");
  assert.equal(await page.locator(".loop.folded").count(), 0);
  await page.keyboard.press("Control+Alt+BracketLeft");
  await page.waitForSelector("#editor .cm-foldPlaceholder");
  await toggle("Process");
  await click(".loop > .flowRow .flowText");
  assert.equal(await current.innerText(), "Loop");
  assert.ok(await current.isVisible());
  assert.ok((await marked.count()) > 3);
  assert.equal(await marked.locator(".cm-foldPlaceholder").count(), 0);
  await page.screenshot({ path: "dist/linked.png" });
  await click("#examples");
  await click('[data-lesson="6"]');
  await click("#openExample");
  await click(".exprValue");
  const value = await page.textContent(".cm-linkedToken");
  await click(".exprCard [data-act=fold]");
  await click(".cm-linkedToken");
  await page.waitForSelector(".exprTree .linkedNode");
  assert.equal(await page.textContent(".cm-linkedToken"), value);
  await line("actor Voter").click();
  await page.waitForSelector("[data-key=Voter].linkedNode");
  await line("yes = min").click();
  await page.waitForSelector(".statement > .linkedNode");
  await line("yes + 1").click();
  assert.match(await current.innerText(), /^yes = min/);
  await page.waitForSelector("#expressions .linkedNode");
  assert.match(await page.innerText(".exprCaption"), /Assignment/);
  await line("if agrees").click();
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await line("def decided").click();
  await page.waitForSelector("#expressions .linkedNode");
  await click(".exprCard [data-act=fold]");
  await outline("decided");
  await page.waitForSelector(".exprCard:not(.closed) > .exprRow.linkedNode");
  await page.waitForSelector("#expressions .linkedNode");
  assert.match(await page.innerText(".exprCaption"), /Definition/);
  await click("#files .file:nth-child(6) button");
  await line("receive Work from jobs").click();
  assert.equal(await current.innerText(), "receive Work from jobs");
  assert.equal(
    await current
      .locator("xpath=ancestor::li[3]/div/button[@data-kind='actor']")
      .innerText(),
    "Worker",
  );
  await line("send Work on jobs").click();
  assert.equal(await current.innerText(), "send Work on jobs");
  assert.equal(
    await current
      .locator("xpath=ancestor::li[3]/div/button[@data-kind='actor']")
      .innerText(),
    "Producer",
  );
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(
    Array.from({ length: 36 }, (_, i) => "const item" + i + " = " + i).join(
      "\n",
    ),
  );
  await page.locator("#outline").evaluate((el) => (el.scrollTop = 0));
  await line("const item35").click();
  assert.equal(await current.innerText(), "item35");
  assert.ok(
    await current.evaluate((el) => {
      const panel = el.closest("#outline");
      if (!panel) throw Error("Missing outline");
      const bounds = panel.getBoundingClientRect();
      return (
        panel.scrollTop > 0 &&
        el.getBoundingClientRect().bottom <= bounds.bottom + 1
      );
    }),
  );
  assert.ok(
    await page
      .locator("#editor .cm-content")
      .evaluate((el) => el === document.activeElement),
  );
  await page.reload();
}
