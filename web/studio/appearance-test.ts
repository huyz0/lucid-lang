import type { Page } from "playwright-core";
import assert from "node:assert/strict";
export async function testAppearance(page: Page) {
  const edit = async (text: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(text);
    await page.click("#validate");
    await page.waitForSelector("#badge.ok");
  };
  const color = (target: string) =>
    page.getByLabel("Colour for " + target, { exact: true });
  const source = async () =>
    (await page.locator("#editor .cm-line").allTextContents()).join("\n");
  const checkBoxes = async (selector: string) => {
    const overlaps = await page.locator(selector).evaluateAll((els) => {
      const rects = els.map((e) => e.getBoundingClientRect());
      return rects.some((r, i) =>
        rects
          .slice(i + 1)
          .some(
            (o) =>
              r.left < o.right &&
              o.left < r.right &&
              r.top < o.bottom &&
              o.top < r.bottom,
          ),
      );
    });
    assert.equal(overlaps, false, selector);
  };
  const base = `type Color = red | green
var light: Color = red

action SwitchToAvailable:
    when light == red
    light = green

action SwitchToUnavailable:
    when light == green
    light = red`;
  await edit(base);
  await page.click("#graph");
  assert.equal(
    await page
      .locator("#canvas .node")
      .first()
      .evaluate((e) => e.style.color),
    "var(--accent)",
  );
  await page.click("#buildTab");
  await page.click("#statesMode");
  await checkBoxes("#world .stateCard,#world .edgeLabel");
  await page.click("#appearanceMode");
  await color("Color · red").selectOption("amber");
  await color("light · red").selectOption("mint");
  await color("SwitchToAvailable").selectOption("blue");
  await page.getByLabel("New condition").fill("light == green");
  await page.getByLabel("New condition").press("Enter");
  const styled = await source();
  assert.match(styled, /Color as colours {red: "amber"}/);
  assert.match(styled, /light as state colours {red: "mint"}/);
  assert.match(styled, /SwitchToAvailable as transition {colour: "blue"}/);
  assert.match(styled, /state when light == green as colour "amber"/);
  await page.click("#validate");
  await page.waitForSelector("#badge.ok");
  await page.click("#graph");
  await checkBoxes("#canvas .node,#canvas .edgeTag");
  assert.deepEqual(
    await page
      .locator("#canvas .node")
      .evaluateAll((els) => els.map((e) => e.style.color)),
    ["var(--mint)", "var(--slow)"],
  );
  assert.equal(
    await page.getAttribute('#canvas path[data-from="0"]', "stroke"),
    "var(--cyan)",
  );
  await page.click("#theme");
  await page.click(".graphLegend summary");
  await page.click("#buildTab");
  await edit(
    styled.replace('"mint"}', '"#126789"} # retained') +
      "\n    show current = light",
  );
  await page.click("#appearanceMode");
  assert.equal(await color("light · red").inputValue(), "#126789");
  await color("light · red").selectOption("green");
  assert.match(await source(), /red: "green"} # retained[\s\S]*show current/);
  await page.click('[title="Undo appearance edit"]');
  assert.equal(await color("light · red").inputValue(), "#126789");
  // A value of a module keeps the module's name.
  await edit(
    styled
      .replace("type Color", 'use "patterns/lock" as Lock\ntype Color')
      .replace('{red: "mint"}', '{Lock.red: "mint"}'),
  );
  await color("light · Lock.red").selectOption("green");
  assert.match(await source(), /light as state colours {Lock.red: "green"}/);
  await edit(styled + "\n    show next = [light, light]");
  await page.click("#inspect");
  await page.waitForSelector('#canvas article p:has-text("next") code');
  assert.equal(
    await page.locator('#canvas article p:has-text("next") code').innerText(),
    "[red, red]",
  );
  await page.click("#buildTab");
  await edit(
    'type Mood = calm | cross\nvar mood: Mood = calm\naction Swap:\n    mood = cross if mood == calm else calm\nview:\n    Mood as colours {calm: "mint"}\n    show same = mood',
  );
  await page.click("#inspect");
  for (const name of ["mood", "same"])
    await page.waitForSelector(
      `#canvas article p:has-text("${name}") code[style="color:var(--mint)"]`,
    );
  await page.click("#buildTab");
  await edit(styled);
  await page.click("#statesMode");
  await page
    .locator("#editor .cm-line")
    .filter({ hasText: "Color as colours" })
    .click();
  await page.waitForSelector("#appearance .linkedNode");
  await page.reload();
}
