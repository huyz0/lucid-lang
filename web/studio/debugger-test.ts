import type { Page } from "playwright-core";
import assert from "node:assert/strict";

/** A walk after a check that ran out of time, with the files of the model. */
export async function testWalkWithFiles(page: Page) {
  const panel = page.locator("#debugger");
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Home");
  await page.keyboard.insertText(
    "var a: 0..5000 = 0\naction A:\n    when a < 5000 and (all i, j in 0..1000: i + j >= 0)\n    a += 1\n",
  );
  await page.click("#debugTab");
  await panel.getByText("Checking…").waitFor();
  await page.clock.fastForward(1000);
  await page.waitForTimeout(300);
  await page.clock.fastForward(15000);
  await page.getByText("Check exceeded 15 seconds.").waitFor();
  await panel.getByRole("button", { name: "Choose every step" }).click();
  await panel.locator(".debugHead").getByText("0. initial state").waitFor();
  assert.match(await panel.innerText(), /Lib\.Inner\.n/);
  await page.click("#buildTab");
}

/** The debugger: runs of a check, walks, breakpoints and values. */
export async function testDebugger(page: Page) {
  const panel = page.locator("#debugger");
  const head = panel.locator(".debugHead b");
  const marked = page.locator("#editor .cm-stepLine");
  const dots = page.locator("#editor .cm-breakpoints .breakpoint");
  const section = (title: string) =>
    panel.locator("section").filter({
      has: page.locator("h3").getByText(title, { exact: true }),
    });
  const press = (command: string) =>
    panel.locator(`[data-command=${command}]`).click();
  const at = async (name: string) => {
    await head.getByText(name, { exact: true }).waitFor();
  };
  const edit = async (source: string) => {
    await page.focus("#editor .cm-content");
    await page.keyboard.press("Control+a");
    await page.keyboard.insertText(source);
  };
  /** Waits for the check of the text in the editor. */
  const checked = () =>
    page.waitForFunction(
      () => document.querySelector("#badge")?.textContent !== "",
    );
  const gutter = async (line: number) => {
    // After another file is opened, the gutter stays beside other lines until
    // the next frame. A click before that would hit one of them.
    await page.waitForFunction((at) => {
      const [row, code] = [".cm-breakpoints .cm-gutterElement", ".cm-line"].map(
        (all) =>
          document
            .querySelectorAll("#editor " + all)
            [at]?.getBoundingClientRect().top,
      );
      return row != null && code != null && Math.abs(row - code) < 1;
    }, line - 1);
    await page
      .locator("#editor .cm-breakpoints .cm-gutterElement")
      .nth(line - 1)
      .click();
  };
  const value = (name: string) =>
    section("Values")
      .locator("p, summary")
      .filter({
        has: page.locator("span").getByText(name, { exact: true }),
      })
      .last()
      .locator("code");

  const own = section("Choose every step");
  // Rules that every model has can be stepped through, and rules that hold.
  const rule = (name: string) =>
    page.locator("#results .checkRow").filter({ hasText: name });
  await edit(
    'var x: 0..1 = 0\naction Up:\n    when x < 1\n    x += 1\nexpect "one": possible x == 1\n',
  );
  await rule("one").getByText("Debug").click();
  await panel.getByText('This run shows "one".').waitFor();
  await rule("no deadlock").getByText("Debug").click();
  await panel.getByText('This run breaks "no deadlock".').waitFor();
  const told = page.locator("#debugStatus");
  assert.match(await told.innerText(), /^0\. initial state/);

  // Along the run that breaks a rule, and back.
  await page.locator("#files .file button").getByText("transfer.qed").click();
  await rule("money is conserved").getByText("Debug").click();
  await at("0. initial state");
  assert.match(await panel.innerText(), /This run breaks "money is conserved"/);
  assert.equal(await marked.count(), 0);
  await press("next");
  await at("1. Transfer[1] ran step start");
  assert.match(await marked.innerText(), /a = alice/);
  assert.equal(await value("alice").innerText(), "50");
  assert.match(await told.innerText(), /^1\. Transfer\[1\] ran step start/);
  await page.keyboard.press("F10");
  await at("2. Transfer[2] ran step start");
  await page.keyboard.press("Alt+F10");
  await at("1. Transfer[1] ran step start");
  await press("continue");
  await at("6. Transfer[2] ran step write");
  await panel.locator(".bad").getByText("Broken here:").waitFor();
  assert.equal(await value("money is conserved").innerText(), "broken here");
  await press("continue");
  await panel.getByText("The run ends here.").waitFor();

  // What was opened stays open. A click in the code does not leave the run.
  await section("Values").locator("summary").getByText("Transfer[1]").click();
  await value("b").waitFor();
  await press("stepBack");
  await at("5. Transfer[2] ran step read_bob");
  await value("b").waitFor();
  await page.locator("#editor .cm-line").nth(3).click();
  await head.waitFor();

  // An earlier step of the run can be looked at, and gone back to.
  const run = section("The run so far").locator("button");
  assert.equal(await run.count(), 6);
  await run.getByText("1. Transfer[1] ran step start").click();
  await at("1. Transfer[1] ran step start");
  assert.equal(await run.count(), 6);
  assert.match(await marked.innerText(), /a = alice/);
  await panel.getByRole("button", { name: "Go back to this step" }).click();
  await panel.getByText("What can happen next").waitFor();
  assert.equal(await run.count(), 2);

  // Expressions, right and wrong, at each step.
  const watch = panel.getByLabel("Expression to watch");
  const watched = section("Watch").locator("code");
  for (const expression of ["alice + a", "nothing", "(alice, bob)"]) {
    await watch.fill(expression);
    await watch.press("Enter");
    await section("Watch").locator("span").getByText(expression).waitFor();
  }
  assert.equal(await watched.nth(0).innerText(), "100");
  assert.match(await watched.nth(1).innerText(), /not defined/);
  await section("Watch").locator("summary").click();
  await section("Watch").locator("summary + p code").waitFor();
  await panel.getByRole("button", { name: "Stop watching nothing" }).click();
  await panel.getByText("not defined").waitFor({ state: "detached" });
  // Text that is not entered yet is still there after a step.
  await watch.fill("all i, j in 0..700: i + j >= 0");
  await watch.press("Enter");
  await watch.pressSequentially("bob", { delay: 60 });
  await section("Watch").getByText("true").waitFor();
  assert.equal(await watch.inputValue(), "bob");
  await panel.getByRole("button", { name: "Stop watching all i" }).click();
  await section("Watch").getByText("true").waitFor({ state: "detached" });
  await page.keyboard.press("F10");
  await at("2. Transfer[2] ran step start");
  assert.equal(await watch.inputValue(), "bob");
  await watch.fill("");

  // Another way from here: the steps after it are forgotten.
  const next = section("What can happen next").locator("button");
  await next.getByText("Transfer[1] ran step read_bob").click();
  await at("3. Transfer[1] ran step read_bob");
  await press("restartFrame");
  await at("0. initial state");
  await press("stepBack");
  await panel.getByText("This is where the run starts.").waitFor();

  // Breakpoints: the last step has lines 16 and 17.
  await gutter(17);
  assert.equal(await dots.count(), 1);
  await press("continue");
  await at("4. Transfer[1] ran step write");
  await gutter(17);
  assert.equal(await dots.count(), 0);
  await gutter(4);
  // It moves to the next line that has a step.
  await page.waitForFunction(() => {
    const dot = document.querySelector(".cm-breakpoints .breakpoint");
    const line = [...document.querySelectorAll(".cm-line")].find((l) =>
      l.textContent.includes("a = alice"),
    );
    if (!dot || !line) return false;
    const [a, b] = [dot, line].map((e) => e.getBoundingClientRect().top);
    return Math.abs((a ?? 0) - (b ?? 0)) < 16;
  });
  await press("stop");
  await section("Choose every step").waitFor();
  assert.equal(await marked.count(), 0);

  // A double click takes one step, and so does a click before the next page.
  await own.getByRole("button").click();
  await at("0. initial state");
  await next.first().dblclick();
  await at("1. Transfer[1] ran step start");
  await page.waitForTimeout(100);
  await at("1. Transfer[1] ran step start");
  // Slower clicks at one place each take a step.
  await press("restartFrame");
  await at("0. initial state");
  await next.first().click();
  await at("1. Transfer[1] ran step start");
  await page.waitForTimeout(250);
  // The browser counts them all as one series.
  await next.first().hover();
  await page.mouse.down({ clickCount: 3 });
  await page.mouse.up({ clickCount: 3 });
  await at("2. Transfer[1] ran step read_bob");
  await press("stepBack");
  await at("1. Transfer[1] ran step start");
  await next.first().evaluate((button: HTMLElement) => {
    button.click();
    button.click();
  });
  await at("2. Transfer[1] ran step read_bob");
  await page.waitForTimeout(100);
  await at("2. Transfer[1] ran step read_bob");
  await press("stop");

  // Another tab shows its own step, and F10 is for the debugger alone.
  await own.getByRole("button").click();
  await at("0. initial state");
  await press("next");
  await at("1. Transfer[1] ran step start");
  assert.equal(await marked.count(), 1);
  await page.click("#inspect");
  assert.equal(await marked.count(), 0);
  await page.keyboard.press("F10");
  await page.click("#debugTab");
  await at("1. Transfer[1] ran step start");
  assert.match(await marked.innerText(), /a = alice/);

  // On a phone a step does not scroll the page. The code scrolls to it.
  const size = page.viewportSize();
  await page.setViewportSize({ width: 390, height: 664 });
  await page.locator("#debugTab").scrollIntoViewIfNeeded();
  const main = page.locator("main");
  await main.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  const before = await main.evaluate((node) => node.scrollTop);
  assert.ok(before > 0);
  await press("stepBack");
  await at("0. initial state");
  await press("next");
  await at("1. Transfer[1] ran step start");
  assert.equal(await main.evaluate((node) => node.scrollTop), before);
  if (size) await page.setViewportSize({ width: size.width, height: 420 });
  await page.locator("#editor .cm-scroller").evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  await press("stepBack");
  await at("0. initial state");
  await press("next");
  await at("1. Transfer[1] ran step start");
  const [code, line] = [
    await page.locator("#editor .cm-scroller").boundingBox(),
    await marked.boundingBox(),
  ];
  assert.ok(code && line);
  assert.ok(line.y >= code.y && line.y + line.height <= code.y + code.height);
  if (size) await page.setViewportSize(size);
  await press("stop");

  // The line of a step is never folded, and its mark does not stay behind.
  await own.getByRole("button").click();
  await at("0. initial state");
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Alt+[");
  await page.locator("#editor .cm-foldPlaceholder").first().waitFor();
  await press("next");
  await at("1. Transfer[1] ran step start");
  assert.match(await marked.innerText(), /a = alice/);
  await page.locator("#files .file button").getByText("bank.qed").click();
  await page.locator("#files .file button").getByText("transfer.qed").click();
  assert.equal(await marked.count(), 0);

  // A breakpoint goes when its whole line is deleted.
  const placed = async () => {
    // The editor moves the dots in the frame after an edit.
    await page.evaluate(
      () =>
        new Promise((done) =>
          requestAnimationFrame(() => requestAnimationFrame(done)),
        ),
    );
    return await page.evaluate(() => {
      const box = (element: Element) => element.getBoundingClientRect();
      const tops = [...document.querySelectorAll("#editor .breakpoint")].map(
        (dot) => box(dot).top,
      );
      return [...document.querySelectorAll("#editor .cm-line")].flatMap(
        (line, i) => {
          const { top, bottom } = box(line);
          return tops.some((dot) => dot > top && dot < bottom) ? [i + 1] : [];
        },
      );
    });
  };
  const shown = async () => {
    await placed();
    return await dots.count();
  };
  await gutter(14);
  assert.equal(await shown(), 2);
  await page.locator("#editor .cm-line").nth(13).click({ clickCount: 3 });
  await page.keyboard.press("Delete");
  assert.equal(await shown(), 1);
  // Undo brings it back, also after everything is deleted.
  await page.keyboard.press("Control+z");
  assert.equal(await shown(), 2);
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  assert.equal(await shown(), 0);
  await page.keyboard.press("Control+z");
  assert.equal(await shown(), 2);
  // Undo of two quick edits brings back only what they deleted.
  const [kept] = await placed();
  // So does undo of a line that was joined with the one above.
  await page.locator("#editor .cm-line").nth(13).click();
  await page.keyboard.press("Home");
  await page.keyboard.press("Home");
  await page.keyboard.press("Backspace");
  assert.deepEqual(await placed(), [kept]);
  await page.keyboard.press("Control+z");
  assert.deepEqual(await placed(), [kept, 14]);
  await gutter(15);
  await page.locator("#editor .cm-line").nth(13).click();
  await page.keyboard.press("Control+Shift+k");
  await page.keyboard.press("Control+Shift+k");
  assert.deepEqual(await placed(), [kept]);
  await page.keyboard.press("Control+z");
  assert.deepEqual(await placed(), [kept, 14, 15]);
  await gutter(15);
  // A rename in the picture changes many lines, and leaves the others.
  await page.click("#buildTab");
  await page.locator("#builder").getByText("alice").first().dblclick();
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText("anna");
  await page.keyboard.press("Enter");
  await page.locator("#editor .cm-line").getByText("anna").first().waitFor();
  assert.equal(await dots.count(), 2);
  await page.click("#editor .cm-content");
  await page.keyboard.press("Control+z");
  assert.equal(await page.locator("#editor").getByText("anna").count(), 0);
  assert.equal(await dots.count(), 2);
  await gutter(14);

  // Breakpoints follow their line, are kept for each draft, and F9 sets them.
  await page.locator("#files .file button").getByText("bank.qed").click();
  assert.equal(await dots.count(), 0);
  await page.locator("#files .file button").getByText("transfer.qed").click();
  assert.equal(await dots.count(), 1);
  await page.focus("#editor .cm-content");
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("F9");
  assert.equal(await dots.count(), 2);
  await page.keyboard.press("F9");
  assert.equal(await dots.count(), 1);
  await page.keyboard.insertText("# one\n# two\n");
  assert.equal(await dots.count(), 1);
  await checked();
  await page.click("#debugTab");
  await panel
    .getByRole("button", { name: "Step through money is conserved" })
    .click();
  await at("0. initial state");
  await press("continue");
  await at("1. Transfer[1] ran step start");
  // An edit ends the session.
  await page.focus("#editor .cm-content");
  await page.keyboard.insertText("#");
  await head.waitFor({ state: "detached" });
  assert.equal(await marked.count(), 0);
  await checked();

  // Constants with several values, several starts, and two rules of one name.
  await edit(
    'const N = 1\nvar x: 0..5 = any\nassume x <= 1\naction Up:\n    when x < N\n    x += 1\ndone when x >= N\nexpect "same": always x < 2\nexpect "same": always x < 3\nexpect "<img src=x>": possible x == 9\ncheck:\n    N in 1..4\n',
  );
  assert.equal(await dots.count(), 0);
  await checked();
  await page.selectOption("#model", { index: 3 });
  const runs = section("Step through a run of the check").locator("button");
  await runs.first().waitFor();
  // A rule that nothing reaches has no run.
  assert.deepEqual(await runs.locator("span").allInnerTexts(), [
    "same",
    "same",
  ]);
  await runs.nth(1).click();
  await at("0. initial state");
  await panel.getByText("with N = 4").waitFor();
  await press("continue");
  await panel.getByText("Broken here:").waitFor();
  assert.equal(await panel.locator("img").count(), 0);
  assert.equal(await value("x").innerText(), "2");
  await press("continue");
  await panel.locator("[data-command=continue]").waitFor();
  await press("stop");
  assert.equal(await own.locator("select").count(), 0);
  const start = own.getByLabel("Initial state");
  await start.fill("7");
  await own.getByRole("button").click();
  assert.equal(await head.count(), 0, "there is no state 7");
  await start.fill("1");
  await own.getByRole("button").click();
  await at("0. initial state");
  assert.equal(await value("x").innerText(), "1");

  // Mistakes in the model.
  await edit("var x: 0..1 = y\n");
  await panel.getByText("The model has mistakes.").waitFor();
  await edit("var x: 0..1 = 0\naction Up:\n    x += 1\ndone when false\n");
  await runs.first().click();
  await at("0. initial state");
  await press("next");
  await at("1. Up");
  await press("next");
  await panel.locator(".bad").getByText("goes wrong").first().waitFor();

  // The graph of a large model still answers afterwards.
  await page
    .locator("#files .file button")
    .getByText("parking-garage.qed")
    .click();
  await checked();
  await own.getByRole("button").click();
  await at("0. initial state");
  await page.click("#graph");
  await page.locator("#canvas .cluster, #canvas .node").first().click();
  await page.waitForSelector("#controls small");

  // A check that runs out of time leaves its constants and starts to walk.
  await page.clock.install();
  await edit(
    "const N = 1\nvar x: 0..9 = any\nassume x < N\nvar a: 0..5000 = 0\naction A:\n    when a < 5000 and (all i, j in 0..1000: i + j >= 0)\n    a += 1\ncheck:\n    N in 1..3\n",
  );
  await page.click("#debugTab");
  await panel.getByText("Checking…").waitFor();
  await page.clock.fastForward(1000);
  await page.waitForTimeout(300);
  await page.clock.fastForward(15000);
  await page.getByText("Check exceeded 15 seconds.").waitFor();
  await own.locator("select").selectOption("N = 3");
  await start.fill("2");
  await own.getByRole("button").click();
  await panel.getByText("with N = 3 is yours").waitFor();
  assert.equal(await value("x").innerText(), "2");

  // So does a question that takes too long. The next check works again.
  await edit("var x: 0..1 = 0\naction Up:\n    x = 1\n");
  await page.clock.fastForward(1000);
  await own.getByRole("button").click();
  await at("0. initial state");
  await watch.fill("all i, j in 0..9000: i + j >= x");
  await watch.press("Enter");
  await page.waitForTimeout(300);
  await page.clock.fastForward(15000);
  const slow = "all i, j in 0..9000: i + j >= x";
  await panel.getByText(`"${slow}" took longer than 15 seconds`).waitFor();
  assert.equal(await marked.count(), 0);
  // The results are back, and the reason is still there.
  await own.getByRole("button").waitFor();
  assert.equal(await page.locator("#badge").innerText(), "All passed");
  await panel.getByText(`"${slow}" took longer than 15 seconds`).waitFor();
  // The expression is not watched any more, but can be corrected.
  const walk = async () => {
    await page.click("#validate");
    await page.click("#debugTab");
    await own.getByRole("button").click();
    await at("0. initial state");
  };
  await walk();
  assert.equal(await watched.count(), 2, "those from before");
  assert.equal(await watch.inputValue(), slow);

  // Nor one that breaks the checker.
  await watch.fill("x" + " + x".repeat(1000));
  await watch.press("Enter");
  await panel.getByText("stopped unexpectedly").waitFor();
  await own.getByRole("button").click();
  await at("0. initial state");
  assert.equal(await watched.count(), 2, "those from before");

  // Another tab in between does not disturb the start.
  await press("stop");
  await own.getByRole("button").waitFor();
  await page.evaluate(() => {
    document.querySelector<HTMLElement>(".debugOwn button")?.click();
    document.getElementById("debugTab")?.click();
  });
  await at("0. initial state");

  // The focus stays in the debugger when its button goes away.
  await next.first().focus();
  await page.keyboard.press("Enter");
  await at("1. Up");
  await next.first().waitFor();
  await run.last().click();
  await panel.getByRole("button", { name: "Go back to this step" }).focus();
  await page.keyboard.press("Enter");
  await panel.getByText("What can happen next").waitFor();
  assert.equal(
    await page.evaluate(() =>
      document.activeElement?.getAttribute("data-command"),
    ),
    "next",
  );

  // Stop does not wait for an answer.
  await watch.fill(slow);
  await watch.press("Enter");
  await press("stop");
  await own.getByRole("button").waitFor();
  await page.clock.fastForward(16000);
  assert.equal(await panel.getByText("15 seconds").count(), 0);
  assert.equal(await page.locator("#badge").innerText(), "All passed");

  // It comes back to the constants that were chosen.
  await edit(
    "const N = 1\nvar x: 0..5 = 0\naction Up:\n    x = N\ncheck:\n    N in 1..4\n",
  );
  await page.clock.fastForward(1000);
  await checked();
  await page.selectOption("#model", { index: 2 });
  await own.getByRole("button").click();
  await panel.getByText("with N = 3 is yours").waitFor();
  await watch.fill(slow);
  await watch.press("Enter");
  await press("stop");
  await own.getByRole("button").waitFor();
  assert.equal(await page.locator("#model").inputValue(), "2");

  // A quick Stop does not check again, and another start does not wait.
  const took = await page.locator("#duration").innerText();
  await own.getByRole("button").click();
  await panel.getByText("with N = 3 is yours").waitFor();
  await page.evaluate(() => {
    for (const command of ["next", "stop"])
      document.querySelector<HTMLElement>(`[data-command=${command}]`)?.click();
  });
  await own.getByRole("button").waitFor();
  assert.equal(await page.locator("#duration").innerText(), took);
  // Nor does another model or another start. The page does not wait either.
  await own.getByRole("button").click();
  await panel.getByText("with N = 3 is yours").waitFor();
  await watch.fill(slow);
  await watch.press("Enter");
  await section("Watch").locator("p", { hasText: slow }).waitFor();
  await page.waitForTimeout(1200);
  await page.selectOption("#model", { index: 1 });
  await own.getByRole("button").click();
  await panel.getByText("with N = 2 is yours").waitFor();
  assert.equal(await watched.count(), 2, "the slow one is not there yet");
  await page.waitForTimeout(1200);
  await page.evaluate(() => {
    document.querySelector<HTMLElement>("#validate")?.click();
  });
  await own.getByRole("button").click();
  await panel.getByText("is yours").waitFor();
  await press("stop");

  // Without the results of a check, another worker takes over at once.
  await edit(
    "var x: 0..5000 = 0\naction A:\n    when x < 5000 and (all i, j in 0..1000: i + j >= 0)\n    x += 1\n",
  );
  await page.clock.fastForward(1000);
  await page.waitForTimeout(300);
  await page.clock.fastForward(15000);
  await page.getByText("Check exceeded 15 seconds.").waitFor();
  await own.getByRole("button").click();
  await at("0. initial state");
  await watch.fill(slow);
  await watch.press("Enter");
  await press("stop");
  await own.getByRole("button").click();
  await panel.getByText("Starting…").waitFor();
  await page.reload();
}
