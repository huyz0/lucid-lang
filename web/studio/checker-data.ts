import * as v from "valibot";
import type { CheckResult, State, Value } from "./types.ts";

// Check only the wire fields consumed by Studio. Preserve checker metadata
// and avoid copying large graphs when validating them.
const text = v.string(),
  number = v.number(),
  flag = v.boolean();
const strings = v.array(text);
const value: v.GenericSchema<Value> = v.lazy(() =>
  v.object({
    k: text,
    v: v.exactOptional(v.union([text, number, flag])),
    fields: v.exactOptional(v.array(v.object({ name: text, value }))),
    items: v.exactOptional(v.array(value)),
    entries: v.exactOptional(v.array(v.tuple([value, value]))),
  }),
);
const values = v.record(text, value);
const state = v.object({
  shown: v.exactOptional(values),
  globals: values,
  actors: v.array(
    v.object({
      copy: text,
      vars: values,
      at: v.nullable(text),
      done: flag,
      crashed: flag,
    }),
  ),
  channels: v.array(v.object({ name: text, messages: v.array(value) })),
});
const trace = v.object({
  failure: v.nullable(text),
  loop_start: v.nullable(number),
  waiting: v.exactOptional(strings),
  steps: v.array(v.object({ state, text, unit: v.nullable(number) })),
});
const graph = v.object({
  states: v.array(state),
  init: v.array(number),
  edges: v.array(v.object({ from: number, to: number, unit: number })),
});
const diagnostics = v.array(
  v.object({
    message: text,
    severity: v.exactOptional(text),
    help: v.exactOptional(text),
    line: v.exactOptional(number),
    column: v.exactOptional(number),
    endLine: v.exactOptional(number),
    endColumn: v.exactOptional(number),
  }),
);
const named = v.object({ name: text });
const result = v.object({
  errors: v.exactOptional(diagnostics),
  models: v.array(
    v.object({
      name: text,
      warnings: v.exactOptional(diagnostics),
      globals: v.array(v.object({ name: text, type: text })),
      actors: v.array(v.object({ copies: strings, vars: v.array(named) })),
      units: v.array(named),
      properties: v.array(v.object({ name: text, line: number })),
      sweep: v.array(v.object({ name: text, value })),
      view: v.array(
        v.object({
          targets: strings,
          widget: strings,
          options: v.record(text, text),
          show: v.nullable(text),
        }),
      ),
      check: v.object({
        states: number,
        steps: number,
        all_hold: flag,
        error: v.nullable(text),
        incomplete: strings,
        notes: strings,
        graph: v.nullable(graph),
        results: v.array(
          v.object({
            name: text,
            reason: v.nullable(text),
            relies: v.exactOptional(text),
            verdict: text,
            binding: text,
            trace: v.nullable(trace),
          }),
        ),
      }),
    }),
  ),
});
export function readCheck(json: string): CheckResult {
  const data: unknown = JSON.parse(json);
  if (!v.is(result, data)) throw Error("Invalid checker result");
  return data;
}
export function readState(json: string): State {
  const data: unknown = JSON.parse(json);
  if (!v.is(state, data)) throw Error("Invalid checker state");
  return data;
}
