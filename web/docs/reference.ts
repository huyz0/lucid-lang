// The reference pages that are written for this site, and what they explain.
// test-reference.ts runs their examples and checks these lists.

/** Pages in docs/ whose every example is tested by itself. */
export const reference = [
  "language/types.md",
  "language/variables.md",
  "language/expressions.md",
  "language/functions.md",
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
  action: "",
  actor: "",
  channel: "",
  monitor: "",
  expect: "",
  scenario: "",
  view: "",
  check: "",
  use: "",
  assume: "language/variables#assume",
  process: "",
  then: "",
  when: "",
  let: "",
  pick: "",
  from: "language/expressions#fold",
  if: "language/expressions#if-else",
  elif: "",
  else: "language/expressions#if-else",
  match: "",
  case: "",
  for: "language/expressions#comprehensions",
  in: "language/expressions#sets",
  loop: "",
  stop: "",
  fail: "",
  assert: "",
  send: "",
  broadcast: "",
  on: "",
  receive: "",
  spawn: "",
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
  is: "",
  as: "",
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
export const lists = ["Operators, tightest first", "Helpers"];

/** The first column of tables that have only words in them, and nothing to run. */
export const words = ["Word", "You may look for", "I want to say…", "I want to…", "Order", "For"];

/** Names for the tables with the columns Type and A value. */
export const names = `
type Flavour = vanilla | lemon
actor Kid count 2
`;
