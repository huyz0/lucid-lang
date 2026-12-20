import type { ReactElement } from "react";
import type { LucidDocument, Model, Result } from "./types.js";
import { ModelDiagram } from "./ModelDiagram.js";
import { resultLabel, traced } from "./rows.js";
import { SequenceDiagram } from "./SequenceDiagram.js";
import { StateGraphView } from "./StateGraphView.js";
import { StateView } from "./StateView.js";
import { TraceTimeline } from "./TraceTimeline.js";
import { verdictStyle } from "./verdict.js";

export const VIEWS = ["model", "state", "timeline", "sequence", "graph"] as const;
export type ViewName = (typeof VIEWS)[number];

export interface FigureOptions {
  view: ViewName;
  /** Which model of a sweep (default 0). */
  model?: number;
  /** The result whose trace to draw: its name, with or without `scenario: `. */
  property?: string;
  /** The trace step for the state view (default: the last). */
  step?: number;
}

/** Why a figure cannot be drawn, in words for the person who asked. */
export class FigureError extends Error {}

/** The result to draw: the named one, else the first failure, else the first trace. */
export function pickResult(model: Model, property?: string): Result | null {
  if (property !== undefined) {
    const found = model.check.results.find((r) => r.name === property || r.name === `scenario: ${property}`);
    if (found === undefined) {
      const names = model.check.results.map((r) => `"${r.name}"`).join(", ");
      throw new FigureError(`no property named "${property}"; the model has ${names}`);
    }
    return found;
  }
  const withTrace = traced(model);
  return withTrace.find((r) => r.verdict === "fails") ?? withTrace[0] ?? null;
}

function needTrace(res: Result | null, view: string) {
  if (res === null) {
    throw new FigureError(`the ${view} needs a trace, and no result has one (every property holds)`);
  }
  if (res.trace === null || res.trace.steps.length === 0) {
    throw new FigureError(`"${res.name}" has no trace to draw: it ${verdictStyle(res).summary}`);
  }
  return res.trace;
}

/** A drawing of one part of a checked document. */
export function figure(doc: LucidDocument, opts: FigureOptions): ReactElement {
  if (doc.errors && doc.errors.length > 0) {
    throw new FigureError(`the model has errors:\n${doc.errors.map((e) => e.text).join("\n")}`);
  }
  const index = opts.model ?? 0;
  const model = doc.models[index];
  if (model === undefined) {
    throw new FigureError(`there is no model ${index}; the document has ${doc.models.length}`);
  }
  const res = opts.view === "model" && opts.step === undefined && opts.property === undefined ? null : pickResult(model, opts.property);
  const title = res === null ? "" : `"${resultLabel(res.name, res.binding)}" ${verdictStyle(res).summary}`;
  switch (opts.view) {
    case "model": {
      if (res === null) return <ModelDiagram model={model} />;
      const trace = needTrace(res, "model view at a step");
      const step = stepIndex(opts.step, trace.steps.length);
      return <ModelDiagram model={model} state={trace.steps[step].state} />;
    }
    case "timeline":
      return <TraceTimeline model={model} trace={needTrace(res, "timeline")} title={title} />;
    case "sequence":
      return <SequenceDiagram model={model} trace={needTrace(res, "sequence diagram")} title={title} />;
    case "state": {
      const trace = needTrace(res, "state view");
      const step = stepIndex(opts.step, trace.steps.length);
      const s = trace.steps[step];
      const caption = step === 0 ? `${title}: initial state` : `${title}: after step ${step}, ${s.text}`;
      return <StateView model={model} state={s.state} prev={step > 0 ? trace.steps[step - 1].state : null} caption={caption} />;
    }
    case "graph": {
      const graph = model.check.graph;
      if (graph === null) {
        throw new FigureError(`the state graph is drawn only for small models; this one has ${model.check.states} states`);
      }
      return <StateGraphView model={model} graph={graph} trace={res?.trace ?? null} title={res ? `State graph, ${title}` : "State graph"} />;
    }
  }
}

function stepIndex(step: number | undefined, count: number): number {
  if (step === undefined) return count - 1;
  if (!Number.isInteger(step) || step < 0 || step >= count) {
    throw new FigureError(`step ${step} is not in the trace; it has steps 0 to ${count - 1}`);
  }
  return step;
}
