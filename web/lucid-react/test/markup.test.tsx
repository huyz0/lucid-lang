// Saved markup of the interactive pieces and of views in their selected and
// highlighted states, which the per-view drawings do not show.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  LucidViewer,
  ModelDiagram,
  ResultsList,
  SequenceDiagram,
  StateGraphView,
  StateView,
  TraceTimeline,
} from "../src/index";
import type { ViewerTab } from "../src/LucidViewer";
import { fixture } from "./fixtures";

const html = (el: React.ReactElement) => renderToStaticMarkup(el).replace(/></g, ">\n<");

describe("markup", () => {
  it("results list", async () => {
    const m = fixture("request_reply").models[0];
    await expect(html(<ResultsList model={m} selected={0} onSelect={() => {}} />)).toMatchFileSnapshot("snapshots/results-list.html");
  });

  for (const tab of ["model", "state", "timeline", "sequence", "graph"] as ViewerTab[]) {
    it(`viewer on ${tab}`, async () => {
      await expect(html(<LucidViewer doc={fixture("request_reply")} tab={tab} />)).toMatchFileSnapshot(`snapshots/viewer-${tab}.html`);
    });
  }

  it("viewer of a sweep, of errors and of nothing", async () => {
    await expect(html(<LucidViewer doc={fixture("sweep_int")} />)).toMatchFileSnapshot("snapshots/viewer-sweep.html");
    await expect(html(<LucidViewer doc={fixture("errors_types")} />)).toMatchFileSnapshot("snapshots/viewer-errors.html");
    await expect(html(<LucidViewer doc={fixture("bad_init")} />)).toMatchFileSnapshot("snapshots/viewer-bad-init.html");
  });

  it("selected steps and states", async () => {
    const rr = fixture("request_reply").models[0];
    const trace = rr.check.results[0].trace!;
    await expect(html(<TraceTimeline model={rr} trace={trace} selected={3} onSelect={() => {}} />)).toMatchFileSnapshot("snapshots/timeline-selected.svg");
    await expect(html(<SequenceDiagram model={rr} trace={trace} selected={3} onSelect={() => {}} />)).toMatchFileSnapshot("snapshots/sequence-selected.svg");
    await expect(html(<StateGraphView model={rr} graph={rr.check.graph!} trace={trace} selected={2} />)).toMatchFileSnapshot("snapshots/graph-selected.svg");
    const pools = fixture("pools").models[0];
    const pt = pools.check.results.find((r) => r.trace)!.trace!;
    await expect(html(<ModelDiagram model={pools} state={pt.steps[2].state} hideResults />)).toMatchFileSnapshot("snapshots/model-pools-step2.svg");
    await expect(html(<StateView model={pools} state={pt.steps[2].state} prev={pt.steps[1].state} title="Pools" />)).toMatchFileSnapshot("snapshots/state-pools-step2.svg");
    const faults = fixture("faults").models[0];
    const ft = faults.check.results.find((r) => r.trace)!.trace!;
    const crashedAt = ft.steps.findIndex((s) => s.state.actors.some((a) => a.crashed));
    expect(crashedAt).toBeGreaterThan(0);
    await expect(html(<StateView model={faults} state={ft.steps[crashedAt].state} prev={ft.steps[crashedAt - 1].state} />)).toMatchFileSnapshot("snapshots/state-faults-crashed.svg");
    await expect(html(<ModelDiagram model={faults} state={ft.steps[crashedAt].state} />)).toMatchFileSnapshot("snapshots/model-faults-crashed.svg");
  });

  it("widgets for every kind of value", async () => {
    const types = fixture("types").models[0];
    const tt = types.check.results.find((r) => r.trace)?.trace;
    const state = tt ? tt.steps.at(-1)!.state : types.check.graph?.states.at(-1);
    if (state) {
      await expect(html(<StateView model={types} state={state} />)).toMatchFileSnapshot("snapshots/state-types.svg");
    }
    const vo = fixture("view_options").models[0];
    await expect(html(<StateView model={vo} state={vo.check.graph!.states.at(-1)!} />)).toMatchFileSnapshot("snapshots/state-view-options.svg");
    const mon = fixture("monitors").models[0];
    await expect(html(<StateView model={mon} state={mon.check.graph!.states.at(-1)!} />)).toMatchFileSnapshot("snapshots/state-monitors.svg");
  });
});
