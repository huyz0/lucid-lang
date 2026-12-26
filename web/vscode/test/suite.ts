// What people do with the extension, in a real VS Code.
import assert from "node:assert/strict";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import Mocha from "mocha";
import * as vscode from "vscode";
import type { activate } from "../src/extension.ts";
import { rules } from "../src/rules.ts";

type Api = Awaited<ReturnType<typeof activate>>;

const mocha = new Mocha({ ui: "bdd", timeout: 60_000 });
mocha.suite.emit("pre-require", globalThis, "suite", mocha);

const folder = () => {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder);
  return folder.uri;
};
const file = (name: string) => vscode.Uri.joinPath(folder(), name);
const open = async (name: string) => {
  await vscode.window.showTextDocument(file(name));
};

/** Tries until it gets an answer. */
async function until<T>(what: string, get: () => T | Thenable<T>) {
  for (let i = 0; i < 300; i++) {
    const found = await get();
    if (found) return found;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`no ${what} in 30 seconds`);
}

const token = () => new vscode.CancellationTokenSource().token;

describe("Qedo", () => {
  let api: Api;

  before(async () => {
    const extension = vscode.extensions.getExtension<Api>("qedo.qedo");
    assert.ok(extension);
    api = await extension.activate();
  });

  /** Runs a profile and lists what it reports. */
  async function run(
    profile: vscode.TestRunProfile,
    include?: vscode.TestItem[],
    exclude?: vscode.TestItem[],
  ) {
    const said: string[] = [];
    const coverage: vscode.FileCoverage[] = [];
    const { controller } = api;
    const real = controller.createTestRun.bind(controller);
    controller.createTestRun = (...options) => {
      const run = real(...options);
      const text = (m: unknown) => {
        const list = [m].flat() as vscode.TestMessage[];
        return list.map(({ message }) => message as string).join("\n");
      };
      return Object.assign(Object.create(run) as vscode.TestRun, {
        started: run.started.bind(run),
        skipped: run.skipped.bind(run),
        appendOutput: run.appendOutput.bind(run),
        end: run.end.bind(run),
        passed: (item: vscode.TestItem) => {
          said.push(`${item.label} passed`);
          run.passed(item);
        },
        failed: (item: vscode.TestItem, message: vscode.TestMessage) => {
          said.push(`${item.label} failed: ${text(message)}`);
          run.failed(item, message);
        },
        errored: (item: vscode.TestItem, message: vscode.TestMessage) => {
          said.push(`${item.label} errored: ${text(message)}`);
          run.errored(item, message);
        },
        addCoverage: (file: vscode.FileCoverage) => {
          coverage.push(file);
          run.addCoverage(file);
        },
      });
    };
    try {
      const request = new vscode.TestRunRequest(include, exclude);
      await profile.runHandler(request, token());
    } finally {
      controller.createTestRun = real;
    }
    return { said, coverage };
  }

  const item = (name: string) => {
    const found = api.controller.items.get(file(name).toString());
    assert.ok(found, name);
    return found;
  };
  const labels = (name: string) =>
    [...item(name).children].map(([, rule]) => rule.label);

  it("finds the rules of a text", () => {
    const text =
      'expect "a \\"b\\"": always x\r\n # expect "no": x\nscenario "s" (impossible): A';
    assert.deepEqual(rules(text), [
      { name: 'a "b"', line: 0 },
      { name: "scenario: s", line: 2 },
    ]);
    const monitor = `monitor "m": # "x"
    assert (x < 3 and # (

# at the margin
        x >= 0
), "in # range"
    assert x < 9 # was 8, "eight"
    on Up:
        assert x > 0, "no rule"
expect "open": always (x
expect "": always x`;
    assert.deepEqual(rules(monitor), [
      { name: "m: in # range", line: 1 },
      { name: "m: assertion", line: 6 },
      { name: "open", line: 9 },
      { name: "", line: 10 },
    ]);
  });

  it("lists the rules of every model in the folder", async () => {
    assert.equal(api.controller.items.size, 4);
    assert.deepEqual(labels("transfer.qed"), [
      "money is conserved",
      "both transfers can finish",
    ]);
    const added = file("added.qed");
    const text = 'var x: 0..1 = 0\nexpect "new": always x == 0\n';
    await vscode.workspace.fs.writeFile(added, new TextEncoder().encode(text));
    await until("new model", () => api.controller.items.get(added.toString()));
    assert.deepEqual(labels("added.qed"), ["new"]);
    await vscode.workspace.fs.delete(added);
    await until("deletion", () => !api.controller.items.get(added.toString()));
  });

  it("checks rules, and shows the run that breaks one", async () => {
    const { said } = await run(api.profiles.check, [item("transfer.qed")]);
    assert.equal(said.length, 2);
    assert.match(
      said[0] ?? "",
      /^money is conserved failed: Fails after 6 steps\n0\. initial state\n1\. Transfer/,
    );
    assert.equal(said[1], "both transfers can finish passed");
  });

  it("says what each one waits for when a model gets stuck", async () => {
    const text = "var x: 0..1 = 0\naction Up:\n    when x > 0\n    x = 0\n";
    const model = await write("stuck.qed", text);
    const { said } = await run(api.profiles.check, [model]);
    assert.match(
      said.join("\n"),
      /no deadlock failed: Fails after 0 steps\n[^]*\nUp waits for `x > 0` \(line 3\), but x = 0 since the start$/,
    );
    await vscode.workspace.fs.delete(file("stuck.qed"));
  });

  it("checks one rule", async () => {
    const rule = item("lock.qed").children.get("=one at a time");
    assert.ok(rule);
    const { said } = await run(api.profiles.check, [rule]);
    assert.deepEqual(said, ["one at a time passed"]);
  });

  it("shows mistakes and problems that no rule names", async () => {
    const broken = file("broken.qed");
    const write = async (text: string) => {
      const bytes = new TextEncoder().encode(text);
      await vscode.workspace.fs.writeFile(broken, bytes);
      await until("model", () => api.controller.items.get(broken.toString()));
      return run(api.profiles.check, [item("broken.qed")]);
    };
    const mistake = await write("var x: 0..\n");
    assert.equal(mistake.said.length, 1);
    assert.match(mistake.said[0] ?? "", /broken\.qed errored: .*expected an/);
    const problem = await write(
      'var x: 0..1 = 0\naction Up:\n    x += 1\nexpect "p": always x < 3\n',
    );
    assert.equal(problem.said[0], "p passed");
    assert.match(
      problem.said[1] ?? "",
      /^no runtime errors failed: .*Up tried a step and hit an error/s,
    );

    // The editor shows mistakes while somebody writes, and an outline.
    await open("broken.qed");
    const editor = vscode.window.activeTextEditor;
    assert.ok(editor);
    const symbols = await until("outline", () =>
      vscode.commands.executeCommand<vscode.DocumentSymbol[] | undefined>(
        "vscode.executeDocumentSymbolProvider",
        broken,
      ),
    );
    assert.deepEqual(
      symbols.map(({ name }) => name),
      ["x", "Up", "p"],
    );
    await editor.edit((edit) => {
      edit.insert(new vscode.Position(0, 0), "nonsense\n");
    });
    await until("mistake", () => vscode.languages.getDiagnostics(broken)[0]);
    await vscode.commands.executeCommand("workbench.action.files.revert");
    await vscode.workspace.fs.delete(broken);
  });

  const write = async (name: string, text: string) => {
    const uri = file(name);
    await vscode.workspace.fs.writeFile(uri, new TextEncoder().encode(text));
    return until("model", () => api.controller.items.get(uri.toString()));
  };
  const rule = (of: vscode.TestItem, name: string) =>
    [...of.children].find(([, { label }]) => label === name)?.[1];

  it("keeps a broken rule that has no line until the text changes", async () => {
    const text =
      'var x: 0..1 = 0\naction Up:\n    x = 1\nexpect "": always x < 3\n';
    const model = await write("edited.qed", text);
    await open("edited.qed");
    const editor = vscode.window.activeTextEditor;
    assert.ok(editor);
    await editor.edit((edit) => {
      edit.replace(new vscode.Range(2, 4, 2, 9), "x += 1");
    });
    const { said } = await run(api.profiles.check, [model]);
    assert.equal(said[0], "(no name) passed");
    assert.match(said[1] ?? "", /^no runtime errors failed/);
    assert.equal(editor.document.isDirty, false);
    // The editor and the disk say that the file changed, which it did before.
    await new Promise((resolve) => setTimeout(resolve, 2000));
    const broken = rule(model, "no runtime errors");
    assert.ok(broken);
    const again = await run(api.profiles.check, [broken]);
    assert.equal(again.said.length, 1);
    assert.match(again.said[0] ?? "", /^no runtime errors failed/);
    const other = await run(api.profiles.check, [model], [broken]);
    assert.deepEqual(other.said, ["(no name) passed"]);
    const symbols = await until("outline", () =>
      vscode.commands.executeCommand<vscode.DocumentSymbol[] | undefined>(
        "vscode.executeDocumentSymbolProvider",
        editor.document.uri,
      ),
    );
    assert.equal(symbols.at(-1)?.name, "(no name)");
    await editor.edit((edit) => {
      edit.insert(new vscode.Position(0, 0), "# new\n");
    });
    assert.equal(rule(model, "no runtime errors"), undefined);
    await vscode.commands.executeCommand("workbench.action.files.revert");
    await vscode.workspace.fs.delete(editor.document.uri);
  });

  it("does not take a check that runs out of time for proof", async () => {
    const names = ["a", "b", "c", "d", "e"];
    const text = names
      .map(
        (n) =>
          `var ${n}: 0..60 = 0\naction U${n}:\n    when ${n} < 60\n    ${n} += 1\n`,
      )
      .join("");
    const rules =
      'expect "fine": always a < 70\nexpect "one": possible a == 1\n';
    const model = await write("huge.qed", text + rules);
    const settings = vscode.workspace.getConfiguration("qedo");
    const limit = (seconds?: number) =>
      settings.update("timeLimit", seconds, vscode.ConfigurationTarget.Global);
    await limit(1);
    const { said, coverage } = await run(api.profiles.coverage, [model]);
    await limit();
    assert.match(said[0] ?? "", /^fine errored: Not decided.*timeLimit/s);
    assert.equal(said[1], "one passed");
    assert.match(said[2] ?? "", /^huge.qed errored: The check stopped/);
    assert.deepEqual(coverage, []);
    await vscode.workspace.fs.delete(file("huge.qed"));
  });

  it("reports a broken model beside the rule that somebody picks", async () => {
    const text =
      'var x: 0..1 = 0\naction Up:\n    x += 1\nexpect "p": always x < 3\n';
    const model = await write("broken.qed", text);
    const picked = rule(model, "p");
    assert.ok(picked);
    for (let i = 0; i < 2; i++) {
      const { said } = await run(api.profiles.check, [picked]);
      assert.equal(said[0], "p passed");
      assert.match(said[1] ?? "", /^no runtime errors failed/);
    }
    await vscode.workspace.fs.delete(file("broken.qed"));
  });

  it("does not hide that a model limits its check", async () => {
    const text =
      'var x: 0..9 = 0\naction Up:\n    when x < 9\n    x += 1\ncheck:\n    max depth 3\nexpect "p": always x < 9\n';
    const model = await write("limits.qed", text);
    const { said } = await run(api.profiles.check, [model]);
    assert.deepEqual(said, ["p passed"]);
    const p = rule(model, "p");
    assert.equal(p?.description, "within the limits, not a proof");
    await vscode.workspace.fs.delete(file("limits.qed"));
  });

  it("does not pass a rule that one constant leaves open", async () => {
    const text =
      'const N = 1\nvar x: 0..2 = N\naction Stay:\n    x = x\nexpect "p": always x < 3\ncheck:\n    N in {1, 5}\n';
    const model = await write("constants.qed", text);
    const { said } = await run(api.profiles.check, [model]);
    assert.match(said[0] ?? "", /^p errored: Not decided\n.+/);
    await vscode.workspace.fs.delete(file("constants.qed"));
  });

  it("starts the language server again when the command changes", async () => {
    const settings = vscode.workspace.getConfiguration("qedo");
    await open("lock.qed");
    const outline = () =>
      vscode.commands.executeCommand<vscode.DocumentSymbol[] | undefined>(
        "vscode.executeDocumentSymbolProvider",
        file("lock.qed"),
      );
    const before = (await until("outline", outline)).length;
    const path = (value?: string) =>
      settings.update("path", value, vscode.ConfigurationTarget.Global);
    await path("qedo");
    await path(file("no/such/qedo").fsPath);
    await until("missing outline", async () => !(await outline())?.length);
    await path();
    const after = await until("outline", async () => {
      const symbols = await outline();
      return symbols?.length ? symbols : undefined;
    });
    assert.equal(after.length, before);
  });

  it("says so when a rule has no steps to show", async () => {
    const text = 'var x: 0..1 = 0\nexpect "r": possible x == 7\n';
    const model = await write("never.qed", text);
    const { said } = await run(api.profiles.check, [model]);
    assert.match(said[0] ?? "", /^r failed: Fails\n/);
    await vscode.workspace.fs.delete(file("never.qed"));
  });

  it("gives no coverage if one constant could not be checked", async () => {
    const text =
      "const N = 1\nvar x: 0..2 = N\naction Big:\n    when N > 1\n    x = x\ncheck:\n    N in {1, 5}\n";
    const model = await write("part.qed", text);
    const { coverage } = await run(api.profiles.coverage, [model]);
    assert.deepEqual(coverage, []);
    await vscode.workspace.fs.delete(file("part.qed"));
  });

  it("checks each rule of a monitor", async () => {
    const text =
      'var x: 0..2 = 0\naction Up:\n    when x < 2\n    x += 1\nmonitor "m":\n    var seen: 0..2 = 0\n    on Up:\n        seen = x\n        assert x > 0\n    assert x < 2, "small, always"\n    # more\n    assert seen <= x\n    pending when x == 0\n';
    const model = await write("monitor.qed", text);
    const { said } = await run(api.profiles.check, [model]);
    assert.match(
      said[0] ?? "",
      /^m: small, always failed: Fails after 2 steps/,
    );
    assert.deepEqual(said.slice(1, 3), [
      "m: assertion passed",
      "m (not pending forever) passed",
    ]);
    await vscode.workspace.fs.delete(file("monitor.qed"));
  });

  it("saves the files that a model uses", async () => {
    await write("part.qed", "var y: 0..3 = 1\n");
    const model = await write(
      "whole.qed",
      'use "part.qed" as Part\nexpect "p": always Part.y == 1\n',
    );
    await open("part.qed");
    const editor = vscode.window.activeTextEditor;
    assert.ok(editor);
    await editor.edit((edit) => {
      edit.replace(new vscode.Range(0, 14, 0, 15), "2");
    });
    const { said } = await run(api.profiles.check, [model]);
    assert.match(said[0] ?? "", /^p failed/);
    assert.equal(editor.document.isDirty, false);
    await vscode.workspace.fs.delete(file("whole.qed"));
    await vscode.workspace.fs.delete(file("part.qed"));
  });

  it("does not check a file that cannot be saved", async () => {
    // An editor that is not saved, over a file that another program locked.
    const model = await write("locked.qed", "var x: 0..1 = 0\n");
    await open("locked.qed");
    const editor = vscode.window.activeTextEditor;
    assert.ok(editor);
    await editor.edit((edit) => {
      edit.insert(new vscode.Position(1, 0), 'expect "r": always x > 0\n');
    });
    const path = file("locked.qed").fsPath;
    await rm(path);
    await mkdir(path);
    const { said } = await run(api.profiles.check, [model]);
    assert.deepEqual(said, [
      "locked.qed errored: locked.qed could not be saved.",
    ]);
    await rm(path, { recursive: true });
    await vscode.commands.executeCommand(
      "workbench.action.revertAndCloseActiveEditor",
    );
  });

  it("finds the models of a folder that is moved in or replaced", async () => {
    const outside = join(folder().fsPath, "..", "outside");
    const moved = file("moved").fsPath;
    const id = (name: string) => file(`moved/deep/${name}`).toString();
    const has = (name: string) => api.controller.items.get(id(name));
    const move = async (name: string) => {
      await mkdir(join(outside, "deep"), { recursive: true });
      await writeFile(join(outside, "deep", name), "var x: 0..1 = 0\n");
      await rm(moved, { recursive: true, force: true });
      await rename(outside, moved);
      await until("model", () => has(name));
    };
    await move("first.qed");
    // No search may be left that finds the second one by chance.
    await new Promise((resolve) => setTimeout(resolve, 3000));
    await move("second.qed");
    await until("deletion", () => !has("first.qed"));
    await rm(moved, { recursive: true });
    await until("deletion", () => !has("second.qed"));
  });

  it("forgets the models of a folder that is deleted", async () => {
    await write("sub/x.qed", "var x: 0..1 = 0\n");
    const sub = file("sub");
    await vscode.workspace.fs.delete(sub, { recursive: true });
    await until(
      "deletion",
      () => !api.controller.items.get(file("sub/x.qed").toString()),
    );
  });

  it("says which steps never happen", async () => {
    const dead = file("dead.qed");
    const text =
      'var x: 0..1 = 0\naction Up:\n    when x == 0\n    x = 1\naction Never:\n    when x > 1\n    x = 0\nexpect "p": always x < 2\n';
    await vscode.workspace.fs.writeFile(dead, new TextEncoder().encode(text));
    await until("model", () => api.controller.items.get(dead.toString()));
    const { coverage } = await run(api.profiles.coverage, [item("dead.qed")]);
    const [found] = coverage;
    assert.ok(found);
    assert.deepEqual(
      [found.statementCoverage.covered, found.statementCoverage.total],
      [1, 2],
    );
    const details = await api.profiles.coverage.loadDetailedCoverage?.(
      undefined as never,
      found,
      token(),
    );
    assert.deepEqual(
      details?.map(({ executed, location }) => [
        executed,
        location instanceof vscode.Range && location.start.line,
      ]),
      [1, 2, 3, 4, 5, 6].map((line) => [line < 4, line]),
    );
    await vscode.workspace.fs.delete(dead);
  });

  interface Frame {
    name: string;
    line: number;
  }
  const session = () => vscode.debug.activeDebugSession;
  const top = async () => {
    const stack = (await session()?.customRequest("stackTrace", {
      threadId: 1,
    })) as { stackFrames: Frame[] } | undefined;
    return stack?.stackFrames[0];
  };
  const at = (wanted: RegExp) =>
    until(`step ${wanted.source}`, async () => {
      // The run may not have started yet.
      const frame = await top().catch(() => undefined);
      return frame && wanted.test(frame.name) ? frame : undefined;
    });
  const stop = async () => {
    await vscode.debug.stopDebugging();
    await until("end", () => !session());
  };

  it("steps through a failure", async () => {
    await open("transfer.qed");
    await vscode.commands.executeCommand("qedo.debug");
    await at(/^0\. initial state/);
    await until("focus", () => vscode.debug.activeStackItem);
    await vscode.commands.executeCommand("workbench.action.debug.stepOver");
    const frame = await at(/^1\. Transfer/);
    assert.ok(frame.line > 0);
    await vscode.commands.executeCommand("workbench.action.debug.stepBack");
    await at(/^0\. /);
    // The diagrams follow the run.
    await vscode.commands.executeCommand("qedo.show");
    await until("diagram", () => api.diagrams.drawn?.step === 0);
    await vscode.commands.executeCommand("workbench.action.debug.stepOver");
    await until("next diagram", () => api.diagrams.drawn?.step === 1);
    await vscode.commands.executeCommand("workbench.action.debug.continue");
    await until("end of the run", () => (api.diagrams.drawn?.step ?? 0) > 3);
    await stop();
  });

  it("follows the rule that somebody picks", async () => {
    const rule = item("transfer.qed").children.get(
      "=both transfers can finish",
    );
    assert.ok(rule);
    await api.profiles.debug.runHandler(
      new vscode.TestRunRequest([rule]),
      token(),
    );
    await at(/^0\. /);
    assert.equal(
      session()?.configuration["property"],
      "both transfers can finish",
    );
    await stop();
  });

  it("helps from the page with the first steps", async () => {
    await open("transfer.qed");
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await open("transfer.qed");
    await vscode.commands.executeCommand(
      "workbench.action.openWalkthrough",
      "qedo.qedo#start",
    );
    await until("page", () => !vscode.window.activeTextEditor);
    await vscode.commands.executeCommand("qedo.show");
    await until("diagram", () => api.diagrams.drawn?.step === undefined);
    await vscode.commands.executeCommand("qedo.debug");
    await at(/^0\. /);
    // Open diagrams follow without being asked.
    await until("run", () => api.diagrams.drawn?.step === 0);
    await stop();
    // Also a file that was not there a moment ago.
    const uri = file("fresh.qed");
    const text = 'var x: 0..1 = 0\nexpect "r": always x == 0\n';
    await vscode.workspace.fs.writeFile(uri, new TextEncoder().encode(text));
    await open("fresh.qed");
    const { controller } = api;
    const real = controller.createTestRun.bind(controller);
    const checked: string[] = [];
    controller.createTestRun = (request, ...more) => {
      checked.push(...(request.include ?? []).map(({ label }) => label));
      return real(request, ...more);
    };
    await vscode.commands.executeCommand("qedo.check");
    controller.createTestRun = real;
    assert.deepEqual(checked, ["fresh.qed"]);
    await vscode.workspace.fs.delete(uri);
    const { activeTextEditor } = vscode.window;
    assert.equal(activeTextEditor?.document.languageId, "qedo");
  });

  it("walks by hand", async () => {
    await open("lock.qed");
    await vscode.commands.executeCommand("qedo.walk");
    await at(/^0\. /);
    const pick = vscode.commands.executeCommand("qedo.chooseStep");
    // Until the list is there, this does nothing.
    const accept = setInterval(() => {
      void vscode.commands.executeCommand(
        "workbench.action.acceptSelectedQuickOpenItem",
      );
    }, 200);
    await pick;
    clearInterval(accept);
    await at(/^1\. Worker/);
    await stop();
  });

  it("draws the diagrams of a model", async () => {
    await open("crossing.qed");
    await vscode.commands.executeCommand("qedo.show");
    const drawn = await until("diagram", () => {
      const { drawn } = api.diagrams;
      return drawn && drawn.step === undefined ? drawn : undefined;
    });
    assert.ok(drawn.pictures > 0);
  });

  it("makes a model to start from", async () => {
    const target = file("mine.qed");
    await vscode.commands.executeCommand("qedo.newModel", target);
    const { activeTextEditor } = vscode.window;
    assert.equal(activeTextEditor?.document.languageId, "qedo");
    assert.equal(activeTextEditor.document.fileName, join(target.fsPath));
  });
});

export function run(): Promise<void> {
  return new Promise((resolve, reject) => {
    mocha.run((failures) => {
      if (failures > 0) reject(new Error(`${failures} tests failed`));
      else resolve();
    });
  });
}
