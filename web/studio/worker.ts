import { readState, readCheck } from "./checker-data.ts";
import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import type { TreeRequest } from "./hierarchy.ts";
import type { DebugAnswer, DebugRequest } from "./debugger.ts";
export interface ProjectionQuery {
  query: number;
  tree: TreeRequest | null;
  reveal?: number;
  group: string;
  range: Interval;
  expanded: boolean;
  index: number;
  selected: number;
  inspect: boolean;
  unit?: number;
  kind: string;
  offset: number;
  cuts: number[] | null;
}
type WorkerInput =
  | WebAssembly.Module
  | string
  | ProjectionQuery
  | (DebugRequest & { files?: Files })
  | { source: string; files: Files }
  | { id: number; source: string };
/** What each file that `use` or `refines` names holds, or why it cannot be read. */
export type Files = Record<string, { text: string } | { error: string }>;
export type Interval = [number, number];
export interface Projection {
  query: number;
  path?: { range: Interval; history: Interval[] };
  graph?: {
    tree?: ReturnType<typeof hierarchy>["tree"];
    states: T.GraphState[];
    edges: { from: number; to: number; unit: number; count: number }[];
    init: number[];
    focus: string | null;
  };
  detail?: {
    rank: number;
    total: number;
    outgoing: { to: number; unit: number }[];
    state: T.State | null;
  };
}
import { hierarchy } from "./hierarchy.ts";
let levels: Uint32Array[];
import { initSync, Explorer, expressions } from "./pkg/qedo_wasm_viz.js";

let session: Explorer | undefined,
  activeIndex: number | undefined,
  activeKey: string,
  boundaries: Uint32Array;
// Split between distinct values first. Once a value is expanded, page
// through its members in state ID order. Keep two outer context groups.
function valueCuts(range: Interval, expanded: boolean) {
  const [start, end] = range,
    total = required(boundaries.at(-1), "boundaries.at(-1)");
  const first = boundaries.indexOf(start),
    last = boundaries.indexOf(end);
  const byValue = first >= 0 && last > first && (!expanded || last - first > 1);
  const count = byValue ? last - first : end - start;
  const width = Math.ceil(count / 8),
    cuts = start ? [0] : [];
  for (let i = 0; i < count; i += width)
    cuts.push(byValue ? atIndex(boundaries, first + i) : start + i);
  cuts.push(end);
  if (end < total) cuts.push(total);
  return cuts;
}
function valueLabel(
  session: Explorer,
  index: number,
  start: number,
  end: number,
) {
  const first = session.group_label(index, start) ?? "",
    last = session.group_label(index, end - 1) ?? "";
  return first === last ? first : first + " … " + last;
}
/** A new session with the files that a model names. */
function begin(files: Files = {}) {
  session = new Explorer();
  activeIndex = undefined;
  for (const [name, file] of Object.entries(files))
    if ("text" in file) session.provide(name, file.text);
    else session.unavailable(name, file.error);
  return session;
}
function debug(data: DebugRequest & { files?: Files }) {
  let answer: DebugAnswer;
  try {
    // The session of the check knows its results. A new worker has none.
    session ??= begin(data.files);
    if (data.source != null) session.debug(data.source);
    const request = JSON.stringify({
      seq: data.debug,
      command: data.command,
      arguments: data.arguments,
    });
    const messages: unknown = JSON.parse(session.request(request));
    answer = { debug: data.debug, messages };
  } catch (error) {
    answer = { debug: data.debug, crash: String(error) };
  }
  postMessage(answer);
}
function check(source: string, files: Files = {}) {
  const session = begin(files);
  const response = readCheck(session.check(source));
  response.models.forEach((model: T.Model, i: number) => {
    const initial = session.initial(i);
    if (initial == null) return;
    model.check.explorer = { initial, index: i };
    if (model.check.graph) return;
    model.check.results.forEach((r, j) => {
      if (r.trace) r.trace.ids = session.trace_ids(i, j);
    });
  });
  postMessage(response);
}
onmessage = ({ data }: MessageEvent<WorkerInput>) => {
  if (data instanceof WebAssembly.Module) {
    initSync({ module: data });
    return;
  }
  if (typeof data === "string") {
    check(data);
  } else if ("debug" in data) {
    debug(data);
  } else if ("files" in data) {
    check(data.source, data.files);
  } else if ("query" in data) {
    const active = required(session, "session");
    const {
      query,
      index,
      selected,
      offset,
      unit,
      kind,
      inspect,
      group,
      range,
      expanded,
    } = data;
    if (activeIndex !== index || activeKey !== group) {
      boundaries = active.group(index, group);
      levels = [boundaries];
      if (data.tree)
        for (let i = 1; i < data.tree.depth; i++)
          levels.push(active.level_bounds(index, i));
      activeIndex = index;
      activeKey = group;
    }
    const response: Projection = { query };
    let cuts = data.cuts;
    let plan: ReturnType<typeof hierarchy> | undefined;
    if (cuts && data.tree) {
      plan = hierarchy(active, index, levels, {
        ...data.tree,
        ...(data.reveal == null ? {} : { reveal: data.reveal }),
      });
      cuts = plan.cuts;
    } else if (data.reveal != null && group && boundaries.length) {
      const pos = active.rank(index, data.reveal);
      let focus: Interval = [
        0,
        required(boundaries.at(-1), "boundaries.at(-1)"),
      ];
      const history = [];
      for (;;) {
        cuts = valueCuts(focus, history.length > 0);
        const right = cuts.findIndex((v) => v > pos);
        if (atIndex(cuts, right) - atIndex(cuts, right - 1) === 1) break;
        history.push(focus);
        focus = [atIndex(cuts, right - 1), atIndex(cuts, right)];
      }
      response.path = { range: focus, history };
    } else if (cuts && group && boundaries.length) {
      cuts = valueCuts(range, expanded);
    }

    if (cuts) {
      const raw = active.project(index, new Uint32Array(cuts), unit, kind);
      const states = [],
        edges = [],
        init = [],
        indices = [];
      const n = cuts.length - 1;
      for (let i = 0; i < n; i++) {
        const count = atIndex(raw, i * 4),
          id = atIndex(raw, i * 4 + 1),
          initial = atIndex(raw, i * 4 + 2),
          internal = atIndex(raw, i * 4 + 3);
        if (!count) continue;
        indices[i] = states.length;
        if (initial) init.push(states.length);
        const start = atIndex(cuts, i),
          end = atIndex(cuts, i + 1);
        let label: string | undefined;
        const node = plan?.nodes[i];
        if (node) {
          label = node.title || node.path.at(-1);
        } else if (group && boundaries.length) {
          if (count === 1)
            label = active.group_label(index, active.rank(index, id));
          else {
            label = valueLabel(active, index, start, end);
            if (boundaries.indexOf(start) < 0 || boundaries.indexOf(end) < 0) {
              label += " · " + (start + 1) + "–" + end;
            }
          }
        }
        states.push(
          count === 1 && !node?.bundle
            ? {
                ...readState(
                  required(active.state(index, id), "session.state(index, id)"),
                ),
                id,
                count,
                start,
                end,
                ...(label ? { label } : {}),
              }
            : {
                count,
                start,
                end,
                internal,
                initial,
                ...(label ? { label } : {}),
              },
        );
        if (node) Object.assign(atIndex(states, states.length - 1), node);
      }
      for (let j = n * 4; j < raw.length; j += 4) {
        const a = atIndex(raw, j),
          b = atIndex(raw, j + 1),
          action = atIndex(raw, j + 2),
          count = atIndex(raw, j + 3);
        edges.push({
          from: atIndex(indices, a),
          to: atIndex(indices, b),
          unit: action,
          count,
        });
      }
      response.graph = {
        ...(plan ? { tree: plan.tree } : {}),
        states,
        edges,
        init,
        focus: response.path?.history.length
          ? valueLabel(active, index, ...response.path.range)
          : group && expanded
            ? valueLabel(active, index, range[0], range[1])
            : null,
      };
    }
    if (selected >= 0) {
      const page = active.outgoing(index, selected, offset, unit);
      const outgoing = [];
      for (let i = 1; i < page.length; i += 2)
        outgoing.push({ to: atIndex(page, i), unit: atIndex(page, i + 1) });
      response.detail = {
        rank: active.rank(index, selected),
        total: atIndex(page, 0),
        outgoing,
        state: inspect
          ? readState(
              required(
                active.state(index, selected),
                "session.state(index, selected)",
              ),
            )
          : null,
      };
    }
    postMessage(response);
  } else {
    const tree: unknown = JSON.parse(expressions(data.source));
    postMessage({ id: data.id, tree });
  }
};
