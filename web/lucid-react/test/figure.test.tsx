import { describe, expect, it } from "vitest";
import { figure, FigureError, renderSvg } from "../src/index";
import type { LucidDocument } from "../src/types";
import { fixture } from "./fixtures";

const svg = (doc: LucidDocument, opts: Parameters<typeof figure>[1]) => renderSvg(figure(doc, opts));

describe("figure", () => {
  const rr = fixture("request_reply");
  it("draws the model, with positions at a step when asked", () => {
    expect(svg(rr, { view: "model" })).toContain("<title>Model: Request and reply</title>");
    const tr = fixture("transfer");
    const plain = svg(tr, { view: "model" });
    const at0 = svg(tr, { view: "model", step: 0 });
    expect(plain).not.toBe(at0);
    // At step 0 both copies are at start: two badges.
    expect(at0.match(/fill="#fff" text-anchor="middle">[12]</g)).toHaveLength(2);
    expect(svg(tr, { view: "model", property: "money is conserved" })).toContain("done");
  });
  it("draws the trace views of the picked result", () => {
    expect(svg(rr, { view: "timeline" })).toContain("&quot;every client is served (for c = Client[1])&quot; fails after 6 steps (repeats forever)");
    expect(svg(rr, { view: "sequence", property: "both are served" })).toContain("holds; reached in 6 steps");
    const st = svg(rr, { view: "state", step: 0 });
    expect(st).toContain(": initial state");
    expect(svg(rr, { view: "state", step: 3 })).toContain("after step 3, lose a message from net");
    expect(svg(rr, { view: "state" })).toContain("after step 6");
  });
  it("draws the state graph with or without a trace", () => {
    expect(svg(fixture("crossing"), { view: "graph" })).toContain("State graph, &quot;cars and people");
    const quiet = fixture("peterson");
    expect(quiet.models[0].check.graph).not.toBeNull();
    expect(svg(quiet, { view: "graph" })).toContain("<title>State graph</title>");
  });
  it("says why it cannot draw", () => {
    const quiet = fixture("chang_roberts");
    expect(() => figure(quiet, { view: "timeline" })).toThrow("the timeline needs a trace, and no result has one (every property holds)");
    expect(() => figure(rr, { view: "timeline", property: "no runtime errors" })).toThrow('"no runtime errors" has no trace to draw: it holds');
    expect(() => figure(rr, { view: "state", step: 7 })).toThrow("step 7 is not in the trace; it has steps 0 to 6");
    expect(() => figure(rr, { view: "state", step: -1 })).toThrow(FigureError);
    expect(() => figure(rr, { view: "state", step: 1.5 })).toThrow(FigureError);
    expect(() => figure(rr, { view: "model", model: 3 })).toThrow("there is no model 3; the document has 1");
    expect(() => figure(fixture("chang_roberts"), { view: "graph" })).toThrow(/only for small models; this one has \d+ states/);
    expect(() => figure(fixture("errors_types"), { view: "model" })).toThrow(/^the model has errors:\n/);
  });
  it("draws each model of a sweep", () => {
    const sweep = fixture("sweep_int");
    expect(sweep.models.length).toBeGreaterThan(1);
    const a = svg(sweep, { view: "model", model: 0 });
    const b = svg(sweep, { view: "model", model: 1 });
    expect(a).not.toBe(b);
    expect(a).toMatch(/[A-Za-z_]+ = -?\d/);
  });
});
