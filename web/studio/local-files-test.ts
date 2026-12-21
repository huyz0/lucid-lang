import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import type { Page } from "playwright-core";

export async function testLocalFiles(page: Page) {
  const source = "type Phase = idle | running\nvar phase: Phase = idle\n";
  const dirty = page.locator("#filename.dirty");
  const warning = () =>
    page.evaluate(
      () =>
        !window.dispatchEvent(new Event("beforeunload", { cancelable: true })),
    );
  const rename = async (from: string, to: string) => {
    await page.press('[data-key="' + from + '"] .stateBody', "Enter");
    await page.fill("#stateName", to);
    await page.click("dialog .primary");
    await page.waitForSelector('[data-key="' + to + '"]');
  };
  const fallback = async () => {
    await page.evaluate(() => {
      for (const key of ["showOpenFilePicker", "showSaveFilePicker"])
        Object.defineProperty(window, key, {
          value: undefined,
          configurable: true,
        });
    });
    const chooser = page.waitForEvent("filechooser");
    await page.keyboard.press("Control+o");
    await (
      await chooser
    ).setFiles(
      ["traffic-light.lucid", "extra.lucid"].map((name) => ({
        name,
        mimeType: "text/plain",
        buffer: Buffer.from(source),
      })),
    );
    await page.waitForSelector('[data-key="idle"]');
    assert.equal(await page.innerText("#filename"), "traffic-light (2).lucid");
    assert.match(await page.innerText("#files"), /extra\.lucid/);
    await rename("idle", "waiting");
    assert.equal(await warning(), true);
    const pending = page.waitForEvent("download");
    await page.keyboard.press("Meta+Shift+s");
    await page.fill("#downloadName", "test-copy.lucid");
    await page.click("dialog .primary");
    const copy = await pending;
    assert.equal(copy.suggestedFilename(), "test-copy.lucid");
    assert.equal(
      await readFile(await copy.path(), "utf8"),
      source.replaceAll("idle", "waiting"),
    );
    await page.evaluate((text) => {
      const dataTransfer = new DataTransfer();
      dataTransfer.items.add(new File([text], "dropped.lucid"));
      dataTransfer.items.add(new File(["invalid"], "skip.txt"));
      document.body.dispatchEvent(
        new DragEvent("dragover", { dataTransfer, bubbles: true }),
      );
      document.body.dispatchEvent(
        new DragEvent("drop", { dataTransfer, bubbles: true }),
      );
    }, source);
    await page.waitForSelector('[data-key="idle"]');
    assert.equal(await page.innerText("#filename"), "dropped.lucid");
    assert.doesNotMatch(await page.innerText("#files"), /skip\.txt/);
  };

  await page.waitForSelector(".node", { state: "attached" });
  await fallback();
  const url = page.url();
  // A loopback origin served only by Playwright lets Chromium provide real
  // writable handles in its temporary profile without opening OS dialogs.
  const origin = "http://localhost/studio-test";
  await page.route(origin, (route) =>
    route.fulfill({ path: "dist/index.html", contentType: "text/html" }),
  );
  await page.goto(origin);
  await page.waitForSelector(".node", { state: "attached" });
  const initial = "\uFEFF" + source.replaceAll("\n", "\r\n");
  await page.evaluate(async (text) => {
    const dir = await navigator.storage.getDirectory();
    const file = await dir.getFileHandle("original.lucid", { create: true });
    const stream = await file.createWritable();
    await stream.write(text);
    await stream.close();
    window.showOpenFilePicker = () => Promise.resolve([file]);
    window.showSaveFilePicker = () =>
      dir.getFileHandle("copy.lucid", { create: true });
  }, initial);
  const contents = (name: string) =>
    page.evaluate(async (n) => {
      const dir = await navigator.storage.getDirectory();
      const file = await (await dir.getFileHandle(n)).getFile();
      return new TextDecoder("utf-8", { ignoreBOM: true }).decode(
        await file.arrayBuffer(),
      );
    }, name);
  await page.keyboard.press("Meta+o");
  await page.waitForSelector('[data-key="idle"]');
  assert.equal(await warning(), false);
  await rename("idle", "ready");
  await page.evaluate(() => {
    const save = window.showSaveFilePicker;
    if (!save) throw Error("Missing test picker");
    window.showSaveFilePicker = () => {
      window.showSaveFilePicker = save;
      return Promise.reject(new DOMException("Canceled", "AbortError"));
    };
  });
  await page.click("#saveOptions");
  await page.click("#saveAs");
  await page.waitForSelector("#save:enabled");
  assert.equal(await warning(), true);
  assert.equal(await contents("original.lucid"), initial);
  await page.click("#openFile");
  await page.getByText("Already open.", { exact: false }).waitFor();
  assert.match(await page.innerText(".cm-content"), /ready/);
  await page.evaluate(() => {
    Object.defineProperty(FileSystemFileHandle.prototype, "requestPermission", {
      configurable: true,
      value: () => Promise.resolve("denied"),
    });
  });
  await page.keyboard.press("Control+s");
  await page.getByText("Write permission denied.", { exact: false }).waitFor();
  assert.equal(await warning(), true);
  assert.equal(await contents("original.lucid"), initial);
  await page.evaluate(() => {
    Reflect.deleteProperty(FileSystemFileHandle.prototype, "requestPermission");
  });
  await page.keyboard.press("Control+s");
  await dirty.waitFor({ state: "detached" });
  assert.equal(
    await contents("original.lucid"),
    initial.replaceAll("idle", "ready"),
  );
  assert.equal(await warning(), false);
  await page.focus(".cm-content");
  await page.keyboard.press("Control+a");
  await page.keyboard.insertText(source.replaceAll("idle", "doneNow"));
  await page.waitForSelector('[data-key="doneNow"]');
  await page.keyboard.press("Control+Shift+s");
  await dirty.waitFor({ state: "detached" });
  assert.equal(
    await contents("copy.lucid"),
    initial.replaceAll("idle", "doneNow"),
  );
  assert.equal(
    await contents("original.lucid"),
    initial.replaceAll("idle", "ready"),
  );
  await rename("doneNow", "finished");
  await page.evaluate(async () => {
    const dir = await navigator.storage.getDirectory();
    const file = await dir.getFileHandle("copy.lucid");
    const stream = await file.createWritable();
    await stream.write("external edit");
    await stream.close();
  });
  page.once("dialog", async (d) => {
    await d.dismiss();
  });
  await page.keyboard.press("Meta+s");
  await page.getByText("Unsaved changes", { exact: true }).first().waitFor();
  assert.equal(await contents("copy.lucid"), "external edit");
  page.once("dialog", async (d) => {
    await d.accept();
  });
  await page.click("#save");
  await dirty.waitFor({ state: "detached" });
  assert.match(await contents("copy.lucid"), /finished/);
  await page.evaluate(
    async (text) => {
      const dir = await navigator.storage.getDirectory();
      const file = await dir.getFileHandle("original.lucid");
      const stream = await file.createWritable();
      await stream.write(text);
      await stream.close();
    },
    source.replaceAll("idle", "updated"),
  );
  await page.click("#openFile");
  await page.waitForSelector('[data-key="updated"]');
  assert.match(await page.innerText(".cm-content"), /updated/);
  assert.equal(await warning(), false);
  await rename("updated", "retrySave");
  await page.evaluate(() => {
    const prototype = FileSystemFileHandle.prototype;
    const original = Object.getOwnPropertyDescriptor(
      prototype,
      "createWritable",
    );
    if (!original) throw Error("Missing createWritable");
    prototype.createWritable = () => {
      Object.defineProperty(prototype, "createWritable", original);
      return Promise.reject(new DOMException("Interrupted", "AbortError"));
    };
  });
  await page.click("#save");
  await page.getByText("Save interrupted.", { exact: false }).waitFor();
  assert.equal(await warning(), true);
  await page.click("#save");
  await dirty.waitFor({ state: "detached" });
  assert.match(await contents("original.lucid"), /retrySave/);
  await page.goto(url);
  await page.waitForSelector(".node", { state: "attached" });
}
