import * as v from "valibot";
import {
  hostNames,
  pageOf,
  readText,
  Unreadable,
  type Origin,
  type Repo,
} from "./github.ts";
import type * as T from "./types.ts";
import type { FinderInput, FinderOutput } from "./sources-worker.ts";

const answerSchema = v.nullable(
  v.object({
    wanted: v.exactOptional(v.array(v.string())),
    error: v.exactOptional(v.string()),
    actions: v.exactOptional(
      v.array(
        v.object({
          action: v.string(),
          line: v.number(),
          host: v.string(),
          found: v.exactOptional(
            v.object({
              method: v.string(),
              file: v.string(),
              line: v.number(),
            }),
          ),
          error: v.exactOptional(v.string()),
        }),
      ),
    ),
  }),
);
type Answer = NonNullable<v.InferOutput<typeof answerSchema>>;
type Action = NonNullable<Answer["actions"]>[number];

/** More files than this are read only if the reader agrees. */
const free = 60;
const atOnce = 8;

/** A lookup that takes longer than this is given up. */
const patience = 60_000;

/**
 * The parsers run in a worker of their own, so that many or odd files cannot
 * stop the page. It keeps the texts of one repository between edits.
 */
class Finder {
  static url: string | undefined;
  readonly repo: Repo;
  busy = false;
  private readonly worker: Worker;
  private timer: ReturnType<typeof setTimeout> | undefined;
  constructor(repo: Repo) {
    this.repo = repo;
    Finder.url ??= URL.createObjectURL(new Blob([SOURCE_FINDER]));
    this.worker = new Worker(Finder.url);
    this.send({ files: [...repo.files.keys()], links: [...repo.links] });
  }
  send(input: FinderInput) {
    this.worker.postMessage(input);
  }
  stop() {
    clearTimeout(this.timer);
    this.worker.terminate();
  }
  async find(model: string, source: string): Promise<unknown> {
    this.busy = true;
    const output = await new Promise<FinderOutput>((resolve, reject) => {
      this.timer = setTimeout(() => {
        reject(Error("It took too long. A narrower @location helps."));
      }, patience);
      this.worker.onmessage = ({ data }: MessageEvent<FinderOutput>) => {
        resolve(data);
      };
      this.worker.onerror = (event) => {
        reject(Error(event.message || "The source finder stopped."));
      };
      this.send({ model, source });
    });
    clearTimeout(this.timer);
    if ("failed" in output) throw Error(output.failed);
    this.busy = false;
    return JSON.parse(output.answer);
  }
}

/** Shows where a repository implements each action of the model. */
export function installBindings({
  $,
  icon,
  modal,
  jump,
}: Pick<T.UI, "$" | "icon" | "modal"> & { jump: (line: number) => void }) {
  const panel = $("bindings");
  const agreed = new WeakMap<Repo, Set<string>>();
  let turn = 0;
  let finder: Finder | undefined;

  function stop() {
    finder?.stop();
    finder = undefined;
  }

  function clear() {
    turn++;
    // An answer for the old text is of no use, and may take long.
    if (finder?.busy) stop();
    panel.hidden = true;
    panel.replaceChildren();
  }

  function heading(title: string, note: string, bad = false) {
    const b = document.createElement("b"),
      p = document.createElement("p");
    b.textContent = title;
    p.textContent = note;
    p.classList.toggle("bad", bad);
    panel.replaceChildren(b, p);
    panel.ariaBusy = "false";
    panel.hidden = false;
    return p;
  }

  function working(text: string) {
    const note = heading("Source bindings", text);
    // Readers of the screen hear the outcome, not each step.
    panel.ariaBusy = "true";
    return note;
  }

  async function check(origin: Origin, source: string): Promise<void> {
    // Only annotations bind a model to code, and most models have none.
    if (!/^\s*@(location|bind)\b/m.test(source)) return;
    clear();
    const mine = turn;
    const stale = () => mine !== turn;
    try {
      const { repo } = origin;
      if (finder?.repo !== repo) stop();
      const sources = (finder ??= new Finder(repo));
      const note = working("Looking for the methods…");
      const allowed = agreed.get(repo) ?? new Set();
      // A model can need its files in several rounds. The limit is for all.
      const more = new Set<string>();
      for (;;) {
        const data = await sources.find(origin.path, source);
        if (stale()) return;
        if (!v.is(answerSchema, data)) throw Error("Invalid bindings");
        if (!data) {
          clear();
          return;
        }
        const { wanted } = data;
        if (!wanted) {
          show(origin, data);
          return;
        }
        for (const path of wanted) if (!allowed.has(path)) more.add(path);
        if (more.size > free) {
          ask(repo, more.size, () => {
            agreed.set(repo, new Set([...allowed, ...more]));
            void check(origin, source);
            // The button that had the focus is gone.
            panel.focus();
          });
          return;
        }
        let left = wanted.length;
        let failed = false;
        const progress = () => {
          note.textContent = "Reading source files, " + left + " left…";
        };
        progress();
        const queue = [...wanted];
        await Promise.all(
          Array.from({ length: atOnce }, async () => {
            for (let path; !stale() && (path = queue.shift());) {
              try {
                sources.send(await read(repo, path));
              } catch (error) {
                // The rest would most likely fail in the same way.
                queue.length = 0;
                failed = true;
                throw error;
              }
              left--;
              if (!failed) progress();
            }
          }),
        );
        if (stale()) return;
        note.textContent = "Looking for the methods…";
      }
    } catch (error) {
      if (stale()) return;
      // A parser that failed cannot be trusted with the next question.
      if (finder?.busy) stop();
      heading(
        "Source bindings",
        "Not checked. " +
          (error instanceof Error ? error.message : String(error)),
        true,
      );
    }
  }

  function ask(repo: Repo, count: number, go: () => void) {
    heading(
      "Source bindings",
      "These bindings may refer to any of " +
        count +
        " files. A narrower @location needs fewer.",
    );
    const button = document.createElement("button");
    button.className = "border";
    button.textContent =
      "Read " + count + " files from " + hostNames[repo.host];
    button.onclick = go;
    panel.append(button);
  }

  function show(origin: Origin, { error, actions = [] }: Answer) {
    const partial = origin.repo.partial
      ? " " +
        hostNames[origin.repo.host] +
        " left out part of the list of files, so something may be missing here."
      : "";
    if (error !== undefined) {
      heading(
        "Source bindings",
        "Not found. " + sentence(error) + partial,
        true,
      );
      return;
    }
    const good = actions.filter((a) => a.found).length;
    heading(
      "Source bindings · " + good + " of " + actions.length + " found",
      "This compares names only. It does not show that the code does what the model says." +
        partial,
    );
    panel.append(...actions.map((action) => row(origin, action)));
  }

  function row(origin: Origin, { action, line, host, found, error }: Action) {
    const item = document.createElement("div");
    item.className = "binding" + (found ? "" : " bad");
    item.innerHTML = icon(found ? "CircleCheck" : "CircleX");
    const model = document.createElement("button");
    model.textContent = action;
    model.title = "Show line " + line + " of the model";
    model.onclick = () => {
      jump(line);
    };
    item.append(model);
    if (found) {
      const place = document.createElement("button");
      place.textContent =
        host + "." + found.method + " in " + found.file + ":" + found.line;
      place.title = "Show the source";
      place.onclick = () => {
        void view({ repo: origin.repo, path: found.file }, found.line);
      };
      item.append("→", place);
    } else {
      const why = document.createElement("span");
      why.textContent = sentence(error ?? "not found");
      item.append(why);
    }
    return item;
  }

  async function view(origin: Origin, line: number) {
    const text = await readText(origin.repo, origin.path);
    modal(
      origin.path + ":" + line,
      '<div id="sourceView"><a target="_blank" rel="noopener">View on ' +
        hostNames[origin.repo.host] +
        '</a><pre tabindex="0"></pre></div>',
    );
    const view = $("sourceView");
    view.querySelector("a")?.setAttribute("href", pageOf(origin, line));
    const lines = text.split("\n");
    const first = Math.max(1, line - 60),
      last = Math.min(lines.length, line + 60);
    for (let n = first; n <= last; n++) {
      const code = document.createElement("span"),
        number = document.createElement("i");
      number.textContent = String(n);
      code.classList.toggle("found", n === line);
      code.append(number, (lines[n - 1] ?? "") + "\n");
      view.querySelector("pre")?.append(code);
    }
    view.querySelector(".found")?.scrollIntoView({ block: "center" });
  }

  return { check, clear };
}

/**
 * Reads one file for the finder. A file that Studio can never read is told to
 * the finder, which reports it where it matters. Limits and lost connections
 * pass, so they end the check instead.
 */
async function read(repo: Repo, path: string): Promise<FinderInput> {
  try {
    return { path, text: await readText(repo, path) };
  } catch (error) {
    if (!(error instanceof Unreadable)) throw error;
    return { path, error: error.message };
  }
}

const sentence = (text: string) =>
  text.charAt(0).toUpperCase() +
  text.slice(1) +
  (text.endsWith(".") ? "" : ".");
