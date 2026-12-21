import type { Page } from "playwright-core";
import assert from "node:assert/strict";
import { planEdits } from "./fix-all.ts";

export async function testFixAll(page: Page) {
  const a = { from: 1, to: 5, line: 1, insert: "test", title: "Test edit" };
  assert.equal(planEdits([a, { ...a }]).edits.length, 1);
  assert.ok(planEdits([a, { ...a, from: 3 }]).conflicts.has(1));
  assert.ok(
    planEdits([
      { ...a, to: 1 },
      { ...a, to: 1, insert: "other" },
    ]).conflicts.has(1),
  );
  const click = (selector: string) => page.locator(selector).first().click();
  const source = async () =>
    (await page.locator("#editor .cm-line").allTextContents()).join("\n");
  const edit = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.waitForSelector("#fixAll");
  };
  const apply = async () => {
    await click("#fixReview .primary");
    await page.waitForSelector("dialog", { state: "hidden" });
  };
  const draft =
    'actor Worker:\n    var ready: bool = false\n    process:\n        loop:\n            if reedy:\n                assert reedy\n            else:\n                stop\nexpect "Finish": always True';
  await edit(draft);
  await click("#flowMode");
  await click("#fixAll");
  assert.equal(await page.locator("#fixReview .fixPreview code").count(), 6);
  await click("#fixReview input");
  assert.match(await page.innerText(".reviewSummary"), /2 changes.*1 skipped/);
  await click("#fixReview .reviewActions button");
  assert.equal(await source(), draft);
  await click('#outline button[title="Collapse Worker"]');
  await click("#outline .issueFix:visible");
  await click(".reviewAll");
  assert.equal(await page.locator("#fixReview .fixPreview code").count(), 4);
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "dist/fix-all.png" });
  await apply();
  await page.waitForSelector("#results .issueFix");
  assert.equal(await source(), draft.replaceAll("reedy", "ready"));
  assert.equal(await page.locator("#results .issueFix").count(), 1);
  await page.waitForSelector(".if > .flowRow.linkedNode");
  assert.match(await page.innerText("#outline [aria-current]"), /if ready/);
  await page.keyboard.press("Control+z");
  await page.waitForSelector("#fixAll");
  assert.equal(await source(), draft);
  await click(".loop > .flowRow [data-op=fold]");
  await click(".loop > .flowRow .issueFix");
  await click(".reviewAll");
  await apply();
  await page.waitForSelector("#results .issueFix");
  assert.equal(await source(), draft.replaceAll("reedy", "ready"));
  await click("#fixAll");
  await apply();
  await page.waitForSelector("#badge.ok");
  assert.equal(
    await source(),
    draft.replaceAll("reedy", "ready").replace("True", "true"),
  );
  await click("#theme");
  await edit(
    "var x: 0..1 = 0\ndone when true\ncheck:\n    memory approximate\n    strategy other",
  );
  await click("#fixAll");
  await page.screenshot({ path: "dist/fix-all-warnings.png" });
  await apply();
  await page.waitForSelector("#badge.ok");
  assert.match(await source(), /memory exact\n    strategy random/);
  await edit(
    'var ready: bool = true\ndone when true\nexpect "A": always (reedy and reedy)',
  );
  await click("#fixAll");
  assert.match(await page.innerText(".reviewSummary"), /2 changes on 1 line/);
  assert.match(
    await page.innerText('#fixReview code[data-sign="+"]'),
    /ready and ready/,
  );
  await apply();
  await page.waitForSelector("#badge.ok");
  await edit(
    "var x: bool = false\naction Up:\n    x == true\naction Down:\n    x == false",
  );
  await click("#fixAll");
  assert.ok(await page.locator("#fixReview .primary").isDisabled());
  for (const select of await page.locator("#fixReview select").all())
    await select.selectOption("1");
  await apply();
  await page.waitForSelector("#badge.ok");
  assert.doesNotMatch(await source(), /==/);
  await page.reload();
}
