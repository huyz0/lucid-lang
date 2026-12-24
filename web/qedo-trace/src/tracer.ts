import { toJson, type Json } from "./json.js";

/** A step event: the object stored under `qedo` in a log record. */
export type StepEvent = { [key: string]: Json };

/** Where step events go. */
export type Sink = (event: StepEvent) => void;

/**
 * Writes step events. Call {@link Tracer.step} where the code takes a step
 * the model describes, right after the state changes (and before another
 * step can run), so events come out in the order the steps happened.
 */
export class Tracer {
  private seq = 0;

  constructor(
    private readonly sink: Sink,
    private readonly options: { run?: string; checkpoint?: (actor: number) => Promise<void> } = {},
  ) {}

  /** Marks where another call may come in between. `explore` stops here to run the others. Otherwise this only yields. Always `await` it. */
  checkpoint(actor: number): Promise<void> {
    return this.options.checkpoint?.(actor) ?? Promise.resolve();
  }

  /** An event for step `name`: an action, a process step's label or a handler (`on Reply`). */
  step(name: string): StepBuilder {
    return new StepBuilder(this, { step: name });
  }

  /** An event giving the initial state. */
  init(): StepBuilder {
    return new StepBuilder(this, { init: true });
  }

  /** An event giving the final state. Emit it once all calls of the run are done. */
  end(): StepBuilder {
    return new StepBuilder(this, { end: true });
  }

  /** @internal */
  finish(fields: StepEvent): StepEvent {
    const event: StepEvent = { ...fields };
    if (this.options.run !== undefined) event.run = this.options.run;
    event.seq = this.seq++;
    return event;
  }

  /** @internal */
  write(event: StepEvent): void {
    this.sink(event);
  }
}

/** A step event being built; {@link StepBuilder.emit} writes it. */
export class StepBuilder {
  private readonly state: { [key: string]: Json } = {};

  constructor(
    private readonly tracer: Tracer,
    private readonly fields: StepEvent,
  ) {}

  /**
   * The actor copy taking the step: `actor("Teller", 1)` is `Teller[1]`. Leave
   * `id` out for a single actor. The id is the copy's number, or its key for
   * `actor A in S`.
   */
  actor(name: string, id?: unknown): this {
    this.fields.actor = name;
    if (id !== undefined) this.fields.id = toJson(id);
    return this;
  }

  /** A variable's value right after the step, by its model name. */
  set(name: string, value: unknown): this {
    this.state[name] = toJson(value);
    return this;
  }

  /**
   * The event as JSON, without writing it. It takes the next `seq`, so `qedo verify`
   * sees a number left out unless you write it yourself.
   */
  toJSON(): StepEvent {
    const fields = { ...this.fields };
    if (Object.keys(this.state).length > 0) fields.state = { ...this.state };
    return this.tracer.finish(fields);
  }

  /** Writes the event. */
  emit(): void {
    this.tracer.write(this.toJSON());
  }
}
