// The reference pages that are written for this site, and what they explain.
// test-reference.ts runs their examples and checks these lists.

/** Pages in docs/ whose every example is tested by itself. */
export const reference = [
  "language/types.md",
  "language/variables.md",
  "language/expressions.md",
  "language/functions.md",
  "language/actions.md",
  "language/actors.md",
  "language/modules.md",
];

/** Where each row of a table in the language reference of the agent skill is
 * explained. A new row there needs an entry here, and a section on the site. */
export const elements: Record<string, Record<string, string>> = {
  "Types and values": {
    "`bool`": "language/types#bool",
    "`0..10`, `-5..5`, `0..N`": "language/types#range",
    "`int`": "language/types#int",
    "`type Colour = red | green`": "language/types#enum",
    "`type Msg = Data(n: 0..3) | Ping`": "language/types#union",
    "`type Acct = { owner: Names, money: 0..9 }`": "language/types#record",
    "`type Small = 0..3`": "language/types#alias",
    "`(T, U)`": "language/types#tuple",
    "`set of T`": "language/types#set",
    "`list of T max N`": "language/types#list",
    "`map K to V`": "language/types#map",
    "`T or none`": "language/types#optional",
    "an actor name, `A`": "language/types#actor",
  },
  "Variables, constants, initial states": {
    "`const N = 3`": "language/variables#const",
    "`var x: 0..3 = 0`": "language/variables#var",
    "`var x: Colour = any`": "language/variables#any",
    "`var x: 0..3 = any of {1, 2}`": "language/variables#any-of",
    "`assume P`": "language/variables#assume",
  },
  "Statements (in an action, handler or process step)": {
    "`x = e`, `x += e`, `x -= e`, `m[k] = e`, `r.f = e`, `A[1].x = e`": "language/actions#assign",
    "`let x = e`, `let (a, b) = t`": "language/actions#let",
    "`when c`": "language/actions#when",
    "`pick v from S`": "language/actions#pick",
    "`if c:` / `elif c:` / `else:`": "language/actions#if",
    "`match e:` then `case red:`, `case Data(n: k):`, `case _:`": "language/actions#match",
    "`for x in S:`": "language/actions#for",
    "`loop:`": "language/actors#loop",
    "`then`, `then label`, `then label (progress)`": "language/actors#then",
    "`stop`": "language/actors#stop",
    '`fail "msg"`': "language/actions#fail",
    '`assert P, "msg"`': "language/actions#assert",
    "`send`, `broadcast`, `receive`, `spawn`, `start t for k`":
      "language/actions#statements-in-an-action-handler-or-process-step",
  },
  Actors: {
    "`actor Server:`": "language/actors#copies",
    "`actor P count N:`": "language/actors#copies",
    "`actor Clerk in Names:`": "language/actors#copies",
    "`actor Worker pool N:`": "language/actors#pool",
  },
  Modules: {
    "`library/quorums`": "language/modules#library",
    "`library/clocks`": "language/modules#library",
    "`library/graphs`": "language/modules#library",
  },
  "Built-ins": {
    "`len(c)`": "language/functions#len",
    "`min(a, b)`, `max(a, b)`, `min(S)`, `max(S)`": "language/functions#min-max",
    "`abs(x)`": "language/functions#abs",
    "`first(l)`, `last(l)`": "language/functions#first-last-rest",
    "`rest(l)`": "language/functions#first-last-rest",
    "`append(l, x)`": "language/functions#append",
    "`with(s, x)`, `without(s, x)`": "language/functions#with-without",
    "`keys(m)`, `values(m)`": "language/functions#keys-values",
    "`range(a, b)`": "language/functions#range",
    "`powerset(S)`": "language/functions#powerset",
    "`closure(R)`, `reachable(R, a, b)`": "language/functions#closure-reachable",
  },
};

/** Where each keyword of the language is explained, or nothing if its page is
 * still a copy of the skill. The keywords are those of the lexer. */
export const keywords: Record<string, string> = {
  model: "",
  const: "language/variables#const",
  type: "language/types#enum",
  var: "language/variables#var",
  def: "language/expressions#helpers",
  action: "language/actions#actions",
  actor: "language/actors#actors",
  channel: "",
  monitor: "",
  expect: "",
  scenario: "",
  view: "",
  check: "",
  use: "language/modules#modules",
  assume: "language/variables#assume",
  process: "language/actors#processes",
  then: "language/actors#then",
  when: "language/actions#when",
  let: "language/actions#let",
  pick: "language/actions#pick",
  from: "language/expressions#fold",
  if: "language/expressions#if-else",
  elif: "language/actions#if",
  else: "language/expressions#if-else",
  match: "language/actions#match",
  case: "language/actions#match",
  for: "language/expressions#comprehensions",
  in: "language/expressions#sets",
  loop: "language/actors#loop",
  stop: "language/actors#stop",
  fail: "language/actions#fail",
  assert: "language/actions#assert",
  send: "",
  broadcast: "",
  on: "",
  receive: "",
  spawn: "language/actors#pool",
  and: "language/expressions#logic",
  or: "language/expressions#logic",
  not: "language/expressions#logic",
  implies: "language/expressions#implies",
  mod: "language/expressions#numbers",
  true: "language/types#bool",
  false: "language/types#bool",
  none: "language/types#optional",
  any: "language/variables#any",
  of: "language/types#set",
  set: "language/types#set",
  list: "language/types#list",
  map: "language/types#map",
  is: "language/actors#places",
  as: "language/modules#modules",
  was: "",
  where: "language/expressions#several-names",
  all: "language/expressions#all-some",
  some: "language/expressions#all-some",
  enabled: "",
  conserved: "",
  always: "",
  eventually: "",
  never: "",
  possible: "",
  until: "",
};

/** Sections of the skill that have no table with elements to look up. */
export const lists = [
  "Operators, tightest first",
  "Helpers",
  "Actions",
  "Processes",
  "Reserved words",
  "Not supported yet",
];

/** The first column of tables that have only words in them, and nothing to run. */
export const words = [
  "Word",
  "You may look for",
  "I want to say…",
  "I want to…",
  "Order",
  "For",
  "Option",
  "Statement",
  "Pattern",
  "This line",
  "Inside an actor",
  "In the other file",
  "In the module",
  "Part",
  "Not yet",
];

/** Names for the tables with the columns Type and A value. */
export const names = `
type Flavour = vanilla | lemon
actor Kid count 2
`;
