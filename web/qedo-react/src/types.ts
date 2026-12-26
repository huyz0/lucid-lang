/**
 * Qedo View JSON, as written by `qedo check --json model.qed`
 * (crates/qedo-checker/src/json.rs). One document per source file.
 */

export interface QedoDocument {
  version: 1;
  /** One per combination of swept constants (one when nothing is swept). */
  models: Model[];
  /** Syntax or model errors; `models` is empty when present. */
  errors?: ModelError[];
}

export interface ModelError {
  message: string;
  line: number;
  /** The message with the source line and caret, as the CLI prints it. */
  text: string;
}

export interface Model {
  name: string;
  sweep: { name: string; value: Value }[];
  globals: Variable[];
  /** Monitor names; their variables are in each state's `monitors`. */
  monitors: string[];
  actors: Actor[];
  channels: Channel[];
  /** Units of fairness: actions, handlers and process copies, plus faults. */
  units: Unit[];
  properties: { name: string; line: number }[];
  view: ViewHint[];
  check: Check;
}

export interface Variable {
  name: string;
  type: string;
}

export interface Actor {
  name: string;
  /** How each copy is written: `Phil[1]`, or the bare name for one copy. */
  copies: string[];
  pool: boolean;
  may_crash: boolean;
  vars: (Variable & { timer: boolean })[];
  process: Process | null;
}

export interface Process {
  /** Position of the first step. */
  entry: number;
  steps: ProcessStep[];
}

export interface ProcessStep {
  /** Position in the step program; `next` refers to these. */
  at: number;
  label: string;
  line: number;
  next: number[];
  /** Whether the process can finish after this step. */
  done: boolean;
  progress: boolean;
}

export interface Channel {
  name: string;
  /** Message type. */
  message: string;
  capacity: number;
  /** One queue per instance: `net`, or `inbox[Node[1]]` … for `per`. */
  instances: string[];
  per_actor: string | null;
  delivery: "fifo" | "reorder";
  lossy: boolean;
  duplicate: boolean;
  /** Actor names; "" is a top-level action. */
  senders: string[];
  receivers: string[];
}

export type UnitKind =
  | "action"
  | "handler"
  | "process"
  | "ignore"
  | "lose"
  | "duplicate"
  | "crash"
  | "restart"
  | "tick";

export interface Unit {
  name: string;
  kind: UnitKind;
  owner: string | null;
  /** By itself: `unfair` also for an action that a `fair` line is about. */
  fairness: "unfair" | "weak" | "strong";
}

export interface ViewHint {
  /** Source text of each target: `alice`, `Phil`, `holder`. */
  targets: string[];
  /** Widget words: `["bars"]`, `["chip", "colours"]`, `["edges", "from", …]`. */
  widget: string[];
  /** `colours {red: "#d33"}` and similar. */
  options: Record<string, string>;
  /** For `show name = expr`: the expression text. */
  show: string | null;
  /** For `show name = expr`: the type of the value, where it is known. */
  type?: string;
  /** The enum types among the targets, written as in a variable's type. */
  types?: string[];
}

export interface Check {
  states: number;
  steps: number;
  depth: number;
  /** Why exploration stopped early; empty for a complete check. */
  incomplete: string[];
  error: string | null;
  notes: string[];
  all_hold: boolean;
  fired: { unit: string; count: number }[];
  /** The actions, handlers and process steps of the model. Older documents have none. */
  coverage?: Covered[];
  results: Result[];
  /** The whole reachable graph, for small models only. */
  graph: StateGraph | null;
}

/** A step as the model writes it, and whether a run that was checked takes it. */
export interface Covered {
  name: string;
  /** Where it starts. */
  line: number;
  /** The first and last line of each part. Steps can share lines. */
  lines: [number, number][];
  happened: boolean;
  /** What stops a step that never happened, if a complete check can say. */
  why?: string;
}

export type Verdict = "holds" | "witnessed" | "fails" | "unknown";

export interface Result {
  name: string;
  /** `for each` values of the failing instance, e.g. `c = Client[1]`. */
  binding: string;
  verdict: Verdict;
  reason: string | null;
  /**
   * For a rule about whole runs that holds: the fairness that it relies on,
   * such as `Bake happens some day if it stays possible`.
   */
  relies?: string;
  trace: Trace | null;
}

export interface Trace {
  /** For a run that repeats forever: the step the last step returns to. */
  loop_start: number | null;
  failure: string | null;
  /**
   * One sentence each. For a deadlock: what each one waits for. For a run that
   * repeats forever: what could happen there, but nothing forces it.
   */
  waiting?: string[];
  steps: TraceStep[];
}

export interface TraceStep {
  /** Index into `units`; null for the initial state and stutter steps. */
  unit: number | null;
  text: string;
  events: Event[];
  state: State;
}

export type Event =
  | { kind: "step"; who: string | null; name: string }
  | { kind: "send"; who: string | null; msg: Value }
  | { kind: "receive"; who: string | null; msg: Value };

export interface State {
  /** The colour of the last `state when … as colour` that holds here. */
  colour?: string;
  /** The values of the `show name = …` lines. */
  shown?: Record<string, Value>;
  globals: Record<string, Value>;
  monitors: Record<string, Value>;
  actors: ActorState[];
  channels: QueueState[];
}

export interface ActorState {
  copy: string;
  /** Index into `actors`. */
  actor: number;
  vars: Record<string, Value>;
  /** Label of the current process step; null without a process or when done. */
  at: string | null;
  done: boolean;
  /** False for a pool copy not spawned yet. */
  alive: boolean;
  crashed: boolean;
}

export interface QueueState {
  /** Instance name, e.g. `back[Client[1]]`. */
  name: string;
  channel: string;
  messages: Value[];
}

export interface StateGraph {
  init: number[];
  states: State[];
  /** `unit` indexes `units`. */
  edges: { from: number; to: number; unit: number }[];
}

export type Value =
  | { k: "bool"; v: boolean }
  | { k: "int"; v: number }
  | { k: "none" }
  | { k: "enum"; v: string }
  | { k: "variant"; v: string; fields: { name: string; value: Value }[] }
  | { k: "actor"; v: string; actor: string }
  | { k: "tuple"; items: Value[] }
  | { k: "record"; fields: { name: string; value: Value }[] }
  | { k: "set"; items: Value[] }
  | { k: "list"; items: Value[] }
  | { k: "map"; entries: [Value, Value][] };
