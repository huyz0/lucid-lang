// Process layouts with early finishes, loops back and jumps ahead, which the
// example models only partly reach.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { layoutProcess, ProcessGraph } from "../src/process";
import type { Process } from "../src/types";

const step = (at: number, label: string, next: number[], done = false, progress = false) => ({
  at,
  label,
  line: at + 1,
  next,
  done,
  progress,
});

// Out of order on purpose: steps are laid out by position.
const proc: Process = {
  entry: 0,
  steps: [
    step(30, "last", [0], true),
    step(0, "first", [10, 30], true, true),
    step(20, "third", [30, 99]),
    step(10, "second", [20, 0], true),
  ],
};

describe("process layout", () => {
  it("routes finishes left and jumps right", async () => {
    const l = layoutProcess(proc);
    expect(l.nodes.map((n) => n.label)).toEqual(["first", "second", "third", "last"]);
    // Two early finishes, so two lanes on the left.
    expect(l.nodes[0].x).toBe(2 * 10 + 6);
    expect(l.done).not.toBeNull();
    expect(l.done!.y).toBe(l.nodes[3].y + (l.nodes[1].y - l.nodes[0].y));
    expect(l.height).toBe(l.done!.y + l.done!.h);
    await expect(JSON.stringify(l, null, 1)).toMatchFileSnapshot("snapshots/process-layout.json");
    const svg = renderToStaticMarkup(
      <svg>
        <ProcessGraph layout={l} idPrefix="p" x={3} y={4} here={new Map([["second", ["1", "22"]], ["done", ["3"]]])} />
      </svg>,
    );
    await expect(svg.replace(/></g, ">\n<")).toMatchFileSnapshot("snapshots/process-graph.svg");
  });

  it("lays out a process with no finish or no steps", () => {
    const loop = layoutProcess({ entry: 0, steps: [step(0, "a", [5]), step(5, "b", [0])] });
    expect(loop.done).toBeNull();
    expect(loop.nodes[0].x).toBe(0);
    expect(loop.height).toBe(loop.nodes[1].y + loop.nodes[1].h);
    // One loop back: one lane on the right plus a margin.
    expect(loop.width).toBe(loop.nodes[0].w + 6 + 10 + 4);
    const straight = layoutProcess({ entry: 0, steps: [step(0, "a", [5]), step(5, "b", [], true)] });
    expect(straight.width).toBe(straight.nodes[0].w + 6);
    expect(straight.edges.map((e) => e.to)).toEqual([5, -1]);
    const empty = layoutProcess({ entry: 0, steps: [] });
    expect(empty).toEqual({ width: 66, height: 0, nodes: [], edges: [], done: null });
  });
});
