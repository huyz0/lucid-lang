import { atIndex, elementOf, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { EditorState } from "@codemirror/state";
export interface Draft {
  name: string;
  source: string;
  saved: string | null;
  state?: EditorState | null;
  report?: ReturnType<typeof readReplay>;
  layoutGroup?: string;
}
interface Resume {
  grouping: string;
  zoom: number | null | "fit";
  showLabels: boolean | null;
  selected: number;
  index: number;
  explorer?: import("./explorer.ts").Snapshot;
  origin?: DOMMatrix;
}
interface Controls {
  stateName: HTMLInputElement;
  variableName: HTMLInputElement;
  typeName: HTMLInputElement;
  initial: HTMLInputElement;
  actionName: HTMLInputElement;
  guard: HTMLInputElement;
  from: HTMLSelectElement;
  to: HTMLSelectElement;
  property: HTMLInputElement;
  kind: HTMLSelectElement;
  target: HTMLSelectElement;
  newRule: HTMLButtonElement;
  exprChoose: HTMLSelectElement;
  exprJump: HTMLButtonElement;
  exprText: HTMLTextAreaElement;
  keep: HTMLSelectElement;
  exprName: HTMLInputElement;
  exprKind: HTMLSelectElement;
  exprInsert: HTMLSelectElement;
  owner: HTMLSelectElement;
  blockType: HTMLSelectElement;
  expression: HTMLInputElement;
  pattern: HTMLInputElement;
  firstStatement: HTMLInputElement;
  wrapper: HTMLSelectElement;
  localFlag: HTMLInputElement;
  copies: HTMLInputElement;
  statements: HTMLTextAreaElement;
  loop: HTMLInputElement;
  template: HTMLSelectElement;
  [flag: `flag${number}`]: HTMLInputElement;
  machine: HTMLSelectElement;
  name: HTMLInputElement;
  model: HTMLSelectElement;
  replayFile: HTMLInputElement;
  play: HTMLButtonElement;
  next: HTMLButtonElement;
  prev: HTMLButtonElement;
}
import { keys, renameKeys, renameKey, mac } from "./shortcuts.ts";
import { initSync } from "./pkg/lucid_wasm_viz.js";
import bytes from "./pkg/lucid_wasm_viz_bg.wasm?binary";
const checkerModule = new WebAssembly.Module(bytes);
initSync({ module: checkerModule });
function createWorker() {
  const worker = new Worker(workerUrl);
  worker.postMessage(checkerModule);
  return worker;
}
import { editLabel } from "./inline.ts";
import { writePositions } from "./position-rules.ts";
import { groupPicker, choices } from "./grouping.ts";
let grouping = "";
import { renameInSource } from "./point-references.ts";
let snapping = true,
  editingPoints = false;
import { layoutFor, enableDragging } from "./manual-layout.ts";
import { explorer } from "./explorer.ts";
let large: ReturnType<typeof explorer> | null;
import { prepare } from "./appearance.ts";
import { readReplay, showSource, followAction, replayTrace } from "./replay.ts";
import { reviewFixes } from "./fix-all.ts";
import { installSplitters } from "./splitters.ts";
import { displayProblems, fixControl } from "./problem-ui.ts";
import { createOutline } from "./outline.ts";
import { installLibrary } from "./library.ts";
import { createBuilder } from "./builder.ts";
import { createEditor } from "./editor.ts";
import { draw, value, highlightTransitions } from "./graph.ts";
import traffic from "./traffic-light.lucid";
import bank from "../../examples/bank.lucid";
import crossing from "../../examples/crossing.lucid";
import pipeline from "./pipeline.lucid";
import garage from "./parking-garage.lucid";
import requestReply from "../../examples/request_reply.lucid";
import transfer from "../../examples/transfer.lucid";
import {
  PanelLeft,
  TriangleAlert,
  ChevronUp,
  MessageSquareText,
  WrapText,
  Keyboard,
  FolderOpen,
  Save,
  Play,
  Plus,
  MemoryStick,
  ChevronDown,
  Search,
  Copy,
  Maximize,
  Workflow,
  ListTree,
  ShieldCheck,
  CodeXml,
  X,
  Sun,
  Moon,
  FileCode2,
  Box,
  Variable,
  Zap,
  Flag,
  Shapes,
  Circle,
  ChevronRight,
  CircleCheck,
  CircleX,
  CircleAlert,
  RotateCcw,
  StepForward,
  StepBack,
  Pause,
  Minus,
  Scan,
  CornerDownRight,
  Magnet,
  CirclePlus,
  Clock,
  Layers,
  ArrowRightLeft,
  Ellipsis,
  Pencil,
  Trash2,
  Lightbulb,
  BookOpen,
} from "lucide";
const icons = {
  Lightbulb,
  TriangleAlert,
  ChevronUp,
  MessageSquareText,
  WrapText,
  PanelLeft,
  Keyboard,
  FolderOpen,
  Save,
  Play,
  Plus,
  MemoryStick,
  ChevronDown,
  Search,
  Copy,
  Maximize,
  Workflow,
  ListTree,
  ShieldCheck,
  CodeXml,
  X,
  Sun,
  Moon,
  FileCode2,
  Box,
  Variable,
  Zap,
  Flag,
  Shapes,
  Circle,
  ChevronRight,
  CircleCheck,
  CircleX,
  CircleAlert,
  RotateCcw,
  StepForward,
  StepBack,
  Pause,
  Minus,
  Scan,
  CornerDownRight,
  Magnet,
  CirclePlus,
  Clock,
  Layers,
  ArrowRightLeft,
  Ellipsis,
  Pencil,
  Trash2,
  BookOpen,
};
export function $<K extends keyof Controls>(id: K): Controls[K];
export function $(id: string): HTMLElement;
export function $(id: string) {
  return required(document.getElementById(id), `Studio control #${id}`);
}
const esc = (s: unknown) =>
  String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const icon = (name: string) =>
  '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">' +
  (hasKey(icons, name) ? icons[name] : icons.CodeXml)
    .map(
      ([tag, attrs]) =>
        "<" +
        tag +
        " " +
        Object.entries(attrs)
          .map(([k, v]) => k + '="' + String(v) + '"')
          .join(" ") +
        "/>",
    )
    .join("") +
  "</svg>";
document.querySelectorAll<HTMLElement>("[data-i]").forEach((el) => {
  el.insertAdjacentHTML(
    "afterbegin",
    icon(required(el.dataset.i, "el.dataset.i")),
  );
});
const btn = (id: string, name: string, title: string) =>
  '<button id="' + id + '" title="' + title + '">' + icon(name) + "</button>";
let toastTimer: number;
function toast(text: string) {
  clearTimeout(toastTimer);
  $("toast").textContent = text;
  $("toast").hidden = false;
  toastTimer = window.setTimeout(() => ($("toast").hidden = true), 2400);
}
const dialog = required(document.querySelector("dialog"), "dialog");
function modal(title: string, body: string, submit?: () => void) {
  $("title").textContent = title;
  $("content").innerHTML = body;
  required(dialog.querySelector("form"), "form").onsubmit = (e) => {
    e.preventDefault();
    submit?.();
  };
  dialog.showModal();
}
required($("validate").querySelector("kbd"), "kbd").textContent =
  keys("Ctrl ↵");
$("close").onclick = () => {
  dialog.close();
};
$("help").onclick = () => {
  modal(
    "Keyboard shortcuts",
    [
      ["New specification", "Alt N"],
      ["Save in memory", "Ctrl S"],
      ["Load snapshot", "Ctrl O"],
      ["Validate", "Ctrl Enter"],
      ["Find in editor", "Ctrl F"],
      ["Autocomplete", mac ? "⌃ Space or ⌥/" : "Ctrl Space or Alt+/"],
      ["Rename symbol", renameKeys],
      ["Next / previous problem", "F8 / Shift F8"],
      ["Quick fixes", "Alt Enter / Ctrl ."],
      ["Undo", "Ctrl Z"],
      ["Fold or unfold block", mac ? "⌘ ⌥ [ / ]" : "Ctrl Shift [ / ]"],
      ["Fold or unfold all", mac ? "⌃ ⌥ [ / ]" : "Ctrl Alt [ / ]"],
      ["Leave editor with Tab", "Esc then Tab"],
    ]
      .map(
        ([a, b]) => "<p>" + (a ?? "") + "<kbd>" + keys(b ?? "") + "</kbd></p>",
      )
      .join(""),
  );
};
function theme(light: boolean) {
  document.body.classList.toggle("light", light);
  $("theme").innerHTML = icon(light ? "Moon" : "Sun");
}
theme(false);
$("theme").onclick = () => {
  theme(!document.body.classList.contains("light"));
};
$("sidebar").onclick = () => document.body.classList.toggle("toggle");
$("wordWrap").onclick = () => {
  $("wordWrap").setAttribute("aria-pressed", String(editor.toggleWrap()));
};
$("inlineIssues").onclick = () => {
  $("inlineIssues").setAttribute(
    "aria-pressed",
    String(editor.toggleMessages()),
  );
};
installSplitters();
$("expand").onclick = () => document.body.classList.toggle("focus");
$("fold").onclick = () => ($("outline").hidden = !$("outline").hidden);

const examples: [string, string][] = [
  ["traffic-light", traffic],
  ["bank", bank],
  ["crossing", crossing],
  ["transfer", transfer],
  ["request-reply", requestReply],
  ["pipeline", pipeline],
  ["parking-garage", garage],
];
const spec = (name: string, source: string): Draft => ({
  name,
  source,
  saved: source,
});
const files = examples.map(([name, src]) =>
  spec(name, src.replaceAll("\r", "").trimEnd()),
);
let current = atIndex(files, 0),
  delay: ReturnType<typeof setTimeout>;
const builder = createBuilder({
  createWorker,
  $,
  esc,
  icon,
  modal,
  dialog,
  toast,
  getEditor: () => editor,
  showBuilder: () => {
    building(true);
  },
  showPositions(target: string) {
    const key = target === "graph" ? "" : target.slice(1, -1);
    current.layoutGroup = key;
    building(false);
    inspecting = false;
    if (model && groupKeys(model).includes(key)) {
      if (grouping !== key) setGrouping(key);
      render();
    }
  },
});
function building(on: boolean) {
  $("preview").classList.toggle("building", on);
  $("buildTab").classList.toggle("active", on);
  if (on) {
    stop();
    $("graph").classList.remove("active");
    $("inspect").classList.remove("active");
    builder.sync(current);
  } else document.body.classList.remove("wide");
}
$("buildTab").onclick = () => {
  building(true);
};
const editor = createEditor(
  $("editor"),
  (text) => {
    current.source = text;
    list();
    invalidate();
    delay = setTimeout(validate, 550);
  },
  $("cursor"),
  builder.follow,
  followOutline,
  icon,
  validate,
  (api, hits, scope) => {
    reviewFixes(api, hits, scope, modal, dialog);
  },
  toast,
);
$("fixAll").onclick = () => {
  editor.fixAll();
};
function open(file: Draft) {
  editingPoints = false;
  current.state = editor.state;
  activate(file);
}
function activate(file: Draft) {
  current = file;
  editor.set(file.source, file.state ?? undefined);
  list();
  validate();
  if (innerWidth <= 950) document.body.classList.remove("toggle");
}
const outline = createOutline($("outline"), icon, (n, column) => {
  editor.revealLine(n, column);
});
function followOutline(pos: number, reveal = false) {
  const line = editor.state.doc.lineAt(pos);
  outline.follow(line.number - 1, reveal, pos - line.from);
}

function list() {
  const doc = builder.sync(current);
  const container = $("files");
  while (container.children.length > files.length)
    required(container.lastElementChild, "container.lastElementChild").remove();
  files.forEach((f, i) => {
    let row = container.children[i];
    if (!row) {
      row = document.createElement("div");
      row.innerHTML =
        '<button title="Double-click to rename">' +
        icon("FileCode2") +
        '<span></span></button><button title="Specification options">' +
        icon("Ellipsis") +
        "</button>";
      container.append(row);
    }
    row.className = "file" + (f === current ? " chosen" : "");
    const button = elementOf(row.firstElementChild, HTMLButtonElement);
    required(button.querySelector("span"), "span").textContent =
      f.name + ".lucid" + (f.saved !== f.source ? " •" : "");
    button.onclick = () => {
      if (current !== f) open(f);
    };
    bindRename(button, f);
    required(row.lastElementChild, "row.lastElementChild").setAttribute(
      "aria-label",
      "Options for " + f.name + ".lucid",
    );
    elementOf(row.lastElementChild, HTMLButtonElement).onclick = () => {
      options(f);
    };
  });
  bindRename($("filename"), current);
  $("filename").innerHTML =
    icon("FileCode2") +
    "<span>" +
    esc(current.name) +
    ".lucid</span>" +
    (current.source !== current.saved ? " •" : "");
  outline.render(current, doc, editor);
  outline.problems(editor);
  followOutline(editor.state.selection.main.head);
}
function bindRename(button: HTMLElement, file: Draft) {
  button.ondblclick = () => {
    renameFile(button, file);
  };
  button.onkeydown = (e) => {
    if (renameKey(e)) {
      e.preventDefault();
      renameFile(button, file);
    }
  };
}
function specName(value: string) {
  return value
    .trim()
    .replace(/\.lucid$/i, "")
    .trim();
}
function fileError(value: string, file?: Draft) {
  const name = specName(value);
  if (!/^[\w -]{1,64}$/.test(name))
    return "Use up to 64 letters, numbers, spaces, dashes or underscores.";
  if (files.some((f) => f !== file && f.name === name))
    return "That name is already in use.";
  return "";
}
function renameFile(button: HTMLElement, file: Draft) {
  editLabel(
    required(button.querySelector("span"), "span"),
    file.name,
    "Specification name",
    (value) => fileError(value, file),
    (value) => {
      file.name = specName(value);
      list();
      button.focus();
    },
  );
}
function nameDialog() {
  modal(
    "New specification",
    '<label>Specification name<input required maxlength="64" id="name" placeholder="my-model" autocomplete="off"></label><button class="primary">Create</button>',
    () => {
      const error = fileError($("name").value);
      if (error) {
        toast(error);
        return;
      }
      const name = specName($("name").value);
      dialog.close();
      const fresh = spec(name, 'model "' + name + '"\n\n');
      fresh.saved = null;
      files.push(fresh);
      open(fresh);
      editor.jump(3);
    },
  );
  $("name").select();
}
function options(file: Draft) {
  modal(
    file.name + ".lucid",
    '<button type="button" id="rename">' +
      icon("Pencil") +
      ' Rename</button><button type="button" id="delete">' +
      icon("Trash2") +
      " Delete…</button>",
  );
  $("rename").onclick = () => {
    dialog.close();
    renameFile(
      elementOf(
        $("files").children[files.indexOf(file)]?.firstElementChild,
        HTMLElement,
      ),
      file,
    );
  };
  $("delete").onclick = () => {
    modal(
      "Delete " + file.name + ".lucid?",
      '<p>This removes the draft and saved copy from memory.</p><button class="primary">Delete</button>',
      () => {
        files.splice(files.indexOf(file), 1);
        if (!files.length) files.push(spec("untitled", ""));
        if (current === file) open(atIndex(files, 0));
        building(true);
        list();
        dialog.close();
      },
    );
  };
}
$("add").onclick = () => {
  nameDialog();
};

$("save").onclick = () => {
  current.saved = current.source;
  builder.save(current);
  list();
  toast("Saved " + current.name + ".lucid in memory");
};
$("openReplay").onclick = () => {
  $("replayFile").click();
};
$("replayFile").onchange = async () => {
  const file = $("replayFile").files?.[0];
  $("replayFile").value = "";
  if (!file) return;
  try {
    const report = readReplay(await file.text());
    const base = (report.implementation || "replay").replace(
      /[^a-zA-Z0-9_-]/g,
      "-",
    );
    let name = base;
    for (let i = 2; files.some((f) => f.name === name); i++)
      name = base + "-" + i;
    const draft = spec(name, report.model);
    draft.report = report;
    files.push(draft);
    open(draft);
  } catch (error) {
    toast(
      "Cannot open replay report: " +
        (error instanceof Error ? error.message : String(error)),
    );
  }
};
$("load").onclick = () => {
  const saved = files.filter((f) => f.saved !== null);
  modal(
    "Load specification",
    "<small>Saved copies live in this tab until you reload.</small>" +
      saved
        .map(
          (f) =>
            '<button type="button">' +
            icon("FileCode2") +
            esc(f.name) +
            ".lucid</button>",
        )
        .join("") +
      (saved.length ? "" : "<p>No saved copies yet.</p>"),
  );
  $("content")
    .querySelectorAll("button")
    .forEach(
      (button, i) =>
        (button.onclick = () => {
          const f = atIndex(saved, i);
          function restore() {
            dialog.close();
            open(f);
            if (f.saved != null && f.source !== f.saved) {
              f.source = f.saved;
              f.state = null;
              editor.set(f.source);
              list();
              validate();
            }
            builder.restore(f);
            toast("Loaded " + f.name + ".lucid");
          }
          if (f.saved != null && f.source !== f.saved)
            modal(
              "Replace unsaved changes?",
              "<p>Restore the saved copy of " +
                esc(f.name) +
                '.lucid?</p><button class="primary">Restore</button>',
              restore,
            );
          else restore();
        }),
    );
};
$("find").onclick = () => {
  editor.find();
};
$("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText(current.source);
    toast("Source copied");
  } catch {
    toast(keys("Clipboard unavailable. Select text and use Ctrl C."));
  }
};
document.addEventListener(
  "keydown",
  (e) => {
    if (dialog.open) return;
    if (e.key === "F8" && editor.issues.length) {
      e.preventDefault();
      editor.stepProblem(e.shiftKey ? -1 : 1);
      return;
    }
    const action =
      e.altKey && e.code === "KeyN"
        ? "add"
        : (e.ctrlKey || e.metaKey) &&
          { s: "save", o: "load", Enter: "validate" }[e.key];
    if (typeof action === "string") {
      e.preventDefault();
      $(action).click();
    }
  },
  true,
);

const workerUrl = URL.createObjectURL(
  new Blob([WORKER_SOURCE], { type: "text/javascript" }),
);
let worker: Worker | null,
  timeout: number,
  models: T.Model[] = [],
  model: T.Model | null,
  selected: number,
  trail: number[],
  trace: T.Trace | null,
  step: number,
  playing: number | null,
  showLabels: boolean | null,
  zoom: number | null | "fit",
  inspecting = false;
function stop() {
  if (playing != null) clearInterval(playing);
  playing = null;
}
function setIssues(items: T.Diagnostic[]) {
  editor.problems(items);
  displayProblems(editor, icon);
  outline.problems(editor);
  builder.problems();
}
function invalidate() {
  large = null;
  $("linkedSource").hidden = true;
  $("linkedSource").replaceChildren();
  document.getElementById("quickFixes")?.hidePopover();
  displayProblems(editor, icon);
  $("badge").className = $("status").className = "";
  clearTimeout(delay);
  clearTimeout(timeout);
  worker?.terminate();
  worker = null;
  stop();
  model = null;
  models = [];
  $("model").hidden = true;
  for (const id of ["canvas", "controls", "results", "duration", "badge"])
    $(id).replaceChildren();
  $("status").textContent = "Checking…";
}
function finish(label: string, kind: string) {
  clearTimeout(timeout);
  if (!models.some((m) => m.check.explorer)) worker?.terminate();
  $("duration").textContent = Math.round(performance.now() - started) + " ms";
  $("badge").className = $("status").className = kind;
  $("badge").textContent = label;
  $("status").innerHTML =
    icon(
      kind === "ok"
        ? "CircleCheck"
        : kind === "bad"
          ? "CircleX"
          : "CircleAlert",
    ) + esc(label);
}
function errors(items: T.Diagnostic[]) {
  finish("Check failed", "bad");
  $("canvas").innerHTML =
    "<small>Resolve diagnostics to view the graph.</small>";
  setIssues(items);
  addDiagnostics($("results"), items);
}
function addDiagnostics(container: HTMLElement, items: T.Diagnostic[]) {
  const issues = new Map(editor.issues.map((issue) => [issue.source, issue]));
  for (const item of items) {
    const { message, line, column, severity } = item;
    const row = document.createElement("button");
    row.className = severity === "warning" ? "warn" : "bad";
    row.textContent = (line ? "Line " + line + " · " : "") + message;
    if (line)
      row.onclick = () => {
        editor.revealLine(line, column);
      };
    else row.disabled = true;
    const issue = issues.get(item);
    if (!issue?.fixes.length) {
      container.append(row);
      continue;
    }
    const group = document.createElement("div");
    group.className = "fixableDiagnostic";
    const fix = fixControl([issue], editor, icon);
    fix.append("Fix");
    group.append(row, fix);
    container.append(group);
  }
}
let started: number;
function saveLayout(
  remove = false,
  origin?: DOMMatrix,
  rename?: { ref: string; next: string },
) {
  if (!model) return;
  const session = layoutFor(model, grouping);
  if (session.invalid && !remove) {
    toast("Check position keys and coordinates in the view block first.");
    return;
  }
  const source =
    (rename && renameInSource(current.source, grouping, rename)) ??
    writePositions(current.source, grouping, session, large, remove);
  if (source === current.source) {
    render();
    toast("Layout already saved in view");
    return;
  }
  const resume = {
    grouping,
    zoom,
    showLabels,
    selected,
    index: models.indexOf(model),
    ...(large ? { explorer: large.snapshot() } : {}),
    ...(origin ? { origin } : {}),
  };
  current.layoutGroup = grouping;
  editor.apply(source);
  validate({ layout: resume });
  if (!origin)
    toast(
      remove
        ? "Removed positions from view"
        : "Layout saved in view · Drags now update the source",
    );
}
function validate({ layout }: { layout?: Resume } = {}) {
  invalidate();
  setIssues([]);
  started = performance.now();
  if (!current.source.trim()) {
    errors([{ message: "Enter a Lucid specification." }]);
    return;
  }
  worker = createWorker();
  worker.onerror = () => {
    errors([{ message: "Checker stopped unexpectedly. Try a smaller model." }]);
  };
  timeout = window.setTimeout(() => {
    errors([
      { message: "Check exceeded 15 seconds. Reduce the model bounds." },
    ]);
  }, 15000);
  const active = worker;
  worker.onmessage = ({
    data,
  }: MessageEvent<T.CheckResult | import("./worker.ts").Projection>) => {
    if (worker !== active) return;
    if ("query" in data) return large?.receive(data);
    if (data.errors?.length) {
      errors(data.errors);
      return;
    }
    models = data.models;
    if (!models.length) {
      errors([{ message: "No models found." }]);
      return;
    }
    $("model").hidden = models.length < 2;
    $("model").replaceChildren(
      ...models.map(
        (m, i) =>
          new Option(
            m.sweep.map((x) => x.name + "=" + value(x.value)).join(", ") ||
              m.name,
            String(i),
          ),
      ),
    );
    $("model").onchange = () => {
      showModel(atIndex(models, Number($("model").value)));
    };
    const checks = models.map((m) => m.check);
    if (
      checks.some(
        (c) => c.error || c.results.some((r) => r.verdict === "fails"),
      )
    )
      finish("Failed", "bad");
    else if (
      checks.some(
        (c) =>
          !c.all_hold ||
          c.incomplete.length ||
          c.results.some((r) => r.verdict === "unknown"),
      )
    )
      finish("Incomplete", "warn");
    else if (models.some((m) => m.warnings?.length)) finish("Warnings", "warn");
    else finish("All passed", "ok");
    showModel(
      models[layout?.index ?? -1] ??
        models.find((m) => !m.check.all_hold) ??
        atIndex(models, 0),
      layout,
    );
  };
  worker.postMessage(current.source);
}
$("validate").onclick = () => {
  validate();
};
function setGrouping(key: string) {
  grouping = key;
  const m = model;
  if (!m || !worker) return;
  large =
    m.check.explorer && (!m.check.graph || key)
      ? explorer(
          m,
          worker,
          (changed: boolean) => {
            if (changed) {
              if (!layoutFor(m, key).positions.size) zoom = null;
              stop();
            }
            render();
          },
          (id: number) => {
            stop();
            trace = null;
            selected = id;
            trail = [id];
            zoom = null;
            render();
          },
          esc,
          key,
        )
      : null;
  large?.restore(layoutFor(m, key));
  showLabels =
    (!large && (m.check.graph?.edges.length ?? Infinity) <= 12) ||
    [...layoutFor(m, key).positions.keys()].some((k) => k.startsWith("label "));
}
function groupKeys(m: T.Model) {
  return [
    "",
    ...m.view
      .filter((h) => h.widget[0] === "group")
      .map((h) => "@" + atIndex(h.targets, 0)),
    ...choices(m).map(([, v]) => v),
  ];
}
function showModel(m: T.Model, resume?: Resume) {
  model = m;
  const first = m.view.find((h) => h.widget[0] === "group");
  const groups = groupKeys(m);
  const preferred = current.layoutGroup;
  const saved =
    preferred != null &&
    groups.includes(preferred) &&
    layoutFor(m, preferred).saved
      ? preferred
      : groups.find((key) => layoutFor(m, key).saved);
  setGrouping(
    resume?.grouping ?? saved ?? (first ? "@" + atIndex(first.targets, 0) : ""),
  );
  prepare(m, current.source);
  builder.checked(m);
  $("model").value = String(models.indexOf(m));
  const c = m.check;
  $("results").innerHTML =
    '<div class="metrics">' +
    icon("Layers") +
    c.states +
    " states " +
    icon("ArrowRightLeft") +
    c.steps +
    " transitions " +
    icon("Flag") +
    c.results.length +
    " checks</div>";
  const warnings = m.warnings ?? [],
    issues = [...warnings];
  const warningRows = document.createElement("div");
  if (warnings.length) $("results").append(warningRows);
  for (const note of [
    c.error,
    ...c.incomplete,
    ...c.notes.slice(warnings.length),
  ].filter(Boolean)) {
    const p = document.createElement("p");
    p.textContent = note ?? "";
    $("results").append(p);
  }
  for (const result of c.results) {
    const { name, reason, verdict } = result;
    const bad = verdict === "fails",
      unknown = verdict === "unknown";
    const row = document.createElement("button");
    row.innerHTML =
      '<span class="' +
      (bad ? "bad" : unknown ? "warn" : "ok") +
      '">' +
      icon(bad ? "CircleX" : unknown ? "CircleAlert" : "CircleCheck") +
      "</span><span>" +
      esc(name + (result.binding ? " · " + result.binding : "")) +
      "</span><small>" +
      esc(verdict) +
      "</small>" +
      icon("ChevronRight");
    row.title = reason || name;
    const prop = m.properties.find((p) => p.name === name);
    const inspectResult = () => {
      if (result.trace) {
        building(false);
        reset(result.trace);
        inspecting = true;
        render();
      } else
        modal(
          name,
          "<p>" + esc(reason || "Checker verdict — " + verdict) + "</p>",
        );
    };
    if ((bad || unknown) && prop?.line)
      issues.push({
        ...prop,
        severity: bad ? "error" : "warning",
        message: reason || name + " · " + verdict,
      });
    if (bad && prop?.line) {
      const group = document.createElement("div");
      group.className = "failedCheck";
      row.onclick = () => {
        editor.revealLine(prop.line);
      };
      row.title = "Show line " + prop.line + (reason ? " · " + reason : "");
      const details = document.createElement("button");
      details.innerHTML = result.trace ? icon("Play") + "Replay" : "Details";
      details.title =
        (result.trace ? "Replay counterexample for " : "View details for ") +
        name;
      details.onclick = inspectResult;
      group.append(row, details);
      $("results").append(group);
    } else {
      row.onclick = () => {
        if (prop) editor.jump(prop.line);
        inspectResult();
      };
      $("results").append(row);
    }
  }
  setIssues(issues);
  if (warnings.length) addDiagnostics(warningRows, warnings);
  const report = current.report;
  if (report && current.source === report.model) {
    const hasFailure = report.runs.some((r) =>
      ["COUNTEREXAMPLE", "DEVIATES", "BREAKS"].includes(r.status),
    );
    $("badge").textContent = "Model · " + $("badge").textContent;
    if (hasFailure) {
      $("status").className = "bad";
      $("status").textContent = "Implementation failed";
    }
    const buttons = report.runs.map((run, i) => {
      const row = document.createElement("button");
      row.className = "replayRun";
      row.classList.toggle(
        "bad",
        ["COUNTEREXAMPLE", "DEVIATES", "BREAKS"].includes(run.status),
      );
      row.title = run.message;
      row.textContent =
        "Replay " + (i + 1) + " · " + run.status + " · " + run.message;
      row.onclick = () => {
        building(false);
        inspecting = true;
        reset(replayTrace(run));
      };
      return row;
    });
    $("results").prepend(...buttons);
    atIndex(buttons, 0).click();
  } else reset(null, resume ?? {});
}
function reset(run: T.Trace | null = null, resume?: Partial<Resume>) {
  if (!model) return;
  stop();
  if (trace && !run) editor.highlight(null);
  trace = run;
  step = 0;
  if (!resume) large?.reset();
  if (resume?.explorer) large?.restore(resume.explorer);
  if (resume?.origin) layoutFor(model, grouping).origin = resume.origin;
  zoom = resume?.zoom ?? null;
  showLabels = resume?.showLabels ?? showLabels;
  selected =
    resume?.selected ??
    model.check.explorer?.initial ??
    model.check.graph?.init[0] ??
    0;
  trail = [selected];
  render();
}
function move(dir: number) {
  if (!model) return;
  const graph = model.check.graph;
  if (trace) step += dir;
  else if (dir < 0) {
    trail.pop();
    selected = required(trail.at(-1), "trail.at(-1)");
  } else {
    const edge = large
      ? large.detail.outgoing[0]
      : graph?.edges.find((e) => e.from === selected);
    if (!edge) {
      stop();
      return;
    }
    selected = edge.to;
    trail.push(selected);
  }
  render();
}
function render(modelSnapshot = model) {
  const visible = !$("preview").classList.contains("building");
  $("graph").classList.toggle("active", visible && !inspecting);
  $("inspect").classList.toggle("active", visible && inspecting);
  const model = modelSnapshot;
  if (!model?.styles) return;
  const styles = model.styles;
  const graph = model.check.graph,
    canvas = $("canvas");
  if (large) {
    if (!visible) return;
    if (trace && graph) {
      const stateText = JSON.stringify(atIndex(trace.steps, step).state);
      selected = graph.states.findIndex((s) => JSON.stringify(s) === stateText);
    }
    if (trace?.ids)
      selected =
        atIndex(trace.ids, step) === 0xffffffff ? -1 : atIndex(trace.ids, step);
    const needsQuery = !(trace && inspecting);
    if (needsQuery && !large.ensure(selected, inspecting)) {
      canvas.innerHTML = '<small role="status">Loading graph…</small>';
      $("controls").replaceChildren();
      return;
    }
  }
  const state = trace
    ? atIndex(trace.steps, step).state
    : large
      ? large.detail.state
      : graph?.states[selected];
  const frame = trace?.steps[step];
  const report =
    current.report?.model === current.source ? current.report : null;
  const action =
    frame?.action ??
    model.units[frame?.unit ?? -1]?.name.replace(/\[[^\]]+\]/g, "");
  showSource($("linkedSource"), report, action, frame, editor);
  if (frame && action && $("linkedSource").hidden)
    followAction(editor, action, frame.roles?.[0]);
  if (frame && !action) editor.highlight(null);
  if (trace && graph)
    selected = graph.states.findIndex(
      (s) => JSON.stringify(s) === JSON.stringify(state),
    );
  if (inspecting || (!graph && !large)) {
    const row = (a: string, b: string, key = a) =>
      "<p><span>" +
      esc(a) +
      '</span><code style="color:' +
      (styles.field(key, b) || "inherit") +
      '">' +
      esc(b) +
      "</code></p>";
    canvas.innerHTML =
      '<article><b style="color:' +
      (state ? styles.state(state) || "inherit" : "inherit") +
      '">' +
      esc(model.name || "Model") +
      "</b>" +
      (!graph && !large && !trace
        ? "<p>No reachable graph is available.</p>"
        : "") +
      (trace
        ? "<p>" +
          (frame?.failed
            ? '<strong class="bad">' + esc(frame.text) + "</strong>"
            : esc(frame?.text)) +
          "</p><small>" +
          esc(trace.failure || "Witness trace") +
          "</small>"
        : "") +
      (state
        ? Object.entries(state.globals ?? {})
            .map(([k, v]) =>
              row(
                k,
                frame?.expected && Object.hasOwn(frame.expected, k)
                  ? "Expected " +
                      String(frame.expected[k]) +
                      " · Actual " +
                      value(v)
                  : value(v),
              ),
            )
            .join("") +
          (state.actors ?? [])
            .map(
              (a) =>
                row(
                  a.copy,
                  a.crashed ? "crashed" : a.done ? "done" : (a.at ?? "active"),
                ) +
                Object.entries(a.vars)
                  .map(([k, v]) => row(k, value(v), a.copy + "." + k))
                  .join(""),
            )
            .join("") +
          (state.channels ?? [])
            .map((c) =>
              row(c.name, c.messages.map(value).join(", ") || "empty"),
            )
            .join("")
        : model.globals.map((v) => row(v.name, v.type)).join("")) +
      (!trace && (graph || large)
        ? (large
            ? large.detail.outgoing
            : (graph?.edges ?? []).filter((e) => e.from === selected)
          )
            .map(
              (e) =>
                '<button style="color:' +
                (styles.edge(model.units[e.unit]?.name ?? "") || "inherit") +
                '" data-to="' +
                e.to +
                '">' +
                esc(model.units[e.unit]?.name) +
                " → S" +
                e.to +
                "</button>",
            )
            .join("")
        : "") +
      "</article>";
    if (large && !trace)
      large.pager(
        required(canvas.querySelector("article"), "article"),
        selected,
      );
    canvas.querySelectorAll<HTMLElement>("[data-to]").forEach(
      (el) =>
        (el.onclick = () => {
          stop();
          selected = +required(el.dataset.to, "el.dataset.to");
          trail.push(selected);
          render();
        }),
    );
  } else {
    const session = layoutFor(model, grouping);
    const view = large ? large.graph : required(graph, "graph");
    const local = large
      ? view.states.findIndex((s) =>
          s.count === 1 && !s.bundle
            ? s.id === selected
            : selected >= 0 &&
              required(s.start, "s.start") <=
                required(large, "large").detail.rank &&
              required(large, "large").detail.rank < required(s.end, "s.end"),
        )
      : selected;
    const rendered = large
      ? { ...model, check: { ...model.check, graph: view } }
      : model;
    canvas.innerHTML =
      '<div class="graphScroll">' +
      (view.states.length
        ? draw(rendered, local, esc, showLabels ?? undefined, session)
        : "") +
      "</div>" +
      (styles.legend.length
        ? '<details class="graphLegend"><summary>Legend</summary>' +
          styles.legend
            .map(
              ([name, c]) =>
                '<div><i style="background:' +
                (c ?? "") +
                '"></i>' +
                esc(name) +
                "</div>",
            )
            .join("") +
          "</details>"
        : "") +
      '<div class="zoom"><button id="labels" title="Show transition names" aria-pressed="' +
      String(showLabels ?? view.edges.length <= 12) +
      '">Labels</button>' +
      btn(
        "orthogonal",
        "CornerDownRight",
        "Orthogonal routing · right-angle transitions",
      ) +
      btn(
        "snapGraph",
        "Magnet",
        keys("Snap to alignment guides · hold Alt to bypass"),
      ) +
      btn("pointMode", "CirclePlus", "Edit connection points") +
      (session.positions.size ||
      session.saved ||
      session.routing === "orthogonal"
        ? btn(
            "saveLayout",
            "Save",
            session.saved
              ? "Update saved layout and open branches in view"
              : "Save layout to view block",
          ) +
          btn(
            "autoLayout",
            "RotateCcw",
            session.saved
              ? "Remove saved positions and restore automatic layout"
              : "Restore automatic layout",
          )
        : "") +
      btn("minus", "Minus", "Zoom out") +
      btn("fit", "Scan", "Fit graph") +
      btn("plus", "Plus", "Zoom in") +
      "</div>";
    if (large) large.toolbar(canvas);
    if (model.check.explorer)
      groupPicker(
        canvas,
        model,
        grouping,
        (key: string) => {
          stop();
          zoom = null;
          setGrouping(key);
          render();
        },
        (key: string) => {
          building(true);
          $("appearanceMode").click();
          const section = $("groupRules");
          section.scrollIntoView({ block: "nearest" });
          if (key && !key.startsWith("@")) {
            const source = section.querySelector<HTMLSelectElement>(
              '[aria-label="New group source"]',
            );
            if (!source) return;
            source.value = key;
            source.dispatchEvent(new Event("change"));
          }
          const input =
            [...section.querySelectorAll("input")].find(
              (n) => "@" + n.value === key,
            ) ??
            section.querySelector<HTMLInputElement>(
              '[aria-label="New group name"]',
            );
          input?.focus();
        },
      );
    if (view.states.length) highlightTransitions(canvas);
    else
      required(canvas.querySelector<HTMLElement>(".zoom"), ".zoom").hidden =
        true;
    const scroll = required(
      canvas.querySelector<HTMLElement>(".graphScroll"),
      ".graphScroll",
    );
    if (session.invalid) {
      const warning = document.createElement("small");
      warning.className = "layoutWarning";
      warning.textContent =
        "Check routing and position entries in view. Drag syncing paused.";
      canvas.append(warning);
    }
    const pointMode = $("pointMode"),
      zoomBar = required(pointMode.parentElement, "pointMode.parentElement");
    const pointHelp = document.createElement("span");
    pointHelp.className = "pointHelp";
    pointHelp.textContent =
      "Click border to add · Double-click to rename · Drag to move · Del to remove";
    zoomBar.prepend(pointHelp);
    function editPoints(on: boolean) {
      editingPoints = on;
      scroll.classList.toggle("editingPoints", on);
      zoomBar.classList.toggle("editingPoints", on);
      pointMode.setAttribute("aria-pressed", String(on));
      pointMode.title = on
        ? "Finish editing connection points"
        : "Edit connection points";
      pointMode.innerHTML = on ? "Done" : icon("CirclePlus");
      scroll.querySelectorAll<HTMLElement>("[data-site]").forEach((el) => {
        el.setAttribute("tabindex", on ? "0" : "-1");
      });
    }
    editPoints(editingPoints);
    pointMode.onclick = () => {
      stop();
      editPoints(!editingPoints);
    };
    const escapePoints = (e: KeyboardEvent) => {
      if (e.key === "Escape" && editingPoints) editPoints(false);
    };
    scroll.addEventListener("keydown", escapePoints);
    pointMode.onkeydown = escapePoints;
    const routing = $("orthogonal"),
      snap = $("snapGraph");
    routing.setAttribute(
      "aria-pressed",
      String(session.routing === "orthogonal"),
    );
    routing.onclick = () => {
      session.routing = session.routing === "direct" ? "orthogonal" : "direct";
      if (session.saved && !session.invalid) {
        saveLayout();
        return;
      }
      render();
    };
    snap.setAttribute("aria-pressed", String(snapping));
    snap.onclick = () => {
      snapping = !snapping;
      snap.setAttribute("aria-pressed", String(snapping));
    };
    if (document.getElementById("saveLayout")) {
      $("saveLayout").setAttribute("aria-pressed", String(session.saved));
      $("saveLayout").onclick = () => {
        saveLayout();
      };
    }
    if (document.getElementById("autoLayout"))
      $("autoLayout").onclick = () => {
        if (session.saved) {
          saveLayout(true);
          return;
        }
        session.positions.clear();
        session.routing = "direct";
        zoom = null;
        render();
      };
    canvas.querySelector<HTMLElement>("[data-reset]")?.addEventListener(
      "click",
      () => {
        if (!session.saved) session.positions.clear();
      },
      true,
    );
    enableDragging(
      scroll,
      session,
      view,
      esc,
      (
        scale: number,
        before: DOMMatrix,
        committed: boolean,
        rename?: { ref: string; next: string },
      ) => {
        stop();
        zoom = scale;
        if (committed && session.saved && !session.invalid) {
          saveLayout(false, before, rename);
          return;
        }
        session.origin = before;
        render();
      },
      () => snapping,
    );
    scroll.onpointerdown = (e) => {
      if (!(e.target instanceof Element)) return;

      if (
        e.button !== 0 ||
        e.target.closest<HTMLElement>(".node, .cluster, [data-route]")
      )
        return;
      const x = e.clientX + scroll.scrollLeft,
        y = e.clientY + scroll.scrollTop;
      scroll.setPointerCapture(e.pointerId);
      scroll.onpointermove = (move) => {
        scroll.scrollTo(x - move.clientX, y - move.clientY);
      };
      scroll.onlostpointercapture = () => {
        scroll.onpointermove = null;
      };
    };
    $("labels").onclick = () => {
      showLabels = !showLabels;
      zoom = null;
      render();
    };
    $("minus").onclick = () => {
      zoom = Math.max(
        0.1,
        Number(
          required(canvas.querySelector<SVGSVGElement>(".map"), ".map").dataset
            .scale,
        ) / 1.25,
      );
      render();
    };
    $("plus").onclick = () => {
      zoom = Math.min(
        5,
        Number(
          required(canvas.querySelector<SVGSVGElement>(".map"), ".map").dataset
            .scale,
        ) * 1.25,
      );
      render();
    };
    $("fit").onclick = () => {
      zoom = "fit";
      render();
    };
    canvas.querySelectorAll<SVGElement>("[data-state]").forEach((el) => {
      const selectState = () => {
        stop();
        trace = null;
        selected = +required(el.dataset.state, "el.dataset.state");
        trail = [selected];
        inspecting = true;
        render();
      };
      el.onclick = selectState;
      el.onkeydown = (e) => {
        if (e.key === "Enter" || e.key === " ") selectState();
      };
    });
  }
  sizeGraph();
  // Leave room around the new bounds so the viewport stays still on drop.
  const layout = layoutFor(model, grouping);
  if (layout.origin) {
    const next = canvas.querySelector<HTMLElement>(".graphScroll");
    const svg = next?.querySelector<SVGSVGElement>(".map");
    if (svg && next) {
      svg.style.margin = next.clientHeight + "px " + next.clientWidth + "px";
      const origin = svg.getScreenCTM();
      if (origin)
        next.scrollBy(origin.e - layout.origin.e, origin.f - layout.origin.f);
    }
    delete layout.origin;
  }
  const canNext = trace
    ? step < trace.steps.length - 1
    : large
      ? large.detail.total > 0
      : graph?.edges.some((e) => e.from === selected);
  if (!canNext) stop();
  $("controls").innerHTML =
    btn("reset", "RotateCcw", trace ? "Exit trace" : "Reset") +
    btn("prev", "StepBack", "Previous step") +
    btn(
      "play",
      playing ? "Pause" : "Play",
      playing ? "Pause" : "Play first available transitions",
    ) +
    btn("next", "StepForward", "Next step") +
    "<small>" +
    (trace
      ? "Trace " + step + " / " + (trace.steps.length - 1)
      : large
        ? "S" +
          selected +
          " · " +
          model.check.states.toLocaleString() +
          " states"
        : graph
          ? "State " + (selected + 1) + " of " + graph.states.length
          : "No graph") +
    "</small>";
  $("play").disabled = $("next").disabled = !canNext;
  $("prev").disabled = trace ? !step : trail.length < 2;
  $("reset").onclick = () => {
    reset();
  };
  $("prev").onclick = () => {
    stop();
    move(-1);
  };
  $("next").onclick = () => {
    stop();
    move(1);
  };
  $("play").onclick = () => {
    if (playing) stop();
    else
      playing = window.setInterval(() => {
        move(1);
      }, 950);
    render();
  };
}
function sizeGraph() {
  const scroller = $("canvas").querySelector<HTMLElement>(".graphScroll");
  if (!scroller?.clientWidth) return;
  const map = scroller.querySelector<SVGSVGElement>(".map");
  if (!map) return;
  const box = map.viewBox.baseVal;
  const fit = Math.min(
    scroller.clientWidth / box.width,
    scroller.clientHeight / box.height,
  );
  const scale =
    zoom === "fit" ? fit : (zoom ?? Math.max(0.88, Math.min(1.3, fit)));
  map.dataset.scale = String(scale);
  map.style.setProperty("--point-scale", String(1 / scale));
  map.style.width = box.width * scale + "px";
  map.style.height = box.height * scale + "px";
  const target = (
    map.querySelector<HTMLElement>(".rangeFocus") ??
    map.querySelector<HTMLElement>(".selected")
  )?.getBoundingClientRect();
  if (target) {
    const bounds = scroller.getBoundingClientRect();
    scroller.scrollLeft +=
      target.left + target.width / 2 - bounds.left - bounds.width / 2;
    scroller.scrollTop +=
      target.top + target.height / 2 - bounds.top - bounds.height / 2;
  }
}
new ResizeObserver(sizeGraph).observe($("canvas"));
$("graph").onclick = () => {
  building(false);
  inspecting = false;
  render();
};
$("inspect").onclick = () => {
  building(false);
  inspecting = true;
  render();
};
activate(current);
building(true);

installLibrary({
  createWorker,
  $,
  esc,
  icon,
  modal,
  dialog,
  load(lesson: (typeof import("./lessons.ts").lessons)[number]) {
    let name = lesson.name,
      i = 2;
    while (files.some((f) => f.name === name)) name = lesson.name + "-" + i++;
    const draft = spec(name, lesson.source);
    files.push(draft);
    open(draft);
    building(true);
    if (lesson.name === "quorum")
      builder.openExpressions(
        lesson.source.split("\n").findIndex((s) => s.startsWith("def decided")),
      );
    else $("flowMode").click();
    required(
      $("files").lastElementChild,
      '$("files").lastElementChild',
    ).scrollIntoView({ block: "nearest" });
  },
});
