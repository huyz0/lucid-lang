// Rules as tests: run them, follow the run that breaks one, and see which
// steps of the model happen.
import * as vscode from "vscode";
import type { Covered, Model, QedoDocument, Result } from "@qedo/types";
import { check, saveModels } from "./command.ts";
import { rules } from "./rules.ts";

type Debug = (file: vscode.Uri, rule?: string) => Thenable<boolean>;

class Coverage extends vscode.FileCoverage {
  constructor(
    uri: vscode.Uri,
    readonly steps: Covered[],
  ) {
    const happened = steps.filter((step) => step.happened).length;
    super(uri, new vscode.TestCoverageCount(happened, steps.length));
  }

  /** The parts of each step. Steps share lines: one that happens runs them. */
  lines(): vscode.StatementCoverage[] {
    const run = new Set(
      this.steps
        .filter((step) => step.happened)
        .flatMap((step) => step.lines.flatMap(every)),
    );
    return this.steps.flatMap((step) =>
      step.lines
        .flatMap(every)
        .filter((line) => step.happened || !run.has(line))
        .map(
          (line) =>
            new vscode.StatementCoverage(
              step.happened,
              new vscode.Range(line - 1, 0, line - 1, 10_000),
            ),
        ),
    );
  }
}

/** The name of a rule. It can be empty, but an id should not be. */
const named = (rule: vscode.TestItem) => rule.id.slice(1);

const every = ([first, last]: [number, number]) =>
  Array.from({ length: last - first + 1 }, (_, i) => first + i);

/** A step happens if it does with any of the constants. */
export function covered(document: QedoDocument): Covered[] {
  const steps = new Map<string, Covered>();
  for (const { check } of document.models) {
    // Steps can share a name and a line. Each has the same place among them,
    // whatever the constants.
    const seen = new Map<string, number>();
    for (const step of check.coverage ?? []) {
      const at = `${step.line} ${step.name}`;
      const count = (seen.get(at) ?? 0) + 1;
      seen.set(at, count);
      const key = `${count} ${at}`;
      const happened = step.happened || steps.get(key)?.happened === true;
      steps.set(key, { ...step, happened });
    }
  }
  return [...steps.values()];
}

/** Whether a check stopped before it had seen every state. */
const unfinished = (model: Model) =>
  model.check.incomplete.some((why) => why === "time" || why === "max states");

const LIMITS: Record<string, string> = {
  depth: "max depth",
  constraint: "explore only",
  int: "the bounds of Int",
  simulation: "a simulation, which follows only some runs",
};

/** The limits in the model itself. A rule passes within them, as on the
 * command line, but that is no proof. */
const limits = (document: QedoDocument) => [
  ...new Set(
    document.models.flatMap((m) =>
      m.check.incomplete.flatMap((why) => LIMITS[why] ?? []),
    ),
  ),
];

/** What a rule comes to over all constants: a failure first, then doubt. */
function verdict(document: QedoDocument, name: string) {
  const all = document.models.flatMap((model) =>
    model.check.results
      .filter((result) => result.name === name)
      .map((result) => {
        // No failure so far is no proof.
        const open = result.verdict === "holds" && unfinished(model);
        return { model, result, is: open ? "unknown" : result.verdict };
      }),
  );
  // Without all values of the constants there is no proof either.
  const failed = document.models.find((m) => m.check.error);
  const with_ = (wanted: Result["verdict"]) =>
    all.find(({ is }) => is === wanted);
  const worst = with_("fails") ?? with_("unknown");
  if (worst) return worst;
  const first = all.at(0);
  return first && failed ? { ...first, model: failed, is: "unknown" } : first;
}

function title(is: string, { trace }: Result): string {
  if (is === "unknown") return "Not decided";
  // What never happens has no steps.
  if (!trace?.steps.length) return "Fails";
  const count = trace.steps.length - 1;
  return `Fails after ${count} ${count === 1 ? "step" : "steps"}`;
}

function why({ model, result, is }: NonNullable<ReturnType<typeof verdict>>) {
  const lines = [title(is, result)];
  if (result.binding) lines.push(`For ${result.binding}`);
  if (result.reason) lines.push(result.reason);
  if (result.trace) {
    const { steps, loop_start, failure, waiting = [] } = result.trace;
    lines.push(...steps.map((step, i) => `${i}. ${step.text}`));
    if (loop_start !== null) {
      lines.push(`Then back to step ${loop_start}, again and again.`);
    }
    if (failure) lines.push(failure);
    lines.push(...waiting);
  }
  if (model.check.error) lines.push(model.check.error);
  if (is === "unknown" && unfinished(model)) {
    lines.push("The check stopped before it had seen every state.");
  }
  if (model.check.incomplete.includes("time")) {
    lines.push("The time ran out. The setting qedo.timeLimit gives it more.");
  }
  return lines.join("\n");
}

export function checks(qedo: () => string, debug: Debug) {
  const controller = vscode.tests.createTestController("qedo", "Qedo models");

  const create = (name: string, uri: vscode.Uri) =>
    controller.createTestItem(`=${name}`, name || "(no name)", uri);

  const file = (uri: vscode.Uri) => {
    const id = uri.toString();
    const known = controller.items.get(id);
    if (known) return known;
    const name = vscode.workspace.asRelativePath(uri);
    const item = controller.createTestItem(id, name, uri);
    controller.items.add(item);
    return item;
  };

  // What the rules of a file were read from. Rules without a line stay until
  // it changes.
  const texts = new WeakMap<vscode.TestItem, string>();
  const show = (uri: vscode.Uri, text: string) => {
    const item = file(uri);
    if (texts.get(item) === text) return;
    texts.set(item, text);
    const names = new Map<string, vscode.TestItem>();
    for (const { name, line } of rules(text)) {
      const rule = create(name, uri);
      rule.range = new vscode.Range(line, 0, line, 0);
      names.set(name, rule);
    }
    item.children.replace([...names.values()]);
  };

  const read = async (uri: vscode.Uri) => {
    if (uri.scheme !== "file") return;
    const open = vscode.workspace.textDocuments.find(
      (document) => document.uri.toString() === uri.toString(),
    );
    try {
      const bytes = open ? undefined : await vscode.workspace.fs.readFile(uri);
      show(uri, open?.getText() ?? new TextDecoder().decode(bytes));
    } catch {
      controller.items.delete(uri.toString());
    }
  };

  const find = async () => {
    const found = await vscode.workspace.findFiles(
      "**/*.qed",
      "**/{node_modules,target,.git}/**",
    );
    // Files that are gone, or outside the folder, are read again too.
    const known = [...controller.items].flatMap(([, { uri }]) => uri ?? []);
    await Promise.all([...found, ...known].map(read));
  };
  controller.refreshHandler = find;

  // On Linux, VS Code tells of a folder that is new, or that took the place of
  // another, but often not of the files that came with it. Files added later to
  // the folders inside it can be missed too: then only a refresh finds them.
  // Folders can keep coming, so one search runs at a time, with a pause.
  let searching = false;
  let again = false;
  const arrived = async (uri: vscode.Uri) => {
    const path = vscode.workspace.asRelativePath(uri, false);
    if (/(^|\/)(node_modules|target|\.git)(\/|$)/.test(path)) return;
    try {
      const { type } = await vscode.workspace.fs.stat(uri);
      if (!(type & vscode.FileType.Directory)) return;
    } catch {
      return; // It is gone already.
    }
    again = true;
    if (searching) return;
    searching = true;
    try {
      while (again) {
        again = false;
        await find();
        await new Promise((resolve) => setTimeout(resolve, 1000));
      }
    } finally {
      searching = false;
    }
  };

  /** Checks one file and reports on the rules that were asked for. */
  const checkFile = async (
    run: vscode.TestRun,
    item: vscode.TestItem,
    wanted: Set<vscode.TestItem>,
    unwanted: readonly vscode.TestItem[],
    withCoverage: boolean,
    token: vscode.CancellationToken,
  ) => {
    const uri = item.uri;
    if (!uri) return;
    // Saving can change the text, and with it the rules.
    try {
      await saveModels();
    } catch (error) {
      run.errored(item, new vscode.TestMessage((error as Error).message));
      return;
    }
    await read(uri);
    const among = (list: Iterable<vscode.TestItem>, rule: vscode.TestItem) =>
      [...list].some(({ id }) => id === rule.id);
    const asked = (rule: vscode.TestItem) =>
      (wanted.has(item) || among(wanted, rule)) && !among(unwanted, rule);
    const chosen = [...item.children].map(([, rule]) => rule).filter(asked);
    for (const rule of chosen) run.started(rule);
    const say = (text: string) => {
      run.appendOutput(
        text.replace(/\r?\n/g, "\r\n") + "\r\n",
        undefined,
        item,
      );
    };
    const started = Date.now();
    let document: QedoDocument;
    try {
      document = await check(qedo(), uri.fsPath, token, say);
    } catch (error) {
      if (error instanceof vscode.CancellationError) {
        for (const rule of chosen) run.skipped(rule);
        return;
      }
      const text = error instanceof Error ? error.message : String(error);
      run.errored(item, new vscode.TestMessage(text));
      return;
    }
    const time = Date.now() - started;
    if (document.errors?.length) {
      const mistakes = document.errors.map(({ text, line }) => {
        const message = new vscode.TestMessage(text);
        const at = new vscode.Position(Math.max(0, line - 1), 0);
        message.location = new vscode.Location(uri, at);
        return message;
      });
      run.errored(item, mistakes);
      for (const rule of chosen) run.skipped(rule);
      return;
    }

    // Rules that every model has, such as "no deadlock", have no line. They
    // are shown when they do not hold, also if somebody asked for another rule:
    // what comes after a runtime error was not checked.
    for (const result of document.models.flatMap((m) => m.check.results)) {
      if (result.verdict === "holds") continue;
      const known = [...item.children].find(
        ([, rule]) => named(rule) === result.name,
      )?.[1];
      const rule = known ?? create(result.name, uri);
      if (!known) item.children.add(rule);
      if (!rule.range && !chosen.includes(rule) && !among(unwanted, rule)) {
        chosen.push(rule);
      }
    }
    const within = limits(document).join(" and ");
    for (const rule of chosen) {
      rule.description = "";
      const found = verdict(document, named(rule));
      // The rules of the text are those of the model, unless it just changed.
      if (!found) {
        run.skipped(rule);
        continue;
      }
      const message = new vscode.TestMessage(why(found));
      const at = rule.range?.start ?? new vscode.Position(0, 0);
      message.location = new vscode.Location(uri, at);
      message.contextValue = "qedo";
      if (found.is === "fails") run.failed(rule, message, time);
      else if (found.is === "unknown") {
        run.errored(rule, message, time);
      } else {
        if (within) rule.description = "within the limits, not a proof";
        run.passed(rule, time);
      }
    }
    const problem = document.models.find((m) => m.check.error)?.check.error;
    if (problem) run.errored(item, new vscode.TestMessage(problem));
    else if (wanted.has(item) && document.models.some(unfinished)) {
      const text = "The check stopped before it had seen every state.";
      run.errored(item, new vscode.TestMessage(text));
    }
    for (const note of document.models.flatMap((m) => m.check.notes)) say(note);
    if (within) {
      say(
        `The model limits the check: ${within}. Rules pass within the limits, which is not a proof.`,
      );
    }
    if (withCoverage && (problem || document.models.some(unfinished))) {
      // A step that has not happened yet still may.
      say("The check is not finished, so there is no coverage.");
    } else if (withCoverage) {
      run.addCoverage(new Coverage(uri, covered(document)));
    }
  };

  /** The rules to run, by file. */
  const selection = (request: vscode.TestRunRequest) => {
    const files = new Map<vscode.TestItem, Set<vscode.TestItem>>();
    const all =
      request.include ?? [...controller.items].map(([, item]) => item);
    for (const item of all) {
      if (request.exclude?.includes(item)) continue;
      const owner = item.parent ?? item;
      files.set(owner, (files.get(owner) ?? new Set()).add(item));
    }
    return files;
  };

  const run =
    (withCoverage: boolean) =>
    async (
      request: vscode.TestRunRequest,
      asked?: vscode.CancellationToken,
    ) => {
      const run = controller.createTestRun(request);
      const token = asked ?? run.token;
      // One at a time: a check uses every core.
      try {
        for (const [item, wanted] of selection(request)) {
          if (token.isCancellationRequested) break;
          const unwanted = request.exclude ?? [];
          await checkFile(run, item, wanted, unwanted, withCoverage, token);
        }
      } finally {
        run.end();
      }
    };

  const plain = controller.createRunProfile(
    "Check",
    vscode.TestRunProfileKind.Run,
    run(false),
    true,
  );
  const through = controller.createRunProfile(
    "Step through",
    vscode.TestRunProfileKind.Debug,
    async (request) => {
      const rule = [...selection(request).values()]
        .flatMap((s) => [...s])
        .at(0);
      if (rule?.uri) await debug(rule.uri, rule.parent && named(rule));
    },
    true,
  );
  const coverage = controller.createRunProfile(
    "Check with coverage",
    vscode.TestRunProfileKind.Coverage,
    run(true),
    true,
  );
  coverage.loadDetailedCoverage = (_, file) =>
    Promise.resolve(file instanceof Coverage ? file.lines() : []);

  const everything = vscode.workspace.createFileSystemWatcher("**");
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.qed");
  const changed = (document: vscode.TextDocument) => {
    if (document.languageId === "qedo" && document.uri.scheme === "file") {
      show(document.uri, document.getText());
    }
  };
  const listeners = [
    watcher,
    watcher.onDidCreate((uri) => void read(uri)),
    watcher.onDidChange((uri) => void read(uri)),
    everything,
    everything.onDidCreate((uri) => void arrived(uri)),
    everything.onDidChange((uri) => void arrived(uri)),
    everything.onDidDelete((uri) => {
      // A folder goes with all that is in it.
      for (const [id, item] of controller.items) {
        const path = item.uri?.path ?? "";
        if (path === uri.path || path.startsWith(`${uri.path}/`)) {
          controller.items.delete(id);
        }
      }
    }),
    vscode.workspace.onDidRenameFiles(find),
    vscode.workspace.onDidOpenTextDocument(changed),
    vscode.workspace.onDidChangeTextDocument(({ document }) => {
      changed(document);
    }),
  ];
  vscode.workspace.textDocuments.forEach(changed);
  return {
    controller,
    profiles: { check: plain, debug: through, coverage },
    ready: find(),
    /** Checks one file. */
    check: async (uri: vscode.Uri) => {
      await read(uri);
      await run(false)(new vscode.TestRunRequest([file(uri)]));
    },
    dispose: () => {
      vscode.Disposable.from(...listeners, controller).dispose();
    },
  };
}
