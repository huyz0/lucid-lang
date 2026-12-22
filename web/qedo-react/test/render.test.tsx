import { describe, expect, it } from "vitest";
import { figure, FigureError, renderSvg, VIEWS } from "../src/index";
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
