// Run after building Studio. Pass the directory created by the bank replay test.
import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { join } from "node:path";
import { existsSync, readFileSync } from "node:fs";
import { readReplay } from "./replay.ts";

const dir = process.argv[2];
assert(dir, "Expected a directory of bank reports");
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 900 },
  });
  page.setDefaultTimeout(5000);
  const errors: Error[] = [];
  page.on("pageerror", (e) => {
    errors.push(e);
    console.error(e);
  });
  const linked = page.locator("#linkedSource"),
    mark = linked.locator("mark").first();
  const selected = async (role: string) => {
    assert.equal(
      await linked.locator('[aria-pressed="true"]').getAttribute("data-role"),
      role,
    );
  };
  for (const lang of ["java", "kt", "go", "rs", "ts"]) {
    for (const fault of ["reopen", "dynamic"]) {
      const file = join(dir, lang + "-" + fault + ".json");
      if (!existsSync(file)) continue;
      console.log(lang, fault);
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", file);
      await linked.waitFor({ state: "visible" });
      await selected("capture");
      await page.click("#next");
      await selected("suspend");
      await page.click("#next");
      await page.click("#next");
      await selected(fault === "reopen" ? "presence-only" : "dynamic-credit");
      assert.match(
        await mark.innerText(),
        fault === "reopen" ? /old_?target/i : /target\.balance.*-/,
      );
      if (lang === "java")
        await page.screenshot({ path: join(dir, fault + "-error.png") });
    }
    for (const fault of ["open", "close"]) {
      const file = join(dir, lang + "-" + fault + ".json");
      if (!existsSync(file)) continue;
      console.log(lang, fault);
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", file);
      await linked.waitFor({ state: "visible" });
      await page.click("#next");
      await page.click("#next");
      await selected(fault === "open" ? "insert" : "delete");
      const code = (await linked.locator("mark").allTextContents()).join("\n");
      assert.match(code, fault === "open" ? /9/ : /(remove|delete).*1/);
      if (lang === "java")
        await page.screenshot({ path: join(dir, fault + "-error.png") });
    }
    for (const fault of ["lookup", "reassign"]) {
      const file = join(dir, lang + "-" + fault + ".json");
      if (!existsSync(file)) continue;
      console.log(lang, fault);
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", file);
      await linked.waitFor({ state: "visible" });
      await page.click("#next");
      await page.click("#next");
      await selected("route");
      assert.match(
        await mark.innerText(),
        fault === "lookup" ? /second .*accounts.*1/ : /destination = source/,
      );
      if (lang === "java")
        await page.screenshot({ path: join(dir, fault + "-error.png") });
      await linked.locator('[data-role="alias-write"]').first().click();
      assert.match(await mark.innerText(), /balance/);
    }
    const alias = join(dir, lang + "-alias.json");
    if (existsSync(alias)) {
      console.log(lang, "alias");
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", alias);
      await linked.waitFor({ state: "visible" });
      await page.click("#next");
      await page.click("#next");
      await selected("misdirected");
      assert.match(await mark.innerText(), /payee .*source/);
      assert.match(
        (await linked.locator("strong").getAttribute("title")) ?? "",
        /reverse/i,
      );
      if (lang === "java")
        await page.screenshot({ path: join(dir, "alias-error.png") });
      await linked.locator('[data-role="allocation"]').click();
      assert.match(
        (await linked.locator("mark").allTextContents()).join("\n"),
        /Account/,
      );
    }
    const dispatch = join(dir, lang + "-dispatch.json");
    if (existsSync(dispatch)) {
      console.log(lang, "dispatch");
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", dispatch);
      await linked.waitFor({ state: "visible" });
      await page.click("#next");
      await page.click("#next");
      await selected("write");
      assert.match(await mark.innerText(), /b \+ 9/);
      assert.match(
        (await linked.locator("strong").getAttribute("title")) ?? "",
        /reverse/i,
      );
      if (lang === "java")
        await page.screenshot({ path: join(dir, "dispatch-error.png") });
      await linked.locator('[data-role="dispatch"]').click();
      assert.match(await mark.innerText(), /writer\.post/);
      await linked.locator('[data-role="interface"]').click();
      assert.match(await mark.innerText(), /post/);
    }
    const helper = join(dir, lang + "-helper.json");
    if (existsSync(helper)) {
      console.log(lang, "helper");
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", helper);
      await linked.waitFor({ state: "visible" });
      await selected("guard");
      await page.click("#next");
      await selected("ensures");
      await page.click("#next");
      await selected("helper");
      assert.match(await mark.innerText(), /value \+ 8/);
      assert.match(await page.innerText("#editor .cm-linkedLine"), /bob \+ 10/);
      if (lang === "java")
        await page.screenshot({ path: join(dir, "helper-error.png") });
      await linked.locator('[data-role="call"]').first().click();
      assert.match(await mark.innerText(), /add_?funds\(value\) \+ 1/i);
      assert.match(await page.innerText("#editor .cm-linkedLine"), /bob \+ 10/);
      await linked.locator('[data-role="write"]').first().click();
      assert.match(await mark.innerText(), /credit\(/);
    }
    for (const kind of ["safe", "strict", "racy", "log"]) {
      const file = join(dir, lang + "-" + kind + ".json");
      const report = readReplay(readFileSync(file, "utf8"));
      console.log(lang, kind);
      await page.goto(new URL("./dist/index.html", import.meta.url).href);
      await page.setInputFiles("#replayFile", file);
      await linked.waitFor({ state: "visible" });
      assert.match(await linked.innerText(), /Teller.transfer/);
      const [run] = report.runs;
      assert.ok(run);
      assert((await page.innerText("#canvas")).includes(run.status));
      if (kind !== "safe")
        assert.match(await page.innerText("#status"), /Implementation failed/);
      if (kind === "safe") {
        await selected("action");
      } else if (kind === "strict") {
        await selected("guard");
        assert.match((await mark.textContent()) ?? "", /(>|<=) 10/);
        assert.match(
          await page.innerText("#editor .cm-linkedLine"),
          /when alice/,
        );
        if (lang === "kt")
          await page.screenshot({ path: join(dir, "strict-guard.png") });
        await linked.locator('[data-role="enabled"]').click();
        assert.match(await mark.innerText(), /@lucid.enabled/);
      } else {
        if (kind === "racy") {
          await selected("read");
          await page.click("#next");
          await selected("commit");
          await page.click("#next");
          await selected("ensures");
          assert.match(await page.innerText("#canvas"), /Expected after both/);
        }
        await page.click("#next");
        await selected("write");
        if (kind === "log") {
          assert.match(
            (await linked.locator("strong").getAttribute("title")) ?? "",
            /reverse/i,
          );
        }
        assert.match(await mark.innerText(), /debit\(/);
        assert.match((await mark.getAttribute("class")) ?? "", /fault/);
        assert.match(
          await page.innerText("#editor .cm-linkedLine"),
          /let lucidNext/,
        );
        if (kind === "racy") {
          assert.match(
            await page.innerText("#canvas"),
            /Expected 10 · Actual 20/,
          );
          assert.match(
            await page.innerText("#canvas"),
            /Expected 20 · Actual 10/,
          );
        }
        if (lang === "java" && kind === "racy")
          await page.screenshot({ path: join(dir, "lost-update.png") });
        await linked.locator('[data-role="ensures"]').nth(1).click();
        assert.match(await mark.innerText(), /old\(bob\)/);
        assert.match(
          await page.innerText("#editor .cm-linkedLine"),
          /bob \+ 10/,
        );
        await linked.locator('[data-role="helper"]').first().click();
        assert.match(await mark.innerText(), /value - 9/);
        assert.match(
          (await linked.locator("strong").getAttribute("title")) ?? "",
          /ledger/i,
        );
        await linked.locator('[data-role="call"]').first().click();
        assert.match(await mark.innerText(), /subtract_?funds\(value\) - 1/i);
        assert.match(
          (await linked.locator("strong").getAttribute("title")) ?? "",
          /math/i,
        );
        await linked.locator('[data-role="yield"]').click();
        assert.match(await mark.innerText(), /@lucid.yield/);
        assert.match(
          (await linked.locator("strong").getAttribute("title")) ?? "",
          /racy/i,
        );
        await page.click("#prev");
      }
      await linked.locator('[data-role="action"]').click();
      assert.match(await mark.innerText(), /@lucid.action Teller.transfer/);
      assert.equal(
        await linked.locator("strong").getAttribute("title"),
        report.path,
      );
      assert.match(
        await page.innerText("#editor .cm-linkedLine"),
        /action transfer/,
      );
      await page.click("#reset");
      assert(await linked.isHidden());
      if (kind === "safe") {
        await page
          .locator("#results button")
          .filter({ hasText: "Bob can get everything" })
          .click();
        await page.click("#next");
        await selected("action");
        await page.locator("#editor .cm-content").click();
        await page.keyboard.press("End");
        await page.keyboard.type(" ");
        assert(await linked.isHidden());
      }
    }
  }
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
