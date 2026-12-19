# Proposal 04: Marble as Characters and Letters

> **Style:** actors and message passing (in the family of P, Erlang and the actor model).
> **One-line pitch:** a Marble model is a small play. *Characters* live in their own houses, keep their own memories, and can only influence each other by *posting letters*. The checker is a nosy director who tries every possible order the post office could deliver those letters in, looking for a story where something goes wrong.

---

## 1. Philosophy

Most concurrency bugs come down to one fact: **two things happen in an order you didn't expect.** TLA+ captures this precisely, but it asks the learner to think in global state, primed variables and temporal logic before they have built any intuition. A teenager already understands a different picture perfectly well:

* People have their own thoughts that nobody else can see.
* To change someone else's mind you send them a message.
* Messages take time, and they can arrive in a surprising order.
* You can't know what someone is thinking *right now*, only what they told you a while ago.

That picture **is** distributed systems. The actor style just makes it official.

Design principles:

1. **No shared variables.** A character's memory is private. The only way to affect anyone else is `send`. This removes a whole class of confusion: every interaction is visible as an envelope you can draw.
2. **One letter at a time.** A character opens one letter, reacts to it completely, and only then opens the next. Inside one reaction nothing can interrupt you, so beginners can read a handler like an ordinary recipe.
3. **The post office is the villain.** All the nondeterminism lives in *which* letter gets delivered next (and optionally whether letters get lost or duplicated). Students learn to blame the right thing.
4. **Plain English keywords.** `character`, `letter`, `when … arrives`, `send … to …`, `reply`, `wait for`, `never`, `always`, `eventually`. No symbols a teen would have to look up.
5. **Every answer is a story.** When the checker finds a bug, it plays back a sequence diagram with envelopes flying between characters, and narrates it in numbered sentences.
6. **Small worlds.** All numbers have ranges and all casts are finite, so the checker can try *every* possibility. We tell the learner this honestly: "Marble checked all 4,812 ways this could play out."

---

## 2. The language

### 2.1 Building blocks at a glance

| Concept | Keyword | Teen explanation |
|---|---|---|
| Model | `model "Name"` | The title of your play |
| Message type | `letter Name(field: type, …)` | A kind of envelope and what's written inside |
| Actor type | `character Name(params):` | A kind of person in your play |
| Private variable | `name: type = start` | Something this character remembers |
| Mood (state) | `mood Name:` | What the character is currently doing; changes which letters they react to |
| Handler | `when Letter arrives:` | What to do when you open this envelope |
| Spontaneous action | `idea "label":` | Something a character can decide to do on their own, at any time |
| Send | `send Letter(…) to someone` | Post an envelope |
| Reply | `reply Letter(…)` | Post an envelope back to whoever sent the one you're holding |
| Blocking ask | `wait for Letter` | Pause this recipe until that envelope comes back |
| Choice | `either: … or: …`, `pick x from …` | "Could go either way, try both" |
| Instances | `cast:` | Who is actually on stage |
| Postal rules | `post office:` | How reliable the mail is |
| Properties | `never`, `always`, `eventually`, `after … eventually …` | Things that must or must not happen |

### 2.2 Types

Kept deliberately tiny:

* `0..10`: a whole number in a range (the range is required; it is what makes checking finite)
* `yes/no`: a boolean (`yes`, `no`)
* `one of {red, yellow, green}`: a set of named words (an enum)
* A character type name, e.g. `Fork`: "a reference to some fork"
* `list of T (up to N)`, `set of T`: bounded collections

Going out of range is itself a bug the checker reports ("Bank.balance tried to become -60 but it must stay in 0..200"). That turns a type error into a teaching moment.

### 2.3 Semantics in one paragraph

The world state is: every character's memory and mood, plus every letter currently sitting in the post office. One **step** is either (a) the post office delivers one deliverable letter to its recipient, who runs the matching `when` handler start to finish, or (b) some character has an `idea` whose condition is true and acts on it. Steps never overlap. The checker explores every possible sequence of steps (breadth-first, so the stories it finds are as short as possible). A letter whose recipient has no handler for it in the current mood **stays in the mailbox** (deferred) until the recipient is in a mood that handles it. That's P's "defer", made the default because it is what a real person with a pile of post does.

**Delivery order.** By default the post office is *polite*: letters from the same sender to the same recipient arrive in the order they were sent (like TCP), but letters from different senders can arrive in any interleaving. The `post office:` block can relax this:

```marble
post office:
    letters can arrive in any order   # no per-sender ordering
    letters can get lost               # any letter may vanish
    letters can be delivered twice     # duplicates
```

Each of these just adds more possible steps. Nothing else in the language changes.

### 2.4 `wait for`: the friendly ask

Pure actor code gets messy fast because every request/response needs a separate mood. Marble lets you write it straight-line:

```marble
send PleaseGive to left
wait for Granted from left
```

The compiler splits the handler at `wait for` into two moods (a hidden "waiting at line 12" mood plus a continuation). While waiting, other letters are deferred. The visualizer shows the character with a little hourglass and a dotted line to who they are waiting on. That makes **deadlock literally visible** as a ring of hourglasses.

### 2.5 Properties

Properties are written in the same plain words and can look at anything: memories, moods and letters in flight.

```marble
rule "never overdrawn":
    never Bank.balance < 0

rule "money is conserved":
    always Bank.balance + cash handed out + amount in letters Deposit == 100

rule "every hungry philosopher eventually eats":
    for each p in Philosopher:
        after p is hungry, eventually p is eating

check: no deadlock        # on by default: "everyone stuck waiting while letters can't be delivered"
check: no stuck letters   # optional: a letter sits forever with nobody able to read it
```

Built-in helpers for writing rules:

* `X is moodname`, `X.memory`
* `count of Philosopher where is eating`
* `letters Deposit in flight`, `amount in letters Deposit` (sum of a field over in-flight letters)
* `mailbox of X is empty`

Under the hood: `never P` and `always P` are invariants; `eventually P` and `after P, eventually Q` are liveness properties checked with **weak fairness per character** (any character that keeps being able to act eventually gets a turn, and any letter that stays deliverable eventually gets delivered). Fairness is on by default because it matches intuition ("the post office doesn't just ignore one person forever"); `fairness: off` is available for advanced users.

---

## 3. Worked examples

### 3.1 Traffic light: the crossing race

A controller wants the car light to go red and the walk sign to show WALK. It sends both letters at once. Looks fine. It isn't.

```marble
model "Pedestrian crossing"

letter TurnRed
letter IAmRed
letter ShowWalk
letter ButtonPressed

character CarLight:
    color: one of {green, yellow, red} = green

    when TurnRed arrives:
        color = yellow
        color = red        # (we'll animate both, but it's one atomic step)

character WalkSign:
    sign: one of {dont_walk, walk} = dont_walk

    when ShowWalk arrives:
        sign = walk

character Controller:
    when ButtonPressed arrives:
        send TurnRed to the CarLight
        send ShowWalk to the WalkSign      # BUG: doesn't wait for the car light

character Pedestrian:
    pressed: yes/no = no

    idea "press the button" if not pressed:
        pressed = yes
        send ButtonPressed to the Controller

cast:
    a CarLight, a WalkSign, a Controller, a Pedestrian

rule "cars and people never both have the go-ahead":
    never CarLight.color is green and WalkSign.sign is walk
```

`the CarLight` works when the cast has exactly one CarLight. With more than one, the compiler asks you to name which one.

**What the checker shows (4 steps):**

```
1. Pedestrian had an idea: "press the button".  ✉ ButtonPressed → Controller
2. Controller opened ButtonPressed.             ✉ TurnRed → CarLight, ✉ ShowWalk → WalkSign
3. WalkSign opened ShowWalk. sign: dont_walk → walk
   ✗ Rule broken: "cars and people never both have the go-ahead"
     CarLight.color is green  (TurnRed is still in the post!)
     WalkSign.sign is walk
```

The visual: two envelopes leave the Controller at the same moment; the one to the WalkSign lands first; the CarLight is still glowing green with an unopened envelope above its head. The lesson ("sending isn't the same as it happening") lands without a single formula.

**The fix** uses `wait for`:

```marble
character Controller:
    when ButtonPressed arrives:
        send TurnRed to the CarLight
        wait for IAmRed from the CarLight
        send ShowWalk to the WalkSign

character CarLight:
    color: one of {green, yellow, red} = green
    when TurnRed arrives:
        color = red
        reply IAmRed
```

Marble now reports: *"All 9 possible stories checked. No rule broken. No deadlock."*

### 3.2 Bank transfer: check-then-act race

Two ATMs serve the same account. Each one asks the bank for the balance, checks it, then tells the bank the new balance.

```marble
model "Two ATMs, one account"

letter WhatsMyBalance
letter YourBalance(amount: 0..100)
letter SetBalance(amount: 0..100)
letter Done

character Bank:
    balance: 0..100 = 100

    when WhatsMyBalance arrives:
        reply YourBalance(balance)

    when SetBalance(amount) arrives:
        balance = amount
        reply Done

character ATM(want: 0..100):
    cash_given: 0..100 = 0
    mood ready:
        idea "customer asks for cash":
            send WhatsMyBalance to the Bank
            wait for YourBalance(b) from the Bank
            if b >= want:
                send SetBalance(b - want) to the Bank
                wait for Done from the Bank
                cash_given = want
            become finished
    mood finished:
        # nothing more to do

cast:
    atm1 = ATM(want: 80)
    atm2 = ATM(want: 80)
    a Bank

rule "the bank never hands out money it doesn't have":
    always Bank.balance + atm1.cash_given + atm2.cash_given == 100
```

**Counterexample (7 steps):** both ATMs ask, both hear "100", both send `SetBalance(20)`, both hand out 80. Balance 20 + 160 given = 180 ≠ 100. The visualizer highlights the two `YourBalance(100)` envelopes in the same colour and labels them *"stale news"*: by the time ATM 2 acted on it, it was no longer true.

**The fix** moves the decision to where the data lives:

```marble
letter Withdraw(amount: 0..100)
letter Approved
letter Declined

character Bank:
    balance: 0..100 = 100
    when Withdraw(amount) arrives:
        if balance >= amount:
            balance = balance - amount
            reply Approved
        else:
            reply Declined
```

This is the single most important lesson in distributed systems ("don't decide on stale data; ask the owner to decide atomically"), and the actor style makes it fall out naturally because the Bank's handler *is* the atomic unit.

A nice extension for older students: turn on `letters can be delivered twice` and watch the Withdraw get applied twice, then fix it with a request id, which introduces idempotency.

### 3.3 Dining philosophers: deadlock as a ring of hourglasses

Forks are characters too. That's the point: a fork is a resource that answers requests.

```marble
model "Dining philosophers"

letter PickUp
letter Granted
letter PutDown

character Fork:
    mood free:
        when PickUp arrives:
            reply Granted
            become taken
    mood taken:
        when PutDown arrives:
            become free
        # PickUp letters wait in the mailbox while taken (deferred by default)

character Philosopher(left: Fork, right: Fork):
    mood thinking:
        idea "get hungry":
            become hungry
    mood hungry:
        idea "reach for forks":
            send PickUp to left
            wait for Granted from left
            send PickUp to right
            wait for Granted from right
            become eating
    mood eating:
        idea "finish eating":
            send PutDown to left
            send PutDown to right
            become thinking

cast:
    forks = 3 Fork
    for i in 1..3:
        Philosopher(left: forks[i], right: forks.after(i))   # .after wraps around

rule "neighbours never eat at the same time":
    never two Philosopher next to each other are eating

rule "everyone who gets hungry eventually eats":
    for each p in Philosopher:
        after p is hungry, eventually p is eating
```

**Result:** `Deadlock found after 9 steps.` The diagram draws the three philosophers round a table, each holding the fork on their left, each with an hourglass pointing at the fork on their right, and three `PickUp` envelopes stuck in the mailboxes of taken forks. The ring is drawn in red. No explanation needed.

**Fixes the student can try and re-check:**

* *Odd one out:* the last philosopher picks up the right fork first (change one line in `cast`, swapping `left`/`right` for i = 3). Checker: all good.
* *A waiter:* add a `Waiter` character who hands out at most 2 "seat tickets". Checker: all good, and the liveness rule passes thanks to fairness.

---

## 4. How the checker shows counterexamples

The browser app has three linked panes, all driven by the same trace.

1. **Story view (default).** A *sequence diagram as a comic strip.* Each character is a vertical lane with an avatar showing their mood (emoji or colour) and their memory as little sticky notes. Each step animates an envelope sliding from sender lane to recipient lane. Unopened letters hover over the recipient's lane as a stack. `wait for` shows an hourglass and a dotted arrow. The breaking step flashes red, and the exact values the rule complained about are circled.
2. **Narration.** Numbered plain-English sentences generated from the trace (as in the examples above). Clicking a sentence jumps the diagram to that step. This is the accessibility path and also what gets pasted into a homework answer.
3. **What-if scrubber.** At any step the student can see *other letters that could have been delivered instead* (greyed-out envelopes) and click one to branch the story. This turns the state space from an abstract idea into something you can poke. Branching re-runs the checker from that state in the background.

Extra views for when a learner is ready:

* **Map of all stories:** the state graph, with states collapsed by mood combination (for example "thinking / hungry / eating" tuples), coloured by how many bad stories pass through them. Hidden behind a toggle so it never overwhelms anyone.
* **Deadlock ring:** whenever a deadlock is reported, a "who's waiting on whom" graph is drawn and any cycle is highlighted.
* **Liveness lasso:** for an `eventually` failure, the trace is shown as a prefix plus a looping segment, with the loop drawn as a literal loop arrow labelled "this can repeat forever, and p never eats".

---

## 5. Implementation sketch (Rust + WASM)

```
marble/
  crates/
    marble-syntax/   lexer (logos) + parser (chumsky), indentation-aware; error recovery
                     with friendly messages (ariadne-style spans)
    marble-ir/       name resolution, range/type checking, desugaring:
                       - `wait for` → hidden moods + continuation handlers
                       - `the X` → unique instance lookup
                       - rules → compiled predicate bytecode
    marble-check/    explicit-state model checker
    marble-trace/    trace → narration + layout data (pure data, no rendering)
    marble-wasm/     wasm-bindgen API: compile(src), check(opts) → stream of progress
                     events, step(state, choice) for the what-if scrubber
  web/               TypeScript + SVG renderer (Svelte or Solid), Monaco/CodeMirror editor
```

**State representation.** A state is a compact byte vector: for each actor, `[mood_id, memory slots…]`, followed by the post office. The post office is stored canonically: per (sender, recipient) channel a FIFO queue when ordering is on, or a sorted multiset when off. Letters are interned as `(type_id, field values)`. States are hashed with a 64- or 128-bit hash into a `hashbrown` set; full states are kept in an arena with parent pointers so traces can be rebuilt.

**Exploration.** Breadth-first search by default (shortest counterexamples, which matter enormously for teaching). Successors are produced by enumerating (a) every deliverable head letter per channel and (b) every enabled `idea`, then running the handler as a small interpreter over the IR. `either` and `pick` fork the successor.

**Why actors are kind to the checker.** Handlers of *different* characters touch disjoint memory, so the model has a lot of built-in independence:

* **Partial-order reduction** is natural and cheap: two deliveries to different recipients commute unless one sends to the other. We can use a simple persistent-set/sleep-set POR keyed on recipients, which often shrinks the state space by 10× or more on the examples above.
* **Symmetry reduction:** characters of the same type with identical parameters (the two ATMs, the philosophers up to rotation) can be canonicalised by sorting. Declared with `cast: 3 Philosopher (interchangeable)` or inferred when safe.

**Properties.** Invariants are checked on every new state. Deadlock means: no step is enabled and at least one character is in a `wait for` mood or has non-empty undeliverable mail. Liveness (`eventually`, `after … eventually`) uses a Büchi product with an on-the-fly nested DFS, or an SCC pass (Tarjan) over the explored graph for small models, with per-character weak fairness encoded as acceptance conditions.

**Browser.** The checker runs in a Web Worker so the UI stays responsive, and streams progress ("12,400 stories explored…"). A memory cap (default 256 MB) stops gracefully with "Marble checked 2.1 million states and found nothing wrong so far, but couldn't finish. Try making numbers smaller." Same crates also build a native CLI (`marble check model.mbl`) for CI and larger models.

**Milestones.**
1. Parser + IR + BFS invariants + text narration (CLI). The three examples above become the test suite.
2. WASM + story view.
3. `wait for` desugaring, deadlock ring, what-if scrubber.
4. Liveness + fairness, POR, symmetry.
5. Post office faults, map of all stories.

---

## 6. Strengths and weaknesses vs TLA+

### Strengths

* **Mental model a teen already has.** Characters, letters, moods. No primed variables, no `UNCHANGED`, no `[][Next]_vars`.
* **Bugs are pictures.** Envelopes crossing in flight *are* the race condition. A deadlock *is* a ring of hourglasses. TLA+ traces are lists of variable dumps.
* **Matches real systems.** Microservices, chat apps, multiplayer games, IoT devices and blockchains are all message-passing. What students learn transfers directly (this is why P is used at AWS and Microsoft).
* **Locality.** Each handler can be read on its own; there is no "global Next" to hold in your head. Errors are reported against a specific character and line.
* **Free performance wins.** Actor independence gives partial-order and symmetry reduction almost for free, so models stay checkable in the browser.
* **Fault injection is one line.** Lossy or duplicating networks are a setting, not a rewrite.

### Weaknesses

* **Shared-memory problems feel indirect.** Classic mutex/lock algorithms (Peterson's, bakery) need you to model memory cells as characters. It works, but it's less direct than TLA+'s global variables. *Mitigation:* offer a built-in `Box` character type ("a shared whiteboard") that answers Read/Write letters, plus maybe an escape hatch shared `world` block for advanced users.
* **Less abstract.** TLA+ shines at describing *what* a system must achieve at a high level and refining it. Marble actors push you toward *how*, i.e. a specific protocol. Refinement checking ("this protocol implements that spec") is out of scope for v1.
* **Atomic handlers can hide bugs.** A handler runs all at once, which is sometimes unrealistically strong. Learners must split handlers (or use `wait for`) to expose finer interleavings. We should teach this explicitly and maybe add a `pause` statement that marks an explicit interleaving point.
* **State explosion from mailboxes.** In-flight letters multiply states quickly; unbounded sending needs a mailbox bound (`mailbox holds up to 3`) and the checker must report when the bound was hit.
* **Temporal logic is limited.** Only `always`, `never`, `eventually`, `after … eventually`. Fine for teens, insufficient for experts. Possible later extension: a "pro mode" with LTL formulas.
* **`wait for` is magic.** Its desugaring into hidden moods is great for writing but can surprise when deferred letters pile up. The visualizer has to show the hidden mood clearly.

### Summary table

| | TLA+ | Marble (actors) |
|---|---|---|
| Core idea | Global state + next-state relation | Characters + letters + post office |
| Concurrency source | Any enabled action | Letter delivery order + ideas |
| Syntax | Math (∧, ∨, ′, □, ◇) | English keywords, indentation |
| Counterexample | Variable dump per state | Animated sequence diagram + narration |
| Shared memory | Native | Modelled as a character |
| Network faults | Hand-written | One-line post office settings |
| Abstraction/refinement | Excellent | Not in v1 |
| Learning curve | Weeks | An afternoon |

---

## 7. Going further: features to match and beat the existing tools

The core above is deliberately small. These additions keep the same plain-English feel but close every gap against the serious tools (TLA+/TLC, PlusCal, Quint, Apalache, Alloy, P, Promela/SPIN, Stateright, FizzBee). Each one is a keyword or a setting, never a new notation.

### 7.1 Watchers (spec monitors, from P)

A `watcher` is an invisible character that sees **every letter sent** but can't send anything. It checks properties about history, which plain state invariants can't express.

```marble
watcher NoDoubleSpend:
    approved_total: 0..200 = 0
    sees Approved(amount) from Bank:
        approved_total = approved_total + amount
    rule: always approved_total <= 100
```

Watchers can also have moods and be `hot` (must eventually leave this mood), which is how P expresses liveness and is easier for teens than temporal formulas.

### 7.2 Crashes, restarts and timers

```marble
post office:
    characters can crash (up to 1)     # any character may stop mid-story
character Server:
    keeps log: list of 0..9 (up to 4)  # `keeps` survives a crash; normal memory is wiped
    on restart:
        become recovering
    timer heartbeat:                   # an abstract timer: can fire whenever it is set
        send Ping to the Monitor
        set heartbeat
```

Crash/restart and timeouts are what make real protocols (Raft, Paxos, leader election) checkable. TLA+ and SPIN make you hand-code them; here they're settings.

### 7.3 Handshake letters (synchronous channels, from SPIN)

`hand Letter to X` delivers immediately and only when X is ready to take it (rendezvous). Useful for hardware-ish and CSP-style models.

### 7.4 Ask for an example, not just a bug (from Alloy)

```marble
show me a story where Bank.balance is 0 and atm1.cash_given is 80
```

The checker searches for a *witness* and plays it. Students use this to sanity-check models ("can the good thing even happen?"), which catches vacuous models, the most common beginner mistake in every formal tool.

### 7.5 Scripted stories as tests (from Quint `run`)

```marble
story "a single customer gets cash":
    atm1 has idea "customer asks for cash"
    deliver everything
    expect atm1.cash_given is 80
```

Stories run in CI as regression tests and double as tutorials.

### 7.6 "Behaves like" (refinement and linearizability, from TLA+ and Stateright)

```marble
simple model Account:
    balance: 0..100 = 100
    action withdraw(n): if balance >= n: balance = balance - n

check: Bank behaves like Account
    mapping: Account.balance = Bank.balance
```

Every story of the detailed protocol must look like a story of the simple one. For key-value and register-style models, `check: linearizable against Register` uses a Wing-Gong-style history checker, as Stateright does.

### 7.7 Chance and speed (from FizzBee and PRISM)

```marble
either (90%): send Ack to sender
or (10%):     nothing      # the packet was dropped
```

With percentages, the checker can also answer `how likely is eventually Bank.balance is 0?` and `on average, how many steps until everyone has eaten?` by solving the Markov chain over the same state graph. Without percentages, `either` stays ordinary nondeterminism.

### 7.8 Many engines behind one button

| Engine | When it's used | Inspired by |
|---|---|---|
| Exhaustive BFS (default) | Small worlds, shortest bug stories | TLC, SPIN |
| Random simulation + swarm | Huge worlds, "try 100,000 random stories" | TLC `-simulate`, SPIN swarm, Quint |
| Bitstate / disk spill | Medium-large worlds, native CLI | SPIN, TLC |
| Bounded symbolic (SMT via z3/bitwuzla) | Big number ranges, "check the first 20 steps" | Apalache |
| Inductive invariant check | Prove a rule for all sizes in one step | Apalache, TLAPS-lite |
| Systematic random testing of real code | Check Rust code that uses the same actors | P's PChecker, Stateright |

The learner never chooses unless they want to: Marble picks BFS, falls back to simulation when memory runs out, and says what it did.

### 7.9 Tooling

* **Coverage report:** which handlers, ideas and branches never ran in any story (like TLC coverage). Dead code in a model usually means a bug in the model.
* **Play mode:** step the model by hand, choosing which letter to deliver (a REPL, like Quint's, but clickable).
* **Language server:** errors, hover types, go-to-definition, rename, formatter, for VS Code and the in-browser editor.
* **Share links:** model + trace encoded in a URL, so a teacher can send "look at step 7".
* **Exports:** traces as ITF JSON (Quint/Apalache format), models to TLA+ for experts, diagrams to SVG/PNG/Mermaid.
* **Trace checking real systems:** `marble replay app.log` checks a log from a real program against the model (like P's PObserve). This is the bridge from classroom to industry.

---

## 8. Feature comparison

✓ = built in, ~ = possible but awkward or partial, ✗ = not available. "Marble" columns describe this proposal: v1 is milestones 1 to 4, later is everything in section 7.

| Feature | TLA+/TLC | PlusCal | Quint | Apalache | Alloy 6 | P | SPIN | Stateright | FizzBee | **Marble v1** | **Marble later** |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Readable by a beginner | ✗ | ~ | ~ | ✗ | ~ | ~ | ✗ | ✗ | ✓ | **✓** | **✓** |
| Static types | ✗ | ✗ | ✓ | ✓ | ✓ | ✓ | ~ | ✓ | ✗ | **✓** | **✓** |
| Message passing built in | ✗ | ~ | ✗ | ✗ | ✗ | ✓ | ✓ | ✓ | ~ | **✓** | **✓** |
| Lossy / duplicate / reordering network as a setting | ✗ | ✗ | ✗ | ✗ | ✗ | ~ | ~ | ✓ | ~ | **✓** | **✓** |
| Crash / restart / timers built in | ✗ | ✗ | ✗ | ✗ | ✗ | ~ | ✗ | ~ | ✓ | ~ | **✓** |
| Invariants | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | **✓** | **✓** |
| Deadlock detection | ✓ | ✓ | ~ | ~ | ~ | ✓ | ✓ | ~ | ✓ | **✓** | **✓** |
| Liveness with fairness | ✓ | ✓ | ~ | ~ | ✓ | ✓ | ✓ | ✓ | ✓ | **✓** | **✓** |
| Full LTL / temporal operators | ✓ | ✓ | ✓ | ~ | ✓ | ✗ | ✓ | ~ | ~ | ✗ | ~ (pro mode) |
| History monitors | ~ | ~ | ✗ | ✗ | ✗ | ✓ | ✓ (never claims) | ✗ | ✗ | ✗ | **✓** |
| Refinement checking | ✓ | ✓ | ~ | ✓ | ~ | ✗ | ✗ | ✗ | ✓ | ✗ | **✓** |
| Linearizability checker | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | ✗ | ✗ | **✓** |
| Witness / example finding | ~ | ~ | ✓ | ✓ | ✓ | ✗ | ~ | ~ | ~ | **✓** | **✓** |
| Scripted scenario tests | ✗ | ✗ | ✓ | ~ | ✓ | ✓ | ✗ | ✓ | ✗ | **✓** | **✓** |
| Explicit-state exhaustive | ✓ | ✓ | ✓ (via TLC) | ✗ | ✗ | ~ | ✓ | ✓ | ✓ | **✓** | **✓** |
| Symbolic / SMT engine | ✗ | ✗ | ✓ (via Apalache) | ✓ | ✓ (SAT) | ✗ | ✗ | ✗ | ✗ | ✗ | **✓** |
| Random simulation | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ | ✓ | ✓ | ✓ | **✓** | **✓** |
| Partial-order reduction | ✗ | ✗ | ✗ | ✗ | ✗ | ~ | ✓ | ✗ | ✗ | **✓** | **✓** |
| Symmetry reduction | ✓ | ✓ | ✗ | ✗ | ✓ | ✗ | ~ | ✓ | ✓ | **✓** | **✓** |
| Probabilities / performance | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | ✗ | **✓** |
| Proofs (unbounded) | ✓ (TLAPS) | ✓ (TLAPS) | ✗ | ~ (inductive) | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ~ (inductive) |
| Runs fully in the browser | ✗ | ✗ | ~ | ✗ | ✗ | ✗ | ✗ | ~ (Explorer UI) | ✓ (playground) | **✓** | **✓** |
| Animated, narrated counterexamples | ✗ | ✗ | ✗ | ✗ | ~ (instance graphs) | ✗ | ~ (msc) | ~ | ~ (diagrams) | **✓** | **✓** |
| What-if branching from a trace | ✗ | ✗ | ~ (REPL) | ✗ | ~ | ✗ | ✗ | ✓ | ✗ | **✓** | **✓** |
| Coverage report | ✓ | ✓ | ✗ | ✗ | ✗ | ✓ | ✓ | ✗ | ✗ | ~ | **✓** |
| Check logs of real systems | ~ | ~ | ~ (ITF) | ✗ | ✗ | ✓ (PObserve) | ✗ | ✗ | ✗ | ✗ | **✓** |
| Language server / IDE | ✓ | ✓ | ✓ | ~ | ~ | ✓ | ~ | (Rust) | ~ | **✓** | **✓** |

**Where Marble wins:** approachability, visual and narrated traces, what-if branching, network and crash faults as one-line settings, POR plus symmetry for free from the actor structure, and everything running in a browser tab.

**Where Marble deliberately doesn't compete (yet):** machine-checked unbounded proofs (TLAPS) and Alloy-style relational structure modelling. Marble's answer to "prove it for any number of nodes" is the inductive invariant check plus exporting to TLA+ for the experts.

*Comparison based on the public docs of each tool as of late 2026; cells marked ~ deserve a second look during the synthesis step.*

---

## 9. Open questions for the final design

1. Should the final Marble be *actors only*, or should actors be one layer over a shared-state core that other proposals (e.g. a rules/state-machine style) define? My recommendation: make the **core semantics** a shared-state transition system (that's what the checker sees anyway) and let `character`/`letter` be the *friendly surface* most models use, with a plain `world` block as the escape hatch.
2. Is deferral-by-default right, or should an unhandled letter be an error (as P's "unhandled event" is)? Deferral is friendlier; an error catches more bugs. Possibly a warning with an `ignore Letter` opt-out.
3. Indentation-sensitive syntax vs `end` keywords: indentation reads better but copy-paste from chat apps breaks it. The editor could auto-fix indentation.
4. File extension: `.mbl` or `.marble`.
