// Stepping through runs with the debugger of the `qedo` command, which runs in
// the worker beside the checker. They talk in the Debug Adapter Protocol.
import * as v from "valibot";
import type { Breakpoint } from "./breakpoints.ts";
import { required } from "./guards.ts";
import { keys } from "./shortcuts.ts";
import type * as T from "./types.ts";

/** A request to the debugger in the worker. */
export interface DebugRequest {
  debug: number;
  command: string;
  arguments: Record<string, unknown>;
  /** The model to debug, for the request that begins. */
  source?: string;
}
/** Its messages, or why it broke down. */
export type DebugAnswer =
  { debug: number; messages: unknown } | { debug: number; crash: string };

/** What to begin with: the run of a result, or a walk by hand. */
export type Begin =
  | { model: number; result: number }
  | { model: number; walk: true; start: number };

const text = v.string(),
  number = v.number();
const message = v.variant("type", [
  v.object({
    type: v.literal("response"),
    success: v.boolean(),
    message: v.exactOptional(text),
    body: v.unknown(),
  }),
  v.object({
    type: v.literal("event"),
    event: text,
    body: v.object({
      output: v.exactOptional(text),
      reason: v.exactOptional(text),
      text: v.exactOptional(text),
    }),
  }),
]);
const answers = {
  breakpoints: v.object({
    breakpoints: v.array(
      v.object({ verified: v.boolean(), line: v.exactOptional(number) }),
    ),
  }),
  frames: v.object({
    totalFrames: number,
    stackFrames: v.array(v.object({ id: number, name: text, line: number })),
  }),
  steps: v.object({
    steps: v.array(
      v.object({
        id: number,
        text,
        changes: v.array(text),
        error: v.nullable(text),
      }),
    ),
  }),
  scopes: v.object({
    scopes: v.array(v.object({ name: text, variablesReference: number })),
  }),
  variables: v.object({
    variables: v.array(
      v.object({ name: text, value: text, variablesReference: number }),
    ),
  }),
  value: v.object({ result: text, variablesReference: number }),
  starts: v.object({
    models: v.array(v.object({ constants: text, starts: number })),
  }),
};
type Frame = v.InferOutput<typeof answers.frames>["stackFrames"][number];

/** How long the debugger may think, as long as a check. */
const LIMIT = 15000;
/** How long something new waits for it. */
const PATIENCE = 1000;
/** How many steps of a run and possible next steps are listed. */
const MOST = 200;

interface Question {
  session: number;
  /** The watched expression that it is about. */
  watch: string | undefined;
  resolve: (body: unknown) => void;
  reject: (why: Error) => void;
}

interface Options {
  $: (id: string) => HTMLElement;
  icon: T.Icon;
  source: () => string;
  /** Sends to the worker of the last check, or to a new one. */
  send: (request: DebugRequest) => void;
  /** Gives up what the worker still does. The results stay or come back. */
  interrupt: () => void;
  /** The debugger cannot go on, and its worker is of no more use. */
  broken: (why: string) => void;
  /** Shows the tab of the debugger. */
  show: () => void;
  breakpoints: () => Breakpoint[];
  place: (items: Breakpoint[]) => void;
  /** Marks the line of a step in the editor. */
  mark: (line: number | null) => void;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text = "",
  className = "",
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  // Names and values come from the model, so they are only ever text.
  node.textContent = text;
  if (className) node.className = className;
  return node;
}

export function createDebugger(options: Options) {
  const { $, icon } = options;
  const panel = $("debugger");
  // What the worker has not answered, oldest first. It does one after the
  // other, also for a session that is over.
  const waiting = new Map<number, Question>();
  let last = 0,
    timer = 0,
    // When the worker began with the oldest question.
    since = 0,
    // Grows with each session and each picture, so that late answers are dropped.
    turn = 0,
    session = 0,
    queue = Promise.resolve(),
    // Between the two, a session begins and nothing else may be asked.
    starting = false,
    running = false,
    // The breakpoints are not those that the debugger knows.
    changed = false,
    said: string[] = [],
    stopped: { reason?: string; text?: string } | null = null;
  // A check is running, or it is over, or the debugger broke down after it.
  let state: "checking" | "ready" | "broken" = "checking";
  let choice: { models: T.Model[]; index: number } | null = null;
  // What to begin with after the check that runs, and what to say then.
  let next: Begin | null = null,
    lasting = "";
  // What the last session began with.
  let begun: Begin | null = null;
  let about = "",
    notice = "",
    trouble = false,
    frames: Frame[] = [],
    total = 0,
    frame = 0;
  const watched: string[] = [];
  let typed = "";
  // What the person opened, by its path, so that it stays open at each step.
  const opened = new Map<string, boolean>();

  function ask(
    command: string,
    args: Record<string, unknown> = {},
    { source, watch }: { source?: string; watch?: string | undefined } = {},
  ): Promise<unknown> {
    const debug = ++last;
    return new Promise((resolve, reject) => {
      waiting.set(debug, { session, watch, resolve, reject });
      if (waiting.size === 1) limit();
      options.send({
        debug,
        command,
        arguments: args,
        ...(source == null ? {} : { source }),
      });
    });
  }

  /** Limits the time of the oldest question. The others only wait. */
  function limit() {
    clearTimeout(timer);
    if (!waiting.size) return;
    since = performance.now();
    timer = window.setTimeout(() => {
      fail(
        "took longer than 15 seconds",
        "Reduce the model bounds, then validate again.",
      );
    }, LIMIT);
  }

  /** Takes what the worker says. */
  function receive(data: DebugAnswer) {
    const asked = waiting.get(data.debug);
    // Asked before the worker was replaced.
    if (!asked) return;
    if ("crash" in data) {
      fail("stopped unexpectedly");
      return;
    }
    waiting.delete(data.debug);
    limit();
    if (asked.session !== session) return;
    let answer = () => {
      asked.reject(Error("The debugger gave no answer."));
    };
    for (const m of v.parse(v.array(message), data.messages)) {
      if (m.type === "response")
        answer = () => {
          if (m.success) asked.resolve(m.body);
          else asked.reject(Error(m.message ?? "The debugger refused this."));
        };
      else if (m.event === "output") said.push(m.body.output ?? "");
      else if (m.event === "stopped") stopped = m.body;
    }
    answer();
  }

  function fail(what: string, advice = "Validate again.") {
    const watch = giveUp();
    if (watch != null) {
      // The model is not to blame, so its results come back.
      options.interrupt();
      lasting = `The watched expression "${watch}" ${what}, so it is no longer watched.`;
      end(lasting, true);
      return;
    }
    const reason = `The debugger ${what}. ${advice}`;
    state = "broken";
    options.broken(reason);
    end(reason, true);
  }

  function unwatch(expression: string) {
    const at = watched.indexOf(expression);
    if (at >= 0) watched.splice(at, 1);
  }

  /** The worker is gone, and so are its answers. */
  function abandon() {
    clearTimeout(timer);
    waiting.clear();
  }

  /**
   * Leaves the question that the worker does not get over, the oldest one. If
   * it is about a watched expression, returns that and leaves it to be
   * corrected. Otherwise each later session would hang in the same way.
   */
  function giveUp() {
    const [stuck] = waiting.values();
    abandon();
    const watch = stuck?.watch;
    if (watch != null) {
      unwatch(watch);
      typed ||= watch;
    }
    return watch;
  }

  /**
   * Whether the worker is stuck with an old question. Something new then
   * begins with another worker.
   */
  function busy() {
    return waiting.size > 0 && performance.now() - since > PATIENCE;
  }

  /** Ends the session. A question that stays open is given up. */
  function leave() {
    const [open] = waiting.keys();
    end();
    if (open == null) return;
    const rest = Math.max(0, since + PATIENCE - performance.now());
    window.setTimeout(() => {
      if (!waiting.has(open)) return;
      const how = starting ? begun : null;
      giveUp();
      options.interrupt();
      if (state === "checking") next = how;
      else if (how) void begin(how);
      else end();
    }, rest);
  }

  /** Does one thing after the other. */
  function then(job: () => Promise<void>) {
    const mine = session;
    queue = queue.then(async () => {
      if (!running || mine !== session) return;
      try {
        await job();
      } catch (error) {
        if (mine === session) end(why(error), true);
      }
    });
  }

  const why = (error: unknown) =>
    error instanceof Error ? error.message : String(error);

  /** Forgets the session and everything that it was asked. */
  function forget() {
    turn++;
    session++;
    queue = Promise.resolve();
    said = [];
    stopped = null;
    if (running) options.mark(null);
    starting = running = false;
    frames = [];
    total = frame = 0;
  }

  /** Ends the session. The text says why, if the person should know. */
  function end(reason = "", bad = false) {
    forget();
    notice = reason;
    trouble = bad;
    render();
  }

  /** Takes the results of a check, or null while it runs. */
  function sync(models: T.Model[] | null, index = 0) {
    // Its worker has been replaced, or it ended without results.
    if (!models?.length) abandon();
    else if (busy()) {
      options.interrupt();
      return;
    }
    choice = models?.length ? { models, index } : null;
    // A debugger that broke down is not tried again on the same model.
    if (state === "broken" && models) return;
    state = models ? "ready" : "checking";
    const how = next;
    const last = lasting;
    next = null;
    lasting = "";
    if (models?.length && how) void begin(how);
    else end(models ? last : "", !!models && !!last);
  }

  async function open(args: Record<string, unknown>) {
    await ask("initialize", {}, { source: options.source() });
    return ask("launch", { program: "model.qed", ...args });
  }

  const outdated = () => changed;

  async function sendBreakpoints(): Promise<void> {
    changed = false;
    const asked = options.breakpoints();
    if (!asked.length) {
      await ask("setBreakpoints", {
        source: { path: "model.qed" },
        breakpoints: [],
      });
      return;
    }
    const mine = turn;
    const body = await ask("setBreakpoints", {
      source: { path: "model.qed" },
      breakpoints: asked.map(({ line }) => ({ line })),
    });
    if (mine !== turn) return;
    // Another click came first, and these places would undo it.
    if (outdated()) return sendBreakpoints();
    const found = v.parse(answers.breakpoints, body).breakpoints;
    options.place(
      asked.map(({ line }, i) => ({
        line: found[i]?.line ?? line,
        refused: !found[i]?.verified,
      })),
    );
  }

  async function begin(how: Begin) {
    forget();
    notice = "";
    trouble = false;
    starting = true;
    begun = how;
    const mine = turn;
    options.show();
    panel.replaceChildren(el("small", "Starting…", "debugNote"), stopButton());
    if (busy()) {
      abandon();
      options.interrupt();
      // The results are on their way again.
      if (state === "checking") {
        next = how;
        return;
      }
    }
    try {
      await open({ ...how });
      await sendBreakpoints();
      await ask("configurationDone");
      while (outdated()) await sendBreakpoints();
      if (mine !== turn) return;
      if (!stopped) {
        end(said.join("").trim() || "There is nothing to step through.", true);
        return;
      }
      starting = false;
      running = true;
      about = said.join("").trim();
      const problem = stopped.text;
      if (problem) {
        about = about.replace(problem, "").trim();
        notice = problem;
        trouble = true;
      }
      said = [];
      stopped = null;
      then(refresh);
      await queue;
      panel.querySelector<HTMLElement>("[data-command=next]")?.focus();
    } catch (error) {
      if (mine === turn) end(why(error), true);
    }
  }

  /** Moves the run, one request after the other. */
  function move(command: string, args: Record<string, unknown> = {}) {
    then(async () => {
      turn++;
      const mine = turn;
      try {
        await ask(command, args);
      } catch (error) {
        said.push(why(error));
      }
      if (mine !== turn) return;
      notice = stopped?.text ?? said.join("").trim();
      trouble = stopped?.reason === "exception";
      said = [];
      stopped = null;
      await refresh();
    });
  }

  /** Asks where the run is, and shows it. */
  async function refresh() {
    const mine = turn;
    const trace = v.parse(
      answers.frames,
      await ask("stackTrace", { levels: MOST }),
    );
    if (mine !== turn) return;
    frames = trace.stackFrames;
    total = trace.totalFrames;
    frame = 0;
    await draw();
  }

  async function draw() {
    const mine = ++turn;
    const shown = frames[frame];
    if (!shown) return;
    const page = document.createDocumentFragment();
    page.append(toolbar());
    const heading = el("div", "", "debugHead");
    heading.append(el("small", about));
    heading.append(el("b", shown.name));
    if (notice) {
      heading.append(el("p", notice, trouble ? "bad" : "debugNote"));
    }
    page.append(heading);
    if (frame) page.append(goBack(shown));
    else page.append(await possible());
    page.append(await values(shown));
    if (mine !== turn) return;
    const watch = watches(shown);
    page.append(watch.node, history());
    // Most values are there at once. The page does not wait for the others.
    await Promise.race([
      watch.done,
      new Promise((resolve) => setTimeout(resolve, 300)),
    ]);
    if (mine !== turn) return;
    const top = panel.scrollTop;
    const active = document.activeElement;
    const inside = panel.contains(active);
    const kept = active?.closest<HTMLElement>("[data-focus]")?.dataset.focus;
    // The person may have typed since the new page was made.
    const input = page.querySelector<HTMLInputElement>("[data-focus=watch]");
    if (input) input.value = typed;
    const { selectionStart, selectionEnd } =
      active instanceof HTMLInputElement ? active : (input ?? {});
    panel.replaceChildren(page);
    panel.scrollTop = top;
    if (inside) {
      const nodes = [...panel.querySelectorAll<HTMLElement>("[data-focus]")];
      const same = nodes.find((node) => node.dataset.focus === kept);
      const next = panel.querySelector<HTMLElement>("[data-command=next]");
      (same ?? next)?.focus({ preventScroll: true });
      if (same && same === input)
        input.setSelectionRange(selectionStart ?? null, selectionEnd ?? null);
    }
    options.mark(shown.line || null);
    $("debugStatus").textContent = [shown.name, notice].join(". ");
  }

  function button(
    name: string,
    title: string,
    run: () => void,
    label = "",
  ): HTMLButtonElement {
    const node = el("button");
    node.type = "button";
    node.innerHTML = icon(name);
    if (label) node.append(label);
    node.title = title;
    node.setAttribute("aria-label", title);
    node.onclick = run;
    return node;
  }

  function toolbar() {
    const bar = el("div", "", "debugTools");
    bar.setAttribute("role", "toolbar");
    bar.setAttribute("aria-label", "Debugger");
    const tools: [string, string, string, Record<string, unknown>?][] = [
      ["SkipBack", "Back to the breakpoint before", "reverseContinue"],
      ["StepBack", keys("Step back (Alt F10)"), "stepBack"],
      ["StepForward", "Step (F10)", "next"],
      ["SkipForward", "Continue to the next breakpoint", "continue"],
      ["RotateCcw", "Back to the start", "restartFrame", { frameId: 1 }],
    ];
    for (const [name, title, command, args] of tools) {
      const node = button(name, title, () => {
        move(command, args);
      });
      node.dataset.command = node.dataset.focus = command;
      bar.append(node);
    }
    bar.append(stopButton());
    return bar;
  }

  function stopButton() {
    const stop = button("X", "Stop debugging", () => {
      leave();
      (panel.querySelector("button") ?? $("debugTab")).focus();
    });
    stop.dataset.command = "stop";
    return stop;
  }

  const section = (title: string, ...parts: (Node | string)[]) => {
    const node = el("section");
    node.append(el("h3", title), ...parts);
    return node;
  };

  /** The run is ahead of the step that is shown. */
  function goBack(shown: Frame) {
    const back = button(
      "RotateCcw",
      "Go back to this step",
      () => {
        move("restartFrame", { frameId: shown.id });
      },
      "Go back to here",
    );
    return section("An earlier step", back);
  }

  async function possible() {
    const { steps } = v.parse(answers.steps, await ask("qedo/steps"));
    const list = el("div", "", "debugList");
    for (const step of steps.slice(0, MOST)) {
      const node = el("button");
      node.type = "button";
      node.dataset.focus = "step " + step.id;
      node.append(
        el("span", step.text),
        el(
          "small",
          step.error ?? step.changes.join(", "),
          step.error == null ? "" : "bad",
        ),
      );
      node.onclick = () => {
        move("qedo/take", { step: step.id });
      };
      list.append(node);
    }
    if (steps.length > MOST)
      list.append(el("small", `and ${steps.length - MOST} more`));
    if (!steps.length) list.append(el("small", "No step is possible here."));
    return section("What can happen next", list);
  }

  /** A value, and its parts once it is opened. */
  async function branch(
    path: string,
    name: string,
    value: string,
    reference: number,
    open: boolean,
  ): Promise<HTMLElement> {
    const label = (node: HTMLElement) => {
      node.append(el("span", name));
      if (value) node.append(el("code", value));
      return node;
    };
    if (!reference) return label(el("p"));
    const node = el("details");
    const summary = label(el("summary"));
    summary.dataset.focus = "value " + path;
    node.append(summary);
    const fill = async () => {
      const [root, watch] = path.split("\n");
      const body = await ask(
        "variables",
        { variablesReference: reference },
        { watch: root === "Watch" ? watch : undefined },
      );
      const { variables } = v.parse(answers.variables, body);
      const parts = await Promise.all(
        variables.map((part) => {
          const key = path + "\n" + part.name;
          return branch(
            key,
            part.name,
            part.value,
            part.variablesReference,
            opened.get(key) ?? false,
          );
        }),
      );
      if (!parts.length) parts.push(el("small", "Empty"));
      node.append(...parts);
    };
    let filled = opened.get(path) ?? open;
    node.open = filled;
    if (filled) await fill();
    node.ontoggle = () => {
      opened.set(path, node.open);
      if (!node.open || filled) return;
      filled = true;
      fill().catch((error: unknown) => {
        node.append(el("small", why(error), "bad"));
      });
    };
    return node;
  }

  async function values(shown: Frame) {
    const body = await ask("scopes", { frameId: shown.id });
    const { scopes } = v.parse(answers.scopes, body);
    const all = scopes.map(({ name, variablesReference }) =>
      branch(name, name, "", variablesReference, true),
    );
    const node = section("Values", ...(await Promise.all(all)));
    node.classList.add("debugValues");
    return node;
  }

  function watches(shown: Frame) {
    const mine = turn;
    const node = section("Watch");
    node.classList.add("debugValues", "debugWatch");
    const rows = watched.map((expression) => {
      const row = el("div");
      const waits = el("p");
      waits.append(el("span", expression), el("small", " …"));
      row.append(
        waits,
        button("X", "Stop watching " + expression, () => {
          unwatch(expression);
          redraw();
        }),
      );
      node.append(row);
      return { expression, waits };
    });
    const fill = async (expression: string) => {
      try {
        const body = await ask(
          "evaluate",
          { expression, frameId: shown.id },
          { watch: expression },
        );
        const { result, variablesReference } = v.parse(answers.value, body);
        const path = "Watch\n" + expression;
        return await branch(
          path,
          expression,
          result,
          variablesReference,
          false,
        );
      } catch (error) {
        const wrong = el("p");
        wrong.append(el("span", expression), el("code", why(error), "bad"));
        return wrong;
      }
    };
    // One at a time, so that the next step waits for one at most.
    const all = async () => {
      for (const { expression, waits } of rows) {
        const value = await fill(expression);
        if (mine !== turn) return;
        waits.replaceWith(value);
      }
    };
    const form = el("form");
    const input = el("input");
    input.placeholder = "An expression, such as x + 1";
    input.setAttribute("aria-label", "Expression to watch");
    input.dataset.focus = "watch";
    input.autocomplete = "off";
    input.spellcheck = false;
    input.value = typed;
    input.oninput = () => {
      typed = input.value;
    };
    form.append(input);
    form.onsubmit = (event) => {
      event.preventDefault();
      const expression = input.value.trim();
      if (!expression) return;
      typed = input.value = "";
      if (!watched.includes(expression)) watched.push(expression);
      redraw();
    };
    node.append(form);
    return { node, done: all() };
  }

  /** The run so far, the last step on top. */
  function history() {
    const list = el("div", "", "debugList");
    frames.forEach((each, i) => {
      const node = el("button");
      node.type = "button";
      node.dataset.focus = "frame " + each.id;
      if (i === frame) node.setAttribute("aria-current", "step");
      node.append(el("span", each.name));
      if (each.line) node.append(el("small", "Line " + each.line));
      node.onclick = () => {
        frame = i;
        redraw();
      };
      list.append(node);
    });
    if (total > frames.length)
      list.append(el("small", `${total - frames.length} steps before these`));
    return section("The run so far", list);
  }

  function redraw() {
    then(draw);
  }

  /** What can be debugged, while nothing is. */
  function render() {
    if (starting || running) return;
    $("debugStatus").textContent = notice;
    const page = document.createDocumentFragment();
    if (notice) {
      page.append(el("p", notice, trouble ? "bad" : "debugNote"));
    }
    const list = el("div", "", "debugList");
    if (state === "checking")
      page.append(el("small", "Checking…", "debugNote"));
    if (choice && state === "ready") {
      const { models, index } = choice;
      models[index]?.check.results.forEach((result, i) => {
        if (!hasRun(result)) return;
        const breaks = result.verdict === "fails";
        const node = button(
          breaks ? "CircleX" : "CircleCheck",
          "Step through this run",
          () => {
            void begin({ model: index, result: i });
          },
        );
        const name =
          result.name + (result.binding ? " · " + result.binding : "");
        node.setAttribute("aria-label", "Step through " + name);
        node.firstElementChild?.classList.add(breaks ? "bad" : "ok");
        node.append(
          el("span", name),
          el("small", breaks ? "breaks the rule" : "shows the rule"),
        );
        list.append(node);
      });
    }
    if (list.children.length)
      page.append(section("Step through a run of the check", list));
    const own = section("Choose every step");
    own.classList.add("debugOwn");
    if (state === "ready") page.append(own);
    panel.replaceChildren(page);
    if (state === "ready" && $("preview").classList.contains("debugging"))
      void offer(own);
  }

  /** The ways to begin a walk. Only the model knows them. */
  async function offer(own: HTMLElement) {
    const mine = turn;
    own.append(el("small", "Loading…"));
    const title = required(own.firstElementChild, "title");
    try {
      await ask("initialize", {}, { source: options.source() });
      const body = await ask("qedo/starts", { program: "model.qed" });
      if (mine !== turn || !own.isConnected) return;
      const { models } = v.parse(answers.starts, body);
      const combination = el("select");
      combination.setAttribute("aria-label", "Constants");
      models.forEach(({ constants }, i) => {
        combination.append(new Option(constants, String(i)));
      });
      combination.value = String(choice?.index ?? 0);
      const start = el("input");
      start.type = "number";
      start.min = "0";
      const from = el("label", "Initial state ");
      from.append(start);
      const go = button("Play", "Choose every step", () => {
        if (!start.reportValidity()) return;
        const model = Number(combination.value);
        void begin({ model, walk: true, start: Number(start.value) });
      });
      go.append("Start");
      const limit = () => {
        const count = models[Number(combination.value)]?.starts ?? 0;
        start.max = String(Math.max(0, count - 1));
        start.value = "0";
        from.hidden = count < 2;
        go.disabled = count === 0;
      };
      combination.onchange = limit;
      limit();
      own.replaceChildren(
        title,
        el("small", "Take one possible step after the other, without a check."),
        // The constants are chosen above, where the results are.
        ...(!choice && models.length > 1 ? [combination] : []),
        from,
        go,
      );
    } catch {
      if (mine === turn && own.isConnected)
        own.replaceChildren(
          title,
          el("small", "The model has mistakes. Correct them first."),
        );
    }
  }

  document.addEventListener(
    "keydown",
    (e) => {
      if (!running || e.key !== "F10" || e.ctrlKey || e.metaKey || e.shiftKey)
        return;
      if (document.querySelector("dialog[open]")) return;
      e.preventDefault();
      move(e.altKey ? "stepBack" : "next");
    },
    true,
  );

  return {
    receive,
    begin,
    sync,
    end,
    /** The tab was opened. */
    shown: render,
    get running() {
      return running;
    },
    /** The person changed the breakpoints. */
    breakpointsChanged() {
      changed = true;
      then(sendBreakpoints);
    },
  };
}

/** Whether a check has a run to step through. */
export function hasRun(result: T.Model["check"]["results"][number]) {
  return !!result.trace?.steps.length && result.verdict !== "unknown";
}
