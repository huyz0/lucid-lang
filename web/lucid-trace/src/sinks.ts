import type { Sink, StepEvent } from "./tracer.js";

/** Writes `{"lucid": …}` records, one per line, e.g. to `process.stdout.write`. */
export function jsonLines(write: (line: string) => void): Sink {
  return (event) => write(JSON.stringify({ lucid: event }) + "\n");
}

/** Keeps events in memory, for tests. */
export interface MemorySink extends Sink {
  readonly events: StepEvent[];
  /** The events as a log that `lucid verify` reads. */
  lines(): string;
}

export function memory(): MemorySink {
  const events: StepEvent[] = [];
  const sink = ((event: StepEvent) => {
    events.push(event);
  }) as MemorySink;
  Object.defineProperty(sink, "events", { value: events });
  sink.lines = () => events.map((e) => JSON.stringify({ lucid: e }) + "\n").join("");
  return sink;
}

/** A pino logger (or any logger called as `info(object, message)`). */
export function pino(logger: { info(obj: object, msg: string): void }): Sink {
  return (event) => logger.info({ lucid: event }, "lucid step");
}

/** A winston logger (or any logger called as `info(message, meta)`). */
export function winston(logger: { info(msg: string, meta: object): void }): Sink {
  return (event) => logger.info("lucid step", { lucid: event });
}

/** `console.log` of one JSON record per event. */
export function consoleJson(log: (line: string) => void = console.log): Sink {
  return (event) => log(JSON.stringify({ msg: "lucid step", lucid: event }));
}

/**
 * Adds an OpenTelemetry span event named `lucid step` with the attribute
 * `lucid` holding the event's JSON. Pass a function that returns the current
 * span, e.g. `() => trace.getActiveSpan()`.
 */
export function otel(span: () => { addEvent(name: string, attributes: Record<string, string>): unknown } | undefined): Sink {
  return (event) => {
    span()?.addEvent("lucid step", { lucid: JSON.stringify(event) });
  };
}
