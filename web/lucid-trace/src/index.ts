/**
 * Check real TypeScript code against a Lucid model.
 *
 * - Trace checking: call `tracer.step(...)…emit()` where the code takes a
 *   step the model describes; events go to your logger through a sink
 *   (pino, winston, console, OpenTelemetry, JSON lines). `lucid verify
 *   model.lucid app.log` checks every logged run against the model.
 * - Generated tests: `lucid tests model.lucid -o tests.json` writes test
 *   cases; `runTests` or `forEachTest` drive your code through them with an
 *   `Adapter` and report the first difference in each.
 *
 * The event format is §8.5 of the Lucid spec.
 */
export { toJson, type Json } from "./json.js";
export { Tracer, StepBuilder, type Sink, type StepEvent } from "./tracer.js";
export { replay } from "./schedule.js";
export * as sinks from "./sinks.js";
export {
  parseTests,
  runTests,
  runTest,
  forEachTest,
  same,
  who,
  type Adapter,
  type Step,
  type TestCase,
  type TestFile,
  type TestResult,
  type Report,
  type RunOptions,
} from "./testing.js";
