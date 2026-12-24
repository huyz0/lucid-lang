/**
 * Check real TypeScript code against a Qedo model.
 *
 * - Trace checking: call `tracer.step(...)…emit()` where the code takes a
 *   step the model describes; events go to your logger through a sink
 *   (pino, winston, console, OpenTelemetry, JSON lines). `qedo verify
 *   model.qed app.log` checks every logged run against the model.
 * - Generated tests: `qedo tests model.qed -o tests.json` writes test
 *   cases; `runTests` or `forEachTest` drive your code through them with an
 *   `Adapter` and report the first difference in each.
 * - Finding races: `explore` in `@qedo/trace/explore` runs calls in every order.
 *
 * The event format is §8.5 of the Qedo spec.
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
  arg,
  who,
  type Adapter,
  type Step,
  type TestCase,
  type TestFile,
  type TestResult,
  type Report,
  type RunOptions,
} from "./testing.js";
