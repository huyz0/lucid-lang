import type { Page } from "playwright-core";
import assert from "node:assert/strict";

export async function testFixSurfaces(page: Page) {
  const click = (selector: string) => page.locator(selector).first().click();
  const edit = async (source: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(source);
    await page.waitForSelector("#results .issueFix");
  };
  const preview = async (selector: string) => {
    await click(selector);
    return page.innerText("#quickFixes .fixPreview");
  };
  const cancel = async () => {
    await page.keyboard.press("Escape");
    await page.waitForSelector("#quickFixes", { state: "hidden" });
  };
  const apply = async () => {
    await click("#quickFixes [role=menuitem]");
    await page.waitForSelector("#badge.ok");
    assert.equal(
      await page.locator(".issueFix:visible,.fixBulb:visible").count(),
      0,
    );
  };
  await edit(
    'model "Retry"\nactor Worker:\n    var ready: bool = false\n    process:\n        loop:\n            if reedy:\n                stop\n            else:\n                stop',
  );
  await click("#flowMode");
  const gutter = await preview(".fixBulb");
  await cancel();
  assert.equal(await preview("#results .issueFix"), gutter);
  await cancel();
  const outlineFix = "#outline .issueFix:visible";
  assert.equal(await preview(outlineFix), gutter);
  await cancel();
  assert.ok(
    await page
      .locator(outlineFix)
      .first()
      .evaluate((el) => el === document.activeElement),
  );
  await click("#outline .issueJump:visible");
  await page.waitForSelector(".flowNode.if > .linkedNode");
  await click(".loop > .flowRow [data-op=fold]");
  assert.equal(await preview(".loop > .flowRow .issueFix"), gutter);
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/quick-fix-badge.png" });
  await apply();
  await page.waitForSelector(".flowNode.if > .linkedNode");
  assert.match(await page.innerText("#outline [aria-current]"), /ready/);
  await page.keyboard.press("Control+z");
  await page.waitForSelector("#results .issueFix");
  await click("#systemMode");
  assert.equal(
    await preview("#world .systemCard > .issueBadge .issueFix"),
    gutter,
  );
  await cancel();
  assert.equal(await preview("#results .issueFix"), gutter);
  await apply();
  assert.match(await page.innerText("#editor .cm-content"), /if ready:/);
  await click("#theme");
  await edit("actor Worker (may pause):\n    process:\n        stop");
  await click("#systemMode");
  const warning = await preview("#results .issueFix");
  await page.screenshot({ path: "dist/quick-fix-validation.png" });
  await cancel();
  assert.equal(await preview("#world .issueBadge.warn .issueFix"), warning);
  await apply();
  assert.doesNotMatch(await page.innerText("#editor .cm-content"), /may pause/);
  await page.keyboard.press("Control+z");
  await page.waitForSelector("#outline .issueBadge.warn .issueFix");
  assert.equal(await preview(outlineFix), warning);
  await apply();
  assert.doesNotMatch(await page.innerText("#editor .cm-content"), /may pause/);
  await edit("var x: 0..1 = 0\ndone when true\ncheck:\n    memory approximate");
  await preview("#results .issueFix");
  await apply();
  assert.match(await page.innerText("#editor .cm-content"), /memory exact/);
  await edit(
    'var ready: bool = true\ndone when true\nexpect "Check": always reedy',
  );
  await click("#exprModeTab");
  await page.locator("#results button.bad").first().click();
  await preview("#expressions .issueFix:visible");
  await apply();
  await page.waitForSelector('.exprPreview:has-text("ready")');
  await edit(
    "actor Worker:\n    var ready: bool = false\n    process:\n        loop:\n            if reedy:\n                assert reedy",
  );
  await click("#flowMode");
  await click(".loop > .flowRow [data-op=fold]");
  await preview(".loop > .flowRow .issueFix");
  const choices = page.locator("#quickFixes [role=menuitem]:not(.reviewAll)");
  assert.equal(await choices.count(), 2);
  assert.match(await choices.last().innerText(), /Line 6/);
  await cancel();
  await click('#outline button[title="Collapse Worker"]');
  await preview(outlineFix);
  assert.equal(await choices.count(), 2);
  assert.match(await choices.last().innerText(), /Line 6/);
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/outline-fixes.png" });
  await choices.last().click();
  await page.waitForSelector("#results .issueFix");
  assert.match(
    await page.innerText("#editor .cm-content"),
    /if reedy:[\s\S]*assert ready/,
  );
  await page.waitForSelector(".flowNode.statement > .linkedNode");
  assert.match(await page.innerText("#outline [aria-current]"), /assert ready/);
  assert.equal(await page.locator("#outline .issueFix:visible").count(), 1);
  await page.reload();
}
