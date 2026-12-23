import { describe, expect, it } from "vitest";
import { figure, FigureError, renderSvg, StateView, VIEWS } from "../src/index";
import { fixture, fixtures } from "./fixtures";

/** Fixtures whose drawings are saved and compared, one per feature. */
const SNAPSHOT = [
  "crossing",
  "transfer",
  "request_reply",
  "die_hard",
  "raft_election",
  "alternating_bit",
  "monitors",
  "pools",
  "faults",
  "timers",
  "channel_options",
  "liveness",
  "sweep_int",
  "peterson",
  "view_shapes",
];

function draw(name: string, view: (typeof VIEWS)[number]): string | null {
  try {
    return renderSvg(figure(fixture(name), { view }));
  } catch (e) {
    if (e instanceof FigureError) return null;
    throw e;
  }
}

/** Checks a drawing is a sized standalone SVG with sane numbers. */
function wellFormed(svg: string) {
  expect(svg.startsWith('<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg"')).toBe(true);
  expect(svg).not.toMatch(/NaN|undefined|Infinity|\[object/);
  const [, w, h] = /width="(\d+)" height="(\d+)"/.exec(svg)!;
  expect(Number(w)).toBeGreaterThan(100);
  expect(Number(h)).toBeGreaterThan(50);
  expect(svg).toContain(`viewBox="0 0 ${w} ${h}"`);
  // Every text starts inside the drawing.
  for (const m of svg.matchAll(/<text x="(-?[\d.]+)" y="(-?[\d.]+)"/g)) {
    expect(Number(m[1])).toBeGreaterThanOrEqual(0);
    expect(Number(m[1])).toBeLessThanOrEqual(Number(w));
    expect(Number(m[2])).toBeGreaterThan(0);
    expect(Number(m[2])).toBeLessThanOrEqual(Number(h));
  }
  // Arrow markers point at markers that exist.
  for (const m of svg.matchAll(/marker-end="url\(#([^)]+)\)"/g)) {
    expect(svg).toContain(`id="${m[1]}"`);
  }
}

describe("every fixture draws in every view that applies", () => {
  for (const [name, doc] of fixtures) {
    it(name, () => {
      if (doc.errors) {
        expect(() => figure(doc, { view: "model" })).toThrow(FigureError);
        return;
      }
      let drawn = 0;
      for (const view of VIEWS) {
        const svg = draw(name, view);
        if (svg !== null) {
          wellFormed(svg);
          drawn++;
        }
      }
      expect(drawn).toBeGreaterThanOrEqual(1);
    });
  }
});

describe("saved drawings", () => {
  for (const name of SNAPSHOT) {
    for (const view of VIEWS) {
      it(`${name} ${view}`, async () => {
        const svg = draw(name, view);
        if (svg === null) return;
        await expect(svg).toMatchFileSnapshot(`snapshots/${name}-${view}.svg`);
      });
    }
  }
});

describe("a ring", () => {
  const boxes = (count: number, w: number) => {
    const doc = structuredClone(fixture("view_shapes"));
    const model = doc.models[0];
    const state = model.check.graph!.states[0];
    const one = state.actors[0];
    state.actors = Array.from({ length: count }, (_, i) => ({ ...one, copy: `${"P".repeat(w)}[${i + 1}]` }));
    const svg = renderSvg(<StateView model={model} state={state} />);
    const cards = [...svg.matchAll(/<rect x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)" rx="8"/g)];
    return { svg, cards: cards.map((m) => m.slice(1).map(Number)) };
  };
  for (const count of [3, 4, 5, 8, 13]) {
    it(`of ${count} keeps its cards apart and in the drawing`, () => {
      const { svg, cards } = boxes(count, count);
      expect(svg).toContain("<ellipse");
      expect(cards).toHaveLength(count);
      wellFormed(svg);
      const width = Number(/width="(\d+)"/.exec(svg)![1]);
      cards.forEach(([x, y, w, h], i) => {
        expect(x + w).toBeLessThanOrEqual(width);
        for (const [x2, y2, w2, h2] of cards.slice(0, i)) {
          expect(x + w <= x2 || x2 + w2 <= x || y + h <= y2 || y2 + h2 <= y).toBe(true);
        }
      });
    });
  }
  it("of two is a row", () => {
    const { svg, cards } = boxes(2, 1);
    expect(svg).not.toContain("<ellipse");
    expect(cards[0][1]).toBe(cards[1][1]);
  });
});
