import { atIndex, required } from "./guards.ts";
import type { Explorer } from "./pkg/lucid_wasm_viz.js";
export interface TreeRequest {
  open: string[];
  page: number;
  focus?: string;
  depth: number;
  reveal?: number;
}
interface Branch {
  key?: string;
  start: number;
  end: number;
  level?: number;
  depth?: number;
  bundle: boolean;
  title: string;
  path: string[];
  open?: boolean;
  page?: number;
}
// Boundaries for each level include all ancestor boundaries. A group is
// identified by its rank interval and level, never by its display label.
function lowerBound(values: Uint32Array, x: number) {
  let lo = 0,
    hi = values.length;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (atIndex(values, mid) < x) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}
export function hierarchy(
  session: Explorer,
  index: number,
  bounds: Uint32Array[],
  request: TreeRequest,
) {
  const { open, page, focus, reveal } = request;
  const expanded = new Set(open);
  const rank = reveal == null ? null : session.rank(index, reveal);
  const rows: (Branch & { key: string; level: number; depth: number })[] = [],
    frontier: Branch[] = [];
  const total = required(atIndex(bounds, 0).at(-1), "bounds[0].at(-1)");
  const label = (pos: number, level: number) =>
    session.level_label(index, pos, level) ?? "";
  let target: number | undefined;
  function visit(
    start: number,
    end: number,
    level: number,
    parents: string[],
    depth: number,
  ) {
    const b = bounds[level];
    const left = b ? lowerBound(b, start) : start,
      right = b ? lowerBound(b, end) : end;
    const step = Math.ceil((right - left) / 6);
    for (let i = left; i < right; i += step) {
      const j = Math.min(i + step, right),
        lo = b ? atIndex(b, i) : i,
        hi = b ? atIndex(b, j) : j;
      const block = j - i > 1;
      const next = level + (block ? 0 : 1);
      const title = b
        ? label(lo, level) + (block ? " … " + label(hi - 1, level) : "")
        : block
          ? "Members " + (i - left + 1) + "–" + (j - left)
          : "";
      const path = title ? [...parents, title] : parents;
      const key = [level, lo, hi].join(":");
      const bundle = block || next < bounds.length || hi - lo > 1;
      const onPath = rank !== null && lo <= rank && rank < hi;
      if (bundle && onPath) expanded.add(key);
      const isOpen = bundle && expanded.has(key);
      const node = {
        key,
        start: lo,
        end: hi,
        level,
        depth,
        bundle,
        title,
        path,
        open: isOpen,
      };
      if (bundle) rows.push(node);
      if (focus === key || onPath) target = frontier.length;
      if (isOpen) visit(lo, hi, next, path, depth + 1);
      else frontier.push(node);
    }
  }
  visit(0, total, 0, [], 0);
  // Keep the entire partition in each projection, coalescing off-page
  // siblings into context nodes. No transition disappears at a page edge.
  const size = 12,
    pages = Math.ceil(frontier.length / size);
  const current = Math.min(
    pages - 1,
    target == null ? page : Math.floor(target / size),
  );
  const first = current * size,
    last = Math.min(frontier.length, first + size);
  const nodes = frontier.slice(first, last);
  if (first)
    nodes.unshift({
      start: 0,
      end: atIndex(nodes, 0).start,
      bundle: true,
      page: current - 1,
      title: "‹ Previous groups",
      path: [],
    });
  if (last < frontier.length)
    nodes.push({
      start: required(nodes.at(-1), "nodes.at(-1)").end,
      end: total,
      bundle: true,
      page: current + 1,
      title: "More groups ›",
      path: [],
    });
  return {
    nodes,
    cuts: [...nodes.map((n) => n.start), total],
    tree: { rows, open: [...expanded], page: current, pages, focus },
  };
}
