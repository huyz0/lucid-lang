import {
  openLocal,
  pickFiles,
  droppedFiles,
  pickDestination,
  writeLocal,
  download,
  encodeSource,
  type LocalFile,
  type Opened,
} from "./local-files.ts";
import { atIndex, elementOf, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { EditorState } from "@codemirror/state";
export interface Draft {
  name: string;
  source: string;
  saved: string | null;
  clean: string | null;
  local?: LocalFile;
  origin?: Origin;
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
  localInput: HTMLInputElement;
  downloadName: HTMLInputElement;
  replayFile: HTMLInputElement;
  play: HTMLButtonElement;
  next: HTMLButtonElement;
  prev: HTMLButtonElement;
}
import { keys, renameKeys, renameKey, mac } from "./shortcuts.ts";
import { initSync, missing } from "./pkg/qedo_wasm_viz.js";
import {
  hostNames,
  linkTo,
  pageOf,
  readText,
  resolvePath,
  shortName,
  type Origin,
} from "./github.ts";
import { installRepos } from "./repo-dialog.ts";
import { installBindings } from "./bindings.ts";
import { createDebugger, hasRun } from "./debugger.ts";
import type { Files } from "./worker.ts";
import bytes from "./pkg/qedo_wasm_viz_bg.wasm?binary";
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
import {
  readReplay,
  showSource,
  failedRun,
  followAction,
  replayTrace,
} from "./replay.ts";
import { reviewFixes } from "./fix-all.ts";
import { installSplitters } from "./splitters.ts";
import { displayProblems, fixControl } from "./problem-ui.ts";
import { createOutline } from "./outline.ts";
import { installLibrary } from "./library.ts";
import { lessons } from "./lessons.ts";
import { createBuilder } from "./builder.ts";
import { createEditor } from "./editor.ts";
import { draw, value, highlightTransitions } from "./graph.ts";
import traffic from "./traffic-light.qed";
import bank from "../../examples/bank.qed";
import crossing from "../../examples/crossing.qed";
import pipeline from "./pipeline.qed";
import garage from "./parking-garage.qed";
import requestReply from "../../examples/request_reply.qed";
import transfer from "../../examples/transfer.qed";
import {
  PanelLeft,
  TriangleAlert,
  ChevronUp,
  MessageSquareText,
  WrapText,
  Keyboard,
  FolderOpen,
  FileDown,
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
  FolderGit2,
  ExternalLink,
  Link,
  Bug,
  SkipBack,
  SkipForward,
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
  FileDown,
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
  FolderGit2,
  ExternalLink,
  Link,
  Bug,
  SkipBack,
  SkipForward,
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
      ["Open local file", "Ctrl O"],
      ["Save to disk", "Ctrl S"],
      ["Save As", "Ctrl Shift S"],
      ["Validate", "Ctrl Enter"],
      ["Find in editor", "Ctrl F"],
      ["Autocomplete", mac ? "⌃ Space or ⌥/" : "Ctrl Space or Alt+/"],
      ["Rename symbol", renameKeys],
      ["Next / previous problem", "F8 / Shift F8"],
      ["Quick fixes", "Alt Enter / Ctrl ."],
      ["Set or remove a breakpoint", "F9"],
      ["Step / step back in the debugger", "F10 / Alt F10"],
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
  clean: source,
});
const exampleSources = examples.map(([, src]) =>
  src.replaceAll("\r", "").trimEnd(),
);
const files = examples.map(([name], i) =>
  spec(name, atIndex(exampleSources, i)),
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
  if ($("preview").classList.contains("debugging")) {
    $("preview").classList.remove("debugging");
    $("debugTab").classList.remove("active");
    debug.hidden();
  }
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
/** Shows the tab of the debugger. */
function debugging() {
  building(false);
  stop();
  $("preview").classList.add("debugging");
  for (const id of ["graph", "inspect"]) $(id).classList.remove("active");
  $("debugTab").classList.add("active");
  // The code of a step of a replay is not that of the debugger.
  $("linkedSource").hidden = true;
  editor.highlight(null);
}
$("debugTab").onclick = () => {
  debugging();
  debug.shown();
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
  (pos, clicked, fallback) => {
    // A click in the code does not leave the debugger.
    const debugging = $("preview").classList.contains("debugging");
    if (!debugging) builder.follow(pos, clicked, fallback);
  },
  followOutline,
  icon,
  validate,
  (api, hits, scope) => {
    reviewFixes(api, hits, scope, modal, dialog);
  },
  toast,
  () => {
    debug.breakpointsChanged();
  },
);
$("fixAll").onclick = () => {
  editor.fixAll();
};
function open(file: Draft) {
  editingPoints = false;
  // The mark of a step does not stay in the draft.
  debug.end();
  current.state = editor.state;
  activate(file);
}
function activate(file: Draft) {
  current = file;
  // A replay shows itself.
  if (file.report && $("preview").classList.contains("debugging"))
    building(false);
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
      f.name + ".qed";
    button.classList.toggle("dirty", dirty(f));
    button.setAttribute(
      "aria-label",
      f.name + ".qed" + (dirty(f) ? ", unsaved changes" : ""),
    );
    button.title =
      (f.local?.handle?.name ?? f.name + ".qed") +
      (dirty(f) ? " · Unsaved changes" : "") +
      " · Double-click to rename";
    button.onclick = () => {
      if (current !== f) open(f);
    };
    bindRename(button, f);
    required(row.lastElementChild, "row.lastElementChild").setAttribute(
      "aria-label",
      "Options for " + f.name + ".qed",
    );
    elementOf(row.lastElementChild, HTMLButtonElement).onclick = () => {
      options(f);
    };
  });
  bindRename($("filename"), current);
  $("filename").innerHTML =
    icon("FileCode2") + "<span>" + esc(current.name) + ".qed</span>";
  $("filename").classList.toggle("dirty", dirty(current));
  updateFileStatus();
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
    .replace(/\.qed$/i, "")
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
  if (writing === file) return;
  editLabel(
    required(button.querySelector("span"), "span"),
    file.name,
    "Specification name",
    (value) => fileError(value, file),
    (value) => {
      const name = specName(value);
      if (file.name !== name && file.local) {
        file.local = { raw: file.local.raw };
        file.clean = null;
      }
      file.name = name;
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
      fresh.clean = null;
      files.push(fresh);
      open(fresh);
      editor.jump(3);
    },
  );
  $("name").select();
}
/**
 * A link that others can open. The address of a local Studio works for nobody
 * else, and the published one does not show private repositories.
 */
const linkFor = (origin: Origin) =>
  "local" in document.documentElement.dataset
    ? pageOf(origin)
    : location.href.replace(/#.*$/s, "") + linkTo(origin);

function options(file: Draft) {
  if (writing === file) return;
  const { origin } = file;
  modal(
    file.name + ".qed",
    (origin
      ? "<small>" +
        esc(shortName(origin.repo) + ", " + origin.path) +
        '</small><button type="button" id="viewOrigin">' +
        icon("ExternalLink") +
        " View on " +
        hostNames[origin.repo.host] +
        '</button><button type="button" id="copyOrigin">' +
        icon("Link") +
        " Copy link to this model</button>"
      : "") +
      '<button type="button" id="rename">' +
      icon("Pencil") +
      ' Rename</button><button type="button" id="delete">' +
      icon("Trash2") +
      " Delete…</button>",
  );
  if (origin) {
    $("viewOrigin").onclick = () => {
      window.open(pageOf(origin), "_blank", "noopener");
    };
    $("copyOrigin").onclick = async () => {
      const link = linkFor(origin);
      try {
        await navigator.clipboard.writeText(link);
        dialog.close();
        toast(
          "Link copied. It opens the version on " +
            hostNames[origin.repo.host] +
            ", not your edits.",
        );
      } catch {
        toast("Clipboard unavailable.");
      }
    };
  }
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
      "Delete " + file.name + ".qed?",
      "<p>" +
        (dirty(file) ? "Unsaved changes will be lost. " : "") +
        'Remove this draft and snapshot from this tab? Files on disk are unaffected.</p><button class="primary">Delete</button>',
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

function dirty(file: Draft) {
  return file.source !== file.clean;
}
function uniqueName(base: string, except?: Draft) {
  let name = base;
  for (let i = 2; files.some((f) => f !== except && f.name === name); i++)
    name = base + " (" + i + ")";
  return name;
}
let writing: Draft | null = null;
function updateFileStatus() {
  const linked = current.local?.handle;
  const pending = writing === current;
  for (const id of ["save", "saveAs"])
    elementOf($(id), HTMLButtonElement).disabled = writing !== null;
  const status = pending
    ? "Saving…"
    : dirty(current)
      ? "Unsaved changes"
      : linked
        ? "Saved locally"
        : current.local
          ? "Local copy"
          : current.origin
            ? "From " + hostNames[current.origin.repo.host]
            : "In memory";
  $("fileStatus").textContent = status;
  $("fileStatus").title =
    linked?.name ??
    (current.origin
      ? shortName(current.origin.repo) + ", " + current.origin.path + ". "
      : "") + "Only files saved to disk survive a reload";
  $("save").title = keys(
    (linked ? "Save to " + linked.name : "Save to disk") + " (Ctrl S)",
  );
  $("filename").title =
    (linked?.name ?? current.name + ".qed") + " · " + status;
  document.title =
    (dirty(current) ? "• " : "") + current.name + ".qed — Qedo Studio";
  if (writing || files.some(dirty))
    window.addEventListener("beforeunload", warnOnClose);
  else window.removeEventListener("beforeunload", warnOnClose);
}
function warnOnClose(event: BeforeUnloadEvent) {
  event.preventDefault();
}
function fileErrorMessage(error: unknown) {
  if (error instanceof DOMException && error.name === "AbortError") return;
  toast(error instanceof Error ? error.message : String(error));
}
async function linkedDraft(handle: FileSystemFileHandle) {
  for (const draft of files) {
    const other = draft.local?.handle;
    if (other && (await handle.isSameEntry(other))) return draft;
  }
}
async function importFiles(pending: Promise<Opened>[]) {
  const results = await Promise.allSettled(pending);
  let first: Draft | undefined;
  let skipped = 0;
  let existing = false;
  for (const result of results) {
    if (result.status === "rejected") {
      skipped++;
      continue;
    }
    const { name, source, local } = result.value;
    const match = local.handle && (await linkedDraft(local.handle));
    if (
      match &&
      match !== writing &&
      !dirty(match) &&
      match.local?.raw !== local.raw
    ) {
      const refreshed = spec(match.name, source);
      refreshed.local = local;
      if (match.origin) refreshed.origin = match.origin;
      files[files.indexOf(match)] = refreshed;
      if (!first || first === match) first = refreshed;
      continue;
    }
    if (match) {
      first ??= match;
      existing = true;
      continue;
    }
    const draft = spec(uniqueName(name), source);
    draft.local = local;
    files.push(draft);
    first ??= draft;
  }
  if (first) {
    if (first !== current) open(first);
    else list();
    building(true);
    $("files").querySelector(".chosen")?.scrollIntoView({ block: "nearest" });
    editor.focus();
  }
  if (skipped)
    toast("Skipped " + skipped + " file(s). Choose UTF-8 .qed files.");
  else if (existing) toast("Already open. Kept your current edits.");
}
$("openFile").title = keys("Open local .qed files (Ctrl O)");
$("openFile").onclick = async () => {
  try {
    const jobs = await pickFiles();
    if (jobs) await importFiles(jobs);
    else $("localInput").click();
  } catch (error) {
    if (error instanceof DOMException && error.name === "SecurityError")
      $("localInput").click();
    else fileErrorMessage(error);
  }
};
$("localInput").onchange = () => {
  const input = $("localInput");
  const jobs = Array.from(input.files ?? [], (file) => openLocal(file));
  input.value = "";
  void importFiles(jobs).catch(fileErrorMessage);
};
const dropOverlay = $("dropFiles");
function fileDrag(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) return;
  event.preventDefault();
  event.stopPropagation();
  event.dataTransfer.dropEffect = dialog.open ? "none" : "copy";
  dropOverlay.hidden = dialog.open;
}
window.addEventListener("dragenter", fileDrag, true);
window.addEventListener("dragover", fileDrag, true);
window.addEventListener(
  "dragleave",
  (event) => {
    if (!event.relatedTarget) dropOverlay.hidden = true;
  },
  true,
);
window.addEventListener(
  "drop",
  (event) => {
    dropOverlay.hidden = true;
    const data = event.dataTransfer;
    if (!data?.types.includes("Files")) return;
    event.preventDefault();
    event.stopPropagation();
    if (!dialog.open)
      void importFiles(droppedFiles(data)).catch(fileErrorMessage);
  },
  true,
);

function snapshot(file: Draft) {
  file.saved = file.source;
  builder.save(file);
}
function finishSave(
  file: Draft,
  source: string,
  name: string,
  local: LocalFile,
) {
  file.local = local;
  file.name = uniqueName(name, file);
  file.clean = source;
  if (file.source === source) snapshot(file);
  list();
  toast((local.handle ? "Saved " : "Download started for ") + name + ".qed");
}
function saveDownload(file: Draft, source: string, raw: string, as: boolean) {
  function exportCopy(name: string) {
    download(name, raw);
    finishSave(file, source, name, { raw });
  }
  if (!as) {
    exportCopy(file.name);
    return;
  }
  modal(
    "Save As",
    '<label>File name<input id="downloadName" required></label><small>Your browser will download a local copy.</small><button class="primary">Download</button>',
    () => {
      const name = specName($("downloadName").value);
      if (!name || /[\\/:*?"<>|]/.test(name)) {
        $("downloadName").setCustomValidity("Enter a valid file name.");
        $("downloadName").reportValidity();
        return;
      }
      dialog.close();
      exportCopy(name);
    },
  );
  const input = $("downloadName");
  input.value = file.name + ".qed";
  input.oninput = () => {
    input.setCustomValidity("");
  };
  input.setSelectionRange(0, file.name.length);
}
async function saveFile(as: boolean) {
  if (writing) return;
  const file = current;
  const { source, local } = file;
  const raw = encodeSource(source, local);
  writing = file;
  updateFileStatus();
  let destinationChosen = false;
  try {
    const direct = as ? undefined : local?.handle;
    const target = direct ?? (await pickDestination(file.name));
    if (!target) {
      saveDownload(file, source, raw, as);
      return;
    }
    destinationChosen = true;
    const owner = direct ? file : await linkedDraft(target);
    if (owner && owner !== file)
      throw Error(
        "That file is open in Studio. Choose a different name with Save As.",
      );
    if (await writeLocal(target, raw, owner ? local?.raw : undefined)) {
      finishSave(file, source, target.name.replace(/\.qed$/i, ""), {
        raw,
        handle: target,
      });
    }
  } catch (error) {
    if (
      error instanceof DOMException &&
      error.name === "SecurityError" &&
      !local?.handle
    )
      saveDownload(file, source, raw, as);
    else if (error instanceof DOMException && error.name === "NotFoundError")
      toast("File moved or deleted. Use Save As to keep your edits.");
    else if (
      destinationChosen &&
      error instanceof DOMException &&
      error.name === "AbortError"
    )
      toast("Save interrupted. Your edits are still in Studio.");
    else fileErrorMessage(error);
  } finally {
    writing = null;
    updateFileStatus();
  }
}
const fileMenu = $("fileMenu");
fileMenu.addEventListener("beforetoggle", () => {
  const rect = $("saveOptions").getBoundingClientRect();
  fileMenu.style.top = rect.bottom + 6 + "px";
  fileMenu.style.right =
    Math.max(8, Math.min(innerWidth - 264, innerWidth - rect.right)) + "px";
});
fileMenu.addEventListener(
  "click",
  () => {
    fileMenu.hidePopover();
  },
  true,
);
required($("saveAs").querySelector("kbd"), "Save As shortcut").textContent =
  keys("Ctrl Shift S");
$("save").onclick = () => saveFile(false);
$("saveAs").onclick = () => saveFile(true);
$("snapshot").onclick = () => {
  snapshot(current);
  list();
  toast("Snapshot saved in this tab. Save to disk to keep changes.");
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
    "Restore snapshot",
    "<small>Saved copies live in this tab until you reload.</small>" +
      saved
        .map(
          (f) =>
            '<button type="button">' +
            icon("FileCode2") +
            esc(f.name) +
            ".qed</button>",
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
            toast("Loaded " + f.name + ".qed");
          }
          if (f.saved != null && f.source !== f.saved)
            modal(
              "Replace unsaved changes?",
              "<p>Restore the saved copy of " +
                esc(f.name) +
                '.qed?</p><button class="primary">Restore</button>',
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
          !e.altKey &&
          {
            s: e.shiftKey ? "saveAs" : "save",
            o: "openFile",
            enter: "validate",
          }[e.key.toLowerCase()];
    if (typeof action === "string") {
      e.preventDefault();
      e.stopPropagation();
      if (fileMenu.matches(":popover-open")) fileMenu.hidePopover();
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
const sourceBindings = installBindings({
  $,
  icon,
  modal,
  jump: (line) => {
    editor.revealLine(line);
  },
});
// What the last check read, for the debugger.
let checkedFiles: Files = {};
const debug = createDebugger({
  $,
  icon,
  source: () => current.source,
  files: () => checkedFiles,
  createWorker,
  show: debugging,
  breakpoints: () => editor.breakpoints,
  place: (items) => {
    editor.placeBreakpoints(items);
  },
  mark: (line) => {
    editor.markStep(line);
  },
});
function invalidate() {
  debug.sync(null);
  checkedFiles = {};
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
  sourceBindings.clear();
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
  debug.sync([]);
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
    errors([{ message: "Enter a Qedo specification." }]);
    return;
  }
  worker = createWorker();
  worker.onerror = () => {
    errors([{ message: "Checker stopped unexpectedly. Try a smaller model." }]);
  };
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
  const run = (message: string | { source: string; files: Files }) => {
    timeout = window.setTimeout(() => {
      errors([
        { message: "Check exceeded 15 seconds. Reduce the model bounds." },
      ]);
    }, 15000);
    active.postMessage(message);
  };
  const { source, origin } = current;
  if (origin) void sourceBindings.check(origin, source);
  if (!origin || !missing(source, [], []).length) {
    run(source);
    return;
  }
  void modelFiles(origin, source).then((files) => {
    if (worker !== active) return;
    checkedFiles = files;
    run({ source, files });
  });
}
/** Reads the files that `use` and `refines` name from the repository. */
async function modelFiles(origin: Origin, source: string): Promise<Files> {
  const read = async (name: string) => {
    const path = resolvePath(origin.path, name);
    if (!path) return { error: "it is outside the repository" };
    try {
      return { text: await readText(origin.repo, path) };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  };
  const files: Files = {};
  // A module can use more modules.
  for (;;) {
    const texts = Object.values(files).map((f) => ("text" in f ? f.text : ""));
    const names = missing(source, Object.keys(files), texts);
    if (!names.length) return files;
    const found = await Promise.all(names.map(read));
    names.forEach((name, i) => (files[name] = atIndex(found, i)));
  }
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
// Why the checker stopped before the end, in the words the command line uses.
const stopReasons: Record<string, string> = {
  depth: "the depth limit",
  constraint: "`explore only where`",
  int: "the `int` range",
  "max states": "the maximum number of states",
  time: "the time limit",
  simulation: "random simulation",
};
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
  const partial = c.incomplete.length > 0;
  if (partial) {
    const p = document.createElement("p");
    p.className = "warn";
    p.textContent =
      "Stopped early (" +
      c.incomplete.map((why) => stopReasons[why] ?? why).join(", ") +
      "). Results cover only the explored part; a pass is not a proof.";
    $("results").append(p);
  }
  for (const note of [c.error, ...c.notes.slice(warnings.length)].filter(
    Boolean,
  )) {
    const p = document.createElement("p");
    p.textContent = note ?? "";
    $("results").append(p);
  }
  for (const result of c.results) {
    const { name, reason, verdict } = result;
    const bad = verdict === "fails",
      unknown = verdict === "unknown",
      unproved = partial && verdict === "holds";
    const row = document.createElement("button");
    row.innerHTML =
      '<span class="' +
      (bad ? "bad" : unknown || unproved ? "warn" : "ok") +
      '">' +
      icon(
        bad ? "CircleX" : unknown || unproved ? "CircleAlert" : "CircleCheck",
      ) +
      "</span><span>" +
      esc(name + (result.binding ? " · " + result.binding : "")) +
      "</span><small>" +
      esc(unproved ? "no failure so far" : verdict) +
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
          "<p>" +
            esc(reason || "Checker verdict — " + verdict) +
            "</p>" +
            (result.relies
              ? "<p>" + esc("Relies on fairness: " + result.relies) + "</p>"
              : ""),
        );
    };
    const stepButton = () => {
      const step = document.createElement("button");
      step.innerHTML = icon("Bug") + "Debug";
      step.title =
        `Step through the run that ${bad ? "breaks" : "shows"} ` + name;
      step.onclick = () => {
        void debug.begin({
          model: models.indexOf(m),
          result: c.results.indexOf(result),
        });
      };
      return step;
    };
    if ((bad || unknown) && prop?.line)
      issues.push({
        ...prop,
        severity: bad ? "error" : "warning",
        message: reason || name + " · " + verdict,
      });
    if (bad && prop?.line) {
      const group = document.createElement("div");
      group.className = "checkRow";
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
      if (hasRun(result)) group.append(stepButton());
      $("results").append(group);
    } else {
      row.onclick = () => {
        if (prop) editor.jump(prop.line);
        inspectResult();
      };
      if (hasRun(result)) {
        const group = document.createElement("div");
        group.className = "checkRow";
        group.append(row, stepButton());
        $("results").append(group);
      } else $("results").append(row);
    }
  }
  setIssues(issues);
  if (warnings.length) addDiagnostics(warningRows, warnings);
  const report = current.report;
  if (report && current.source === report.model) {
    const hasFailure = report.runs.some(failedRun);
    $("badge").textContent = "Model · " + $("badge").textContent;
    if (hasFailure) {
      $("status").className = "bad";
      $("status").textContent = "Implementation failed";
    }
    const buttons = report.runs.map((run, i) => {
      const row = document.createElement("button");
      row.className = "replayRun";
      row.classList.toggle("bad", failedRun(run));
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
    // Another check of the same model does not leave the debugger.
    if ($("preview").classList.contains("debugging")) reset(null, resume ?? {});
    else atIndex(buttons, 0).click();
  } else reset(null, resume ?? {});
  debug.sync(models, models.indexOf(m));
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
  const visible = !$("preview").matches(".building, .debugging");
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
  if (!$("preview").classList.contains("debugging")) {
    showSource($("linkedSource"), report, action, frame, editor);
    if (frame && action && $("linkedSource").hidden)
      followAction(editor, action, frame.roles?.[0]);
    if (frame && !action) editor.highlight(null);
  }
  if (trace && graph)
    selected = graph.states.findIndex(
      (s) => JSON.stringify(s) === JSON.stringify(state),
    );
  if (inspecting || (!graph && !large)) {
    const row = (a: string, b: string, colour = styles.field(a, b)) =>
      "<p><span>" +
      esc(a) +
      '</span><code style="color:' +
      (colour || "inherit") +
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
          esc(
            trace.failure ||
              (typeof trace.loop_start === "number"
                ? "This run repeats forever"
                : "Witness trace"),
          ) +
          "</small>" +
          (trace.waiting && step === trace.steps.length - 1
            ? '<ul aria-label="' +
              (typeof trace.loop_start === "number"
                ? "What nothing forces"
                : "What each one waits for") +
              '">' +
              trace.waiting
                .map((line) => "<li>" + esc(line) + "</li>")
                .join("") +
              "</ul>"
            : "")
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
          Object.entries(state.shown ?? {})
            .map(([k, v]) => row(k, value(v), styles.shown(k, value(v))))
            .join("") +
          (state.actors ?? [])
            .map(
              (a) =>
                row(
                  a.copy,
                  a.crashed ? "crashed" : a.done ? "done" : (a.at ?? "active"),
                ) +
                Object.entries(a.vars)
                  .map(([k, v]) =>
                    row(k, value(v), styles.field(a.copy + "." + k, value(v))),
                  )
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

function loadLesson(lesson: (typeof lessons)[number]) {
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
}
installLibrary({
  createWorker,
  $,
  esc,
  icon,
  modal,
  dialog,
  load: loadLesson,
});

const openRepoLink = installRepos({
  $,
  icon,
  modal,
  dialog,
  toast,
  load(origin, text) {
    const same = files.find(
      (f) => f.origin && pageOf(f.origin) === pageOf(origin),
    );
    const base = origin.path.slice(origin.path.lastIndexOf("/") + 1);
    const draft =
      same ?? spec(uniqueName(base.replace(/\.qed$/i, "") || "untitled"), text);
    if (same) toast("Already open. Kept your current edits.");
    else {
      draft.origin = origin;
      files.push(draft);
    }
    if (draft !== current) open(draft);
    building(true);
    $("files").querySelector(".chosen")?.scrollIntoView({ block: "nearest" });
  },
});

// Opens a model unless an unedited copy of it is open already. The reader may
// have renamed, edited or deleted an earlier one.
function openLinked(name: string, source: string) {
  let draft = files.find((f) => f.source === source && f.name === name);
  if (!draft) {
    draft = spec(uniqueName(name), source);
    files.push(draft);
  }
  if (draft !== current) open(draft);
  building(true);
}
// Documentation can link to a model: index.html#example=transfer, or with the
// model itself: index.html#name=door&source=..., or to a repository on GitHub:
// index.html#repo=owner/name&model=specs/door.qed
function openLinkedModel() {
  const link = new URLSearchParams(location.hash.slice(1));
  // A newer link wins over a repository that is still loading.
  if (dialog.open && ["source", "example", "repo"].some((k) => link.has(k)))
    dialog.close();
  const source = link.get("source")?.replace(/\r\n?/g, "\n").trimEnd();
  if (source) {
    const name = (link.get("name") ?? "").replace(/[\\/:*?"<>|]/g, "").trim();
    openLinked(name.slice(0, 80) || "linked", source);
    return;
  }
  if (link.has("repo")) {
    openRepoLink(link);
    return;
  }
  const name = link.get("example");
  if (!name) return;
  const lesson = lessons.find((l) => l.name === name);
  const index = examples.findIndex(([example]) => example === name);
  if (lesson) loadLesson(lesson);
  else if (index >= 0) openLinked(name, atIndex(exampleSources, index));
  else toast("No example named " + name + ".");
}
window.addEventListener("hashchange", openLinkedModel);
openLinkedModel();
