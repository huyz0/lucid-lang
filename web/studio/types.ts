import type { StudioEditor } from "./editor.ts";
import type { Diagnostic } from "./diagnostics.ts";
import type { ParsedSpec } from "./machine.ts";
import type { Actor, SystemModel } from "./system-model.ts";
import type { Point } from "./position-rules.ts";
import type { Draft } from "./studio.ts";
export type {
  StudioEditor,
  Diagnostic,
  ParsedSpec,
  Actor,
  SystemModel,
  Point,
  Draft,
};
export type Icon = (name: string) => string;
export type Escape = (value: unknown) => string;
export type Modal = (title: string, body: string, submit?: () => void) => void;
export interface UI {
  $: typeof import("./studio.ts").$;
  icon: Icon;
  esc: Escape;
  modal: Modal;
  dialog: HTMLDialogElement;
  getEditor: () => StudioEditor;
  toast: (text: string) => void;
}
export interface CheckResult {
  models: Model[];
  errors?: Diagnostic[];
}
export interface BuilderState {
  views: Map<string, Board>;
  name?: string;
  owner?: string;
  flow?: boolean;
  expr?: boolean;
  system?: boolean;
  styling?: boolean;
  targetLine?: number;
  [key: `${string}Target`]: string | undefined;
}
export interface Board {
  points: Map<string, Point>;
  x: number;
  y: number;
  z: number;
  drawing?: ReturnType<typeof import("./diagram.ts").diagram>;
  signature?: string;
}
export interface FormUI extends UI {
  openExpressions: (line?: number) => void;
  apply: (text: string) => void;
  field: (label: string, id: string, value: string, attrs?: string) => string;
  buttons: (label: string, remove?: boolean) => string;
  error: (msg: string) => void;
}
export interface Forms extends FormUI {
  openFlow: (actor?: Actor) => void;
  drop: (
    label: string,
    id: string,
    choices: string[],
    current: string,
  ) => string;
  valid: (s: string) => boolean;
  unique: (base: string) => string;
  used: (s: string) => boolean;
  source: () => { doc: ParsedSpec; m: SystemModel; layout: Board };
}
export interface Value {
  v?: string | boolean | number;
  k?: string;
  fields?: { name: string; value: Value }[];
  items?: Value[];
  entries?: [Value, Value][];
}
export interface State {
  shown?: Record<string, Value>;
  globals: Record<string, Value>;
  actors: {
    copy: string;
    crashed?: boolean;
    done?: boolean;
    at?: string | null;
    vars: Record<string, Value>;
  }[];
  channels: { name: string; messages: Value[] }[];
  colour?: string;
}
export interface Trace {
  failure?: string | null;
  /** For a run that repeats forever: the step that the last one goes back to. */
  loop_start?: number | null;
  /**
   * For a deadlock: what each one waits for. For a run that repeats forever:
   * what could happen there, but nothing forces it.
   */
  waiting?: string[];
  ids?: Uint32Array;
  steps: {
    state: State;
    text: string;
    action?: string;
    unit?: number | null;
    roles?: string[];
    failed?: boolean;
    expected?: Record<string, unknown> | null;
    branch?: string | number;
  }[];
}
export interface Fields {
  globals: { name: string; type: string }[];
  actors: { copies: string[]; vars: { name: string }[] }[];
}
export interface ViewHint {
  targets: string[];
  widget: string[];
  options: Record<string, string>;
  show: string | null;
}
export interface Model extends Fields {
  name: string;
  view: ViewHint[];
  properties: { name: string; line: number }[];
  sweep: { name: string; value: Value }[];
  warnings?: Diagnostic[];
  units: { name: string }[];
  styles?: ReturnType<typeof import("./appearance.ts").styles>;
  check: {
    states: number;
    steps: number;
    all_hold: boolean;
    error?: string | null;
    incomplete: string[];
    notes: string[];
    explorer?: { initial: number; index: number };
    graph?: Graph | null;
    results: {
      name: string;
      reason: string | null;
      /** The fairness that a rule which holds relies on. */
      relies?: string;
      verdict: string;
      binding?: string;
      trace?: Trace | null;
    }[];
  };
}
export interface Graph {
  states: GraphState[];
  edges: { from: number; to: number; unit: number; count?: number }[];
  init: number[];
  tree?: ReturnType<typeof import("./hierarchy.ts").hierarchy>["tree"];
  focus?: string | null;
}
export interface GraphState extends Partial<State> {
  start?: number;
  end?: number;
  count?: number;
  id?: number;
  initial?: number;
  internal?: number;
  label?: string;
  path?: string[];
  page?: number;
  key?: string;
  bundle?: boolean;
  title?: string;
}
