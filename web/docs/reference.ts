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
  "properties.md",
  "events.md",
  "messaging.md",
  "checking.md",
  "views.md",
  "real-code.md",
];

/** Where each row of a table in the references of the agent skill is explained, by
 * file and section. A new row there needs an entry here, and a section on the site. */
export const elements: Record<string, Record<string, Record<string, string>>> = {
  "skills/qedo/references/language.md": {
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
  },
  "skills/qedo/references/messaging.md": {
    Channels: {
      "(none) / `fifo`": "messaging#fifo",
      "`reorder`": "messaging#reorder",
      "`lossy`": "messaging#lossy",
      "`unfair loss`": "messaging#unfair-loss",
      "`duplicate`": "messaging#duplicate",
      "`drop when full`": "messaging#drop-when-full",
    },
    "Sending and receiving": {
      "`send Ping on net`, `send Reply(n: k) on inbox[c]`": "messaging#send",
      "`broadcast Ping on inbox`": "messaging#per",
      "`on Request(from: c, n: k) from net:`": "messaging#on",
      "`on Ping from inbox[me]:`": "messaging#per",
      "`receive Reply(n: k) from inbox[me]`": "messaging#receive",
      "`receive m from inbox[me]` then `match m:`": "messaging#receive",
      "`ignore Ping, Other`": "messaging#ignore",
    },
  },
  "skills/qedo/references/conformance.md": {
    "Step events": {
      "`step`": "real-code#step-names",
      "`actor`, `id`": "real-code#step-events",
      "`state`": "real-code#values",
      "`init`": "real-code#step-events",
      "`end`": "real-code#step-events",
      "`run`": "real-code#runs",
      "`seq`": "real-code#order",
    },
  },
  "skills/qedo/references/checking.md": {
    "The `check:` block": {
      "`N in 1..3`, `Top in {2, 3}`": "checking#sweep",
      "`int in -8..8`": "checking#int",
      "`max depth 40`": "checking#max-depth",
      "`max states 100000`": "checking#max-states",
      "`explore only where P`": "checking#explore-only-where",
      "`deadlock off` / `deadlock on`": "checking#deadlock-off",
      "`symmetry auto` / `symmetry off`": "checking#symmetry",
      "`skip orders on` / `skip orders off`": "checking#skip-orders",
      "`engine explore` / `engine simulate`": "checking#simulate",
      "`ignore x`": "checking#ignore",
      "`memory`, `strategy`": "checking#no-effect",
    },
  },
  "skills/qedo/references/properties.md": {
    "Safety (invariants and steps)": {
      "`always P`": "properties#always",
      "`never P`": "properties#never",
      "`always (x <= was x)`": "properties#was",
      "`always (last step is Pass implies …)`": "properties#last-step",
      "`always (enabled A implies …)`": "properties#enabled",
      "`P` alone": "properties#start",
      "`conserved e`": "properties#conserved",
    },
    Reachability: {
      "`possible P`": "properties#possible",
      "`always possible P`": "properties#always-possible",
    },
    "Temporal (liveness), over fair runs": {
      "`eventually P`": "properties#eventually",
      "`always eventually P`": "properties#always-eventually",
      "`eventually always P`": "properties#eventually-always",
      "`P leads to Q`": "properties#leads-to",
      "`P until Q`": "properties#until",
      "`next P`": "properties#next-step",
      "`for each x in S: F`": "properties#for-each",
    },
    "Event patterns": {
      "`A then B`": "events#then",
      "`A then immediately B`": "events#immediately",
      "`A then, without C, B`": "events#without",
    },
  },
};

/** Where each keyword of the language is explained. They are those of the lexer. */
export const keywords: Record<string, string> = {
  model: "properties#expect",
  const: "language/variables#const",
  type: "language/types#enum",
  var: "language/variables#var",
  def: "language/expressions#helpers",
  action: "language/actions#actions",
  actor: "language/actors#actors",
  channel: "messaging#channels",
  monitor: "events#monitors",
  expect: "properties#expect",
  scenario: "events#scenarios",
  view: "views#view",
  check: "checking#the-check-block",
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
  send: "messaging#send",
  broadcast: "messaging#per",
  on: "events#monitors",
  receive: "messaging#receive",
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
  was: "properties#was",
  where: "language/expressions#several-names",
  all: "language/expressions#all-some",
  some: "language/expressions#all-some",
  enabled: "properties#enabled",
  conserved: "properties#conserved",
  always: "properties#always",
  eventually: "properties#eventually",
  never: "properties#never",
  possible: "properties#possible",
  until: "properties#until",
};

/** Sections of the skill that have no table with elements to look up. */
export const lists = [
  "Operators, tightest first",
  "Helpers",
  "Actions",
  "Processes",
  "Reserved words",
  "Not supported yet",
  "Fairness (what liveness assumes)",
  "Livelock",
  "Deadlock and termination",
  "Monitors",
  "Vacuity",
  "Faults",
  "Discrete time",
  "Commands",
  "Reading results",
  "Proofs for every size",
  "A second opinion from TLC",
  "Following a simpler model",
  "Common model errors",
  "Keeping the state space small",
  "JSON and pictures",
  "Colours",
  "Shapes and extra values",
  "Groups",
  "Saved layouts",
  "Rules that change little or nothing",
  "Reading `verify` results",
  "Finding a race",
  "Generated tests",
  "One command from model to result",
  "Libraries",
  "Example",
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
  "In the parentheses",
  "Timer",
  "Line",
  "Command",
  "Exit code",
  "Part of the JSON",
  "Part",
  "Not yet",
  "Qedo",
  "You want to find…",
  "Field",
  "In the model",
  "Your code",
  "Language",
  "To…",
  "It has to…",
  "Where to",
];

/** Names for the tables with the columns Type and A value. */
export const names = `
type Flavour = vanilla | lemon
actor Kid count 2
`;

/** Models with a mistake, for the tables with the column Qedo says. */
export const mistakes = [
  `
actor Kid:
    process:
        then rest
actor Baker:
    process:
        then bake
expect "a": never Kid is at bake
`,
  `
var jar: 0..3 = 3
action Eat:
    jar -= 1
    when jar > 0
`,
  `
var jar: 0..3 = 3
actor Kid:
    process:
        let before = jar
        then eat
        jar = before
`,
  `
var jar: 0..3 = 3
action Eat:
    jar -= 1
    then rest
    jar -= 1
`,
  `
var jar: 0..3 = 3
action Eat:
    jra -= 1
`,
  `
var jar: 0..3 = 3
actor Kid count 2:
    var eaten: 0..3 = 0
expect "a": always eaten < 3
`,
  `
var jar: int = any
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 1
action A:
    send Order on post
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 1
action A:
    send Bye() on post
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 1
actor Kid:
    on Bye:
        assert true
`,
  `
type Msg = Order(n: 1..2) | Bye
channel box per Kid: Msg max 1
actor Kid:
    on Bye from box:
        assert true
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 1
action A:
    when len(post) == 0
    send Bye on post
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 2 (reorder)
expect "a": always post[0] == Bye
`,
  `
var jar: 0..3 = 3
actor Kid:
    process:
        jar -= 1
    process:
        jar -= 1
`,
  `
type Light = red | green
var light: Light = red
expect "a": always light == 3
`,
  `
type Light = red | green
var light: Light = red
var jar: 0..3 = 3
type Msg = Order | Bye
action A:
    match light:
        case Order:
            jar = 1
`,
  `
var jar: 0..3 = 3
actor Kid:
    process:
        jar -= 1
        then rest
        jar -= 1
expect "a": never Kid is at bed
`,
  `
var jar: 0..3 = 3
expect "a": always possible was jar == 3
`,
  `
var jar: 0..3 = 3
def top = jar
type T = 0..top
`,
  `
var jar: 0..3 = any
assume jar > 2
assume jar < 2
`,
  `
var jar: 0..3 = 3
check:
    max deep 3
`,
  `
var jar: 0..3 = 3
action Eat:
  jar -= 1
    jar -= 1
`,
  `
var jar: 0..3 = 3
action Eat
    jar -= 1
`,
  `
var jar: 0..3 = 3
expect "a": jar = 3
`,
  `
var jar: 0..3 = 3
var jar: 0..3 = 4
`,
  `
var jar: 0..3 = 5
`,
  `
type Msg = Order(n: 1..2) | Bye
channel post: Msg max 1
type C = red | green
actor Kid:
    on red from post:
        assert true
`,
  `
type Msg = Order | Bye
channel post: Msg max 1
actor Kid:
    defer A
    on Bye from post:
        assert true
`,
  `
var jar: 0..3 = 3
expect "a": always 0 < jar < 3
`,
];

/** A model, the first line of a log, and events that do not fit after it: together
 * they give each answer in the table of what `qedo verify` says. */
export const jar = `model "Jar"
var cookies: 0..1 = 1
actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
actor Cook:
    action bake:
        when cookies > 1
        cookies -= 1
expect "no cookie goes missing": always cookies == 1
`;
export const start = '{"qedo":{"init":true,"state":{"cookies":1}}}';
export const events = [
  '{"qedo":{"step":"take","actor":"Cat","id":1}}',
  '{"qedo":{"step":"grab","actor":"Kid","id":1}}',
  '{"qedo":{"step":"bake","actor":"Cook"}}',
  '{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cokies":0}}}',
  '{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":9}}}',
  '{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":0}}}',
  '{"qedo":{"end":true,"state":{"cookies":0}}}',
  '{"qedo":{"run":"other","init":true,"state":{"cookies":0}}}',
  '{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":0}}}\n{"qedo":{"step":"take","actor":"Kid","id":2}}',
];
