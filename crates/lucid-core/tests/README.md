# lucid-core tests

| File | What it checks |
|---|---|
| `spec_examples.rs` | Every complete ```` ```lucid ```` block in `design/lucid-spec-v0.md` parses without errors. |
| `expressions.rs` | Operator precedence and every expression form, compared as S-expressions. |
| `models.rs` | `models/everything.lucid` uses every construct; its tree is pinned in `models/everything.outline`. |
| `scenarios.rs` | 26 classic models ported from other tools (below), each pinned by a golden `.outline`. |
| `errors.rs`, `edge_cases.rs` | Error messages, recovery, deep nesting, and no panics on truncated or damaged input. |
| `mutation_killers.rs` | Behaviours that mutation testing showed no other test pinned down. |

After an intended parser change, regenerate the golden outlines and review the diff:

```text
UPDATE_OUTLINES=1 cargo test -p lucid-core
```

Mutation testing: `cargo mutants -p lucid-core` (about 15 minutes on 4 cores) must report 0 missed mutants; CI runs it on the lines each pull request changes. When a mutant survives, add a test that fails under it (or delete the code if it cannot matter).

Coverage must stay at or above 95% of lines (CI runs `cargo llvm-cov -p lucid-core --fail-under-lines 95`).

## Scenario sources

| Scenario | Ported from | Main features exercised |
|---|---|---|
| `die_hard` | tlaplus/Examples `DieHard` | actions, `let`, `min`, `possible` |
| `dining_philosophers` | tlaplus/Examples, Quint `classic/distributed` | processes, `loop`, `then` with `(progress)`, `leads to`, `always possible` |
| `bakery` | tlaplus/Examples `Bakery-Boulangerie`, Quint | nested loops in processes, tuple comparison, `explore only where` |
| `peterson` | SPIN `Examples/peterson.pml` | shared flags, `assert` in a process, `leads to` |
| `two_phase_commit` | tlaplus/Examples `transaction_commit`, P `Tutorial/2_TwoPhaseCommit` | channels per actor, `broadcast`, `actor … in Set`, `done when` |
| `ewd840` | tlaplus/Examples `ewd840`, Quint | `= any` maps, parameterised actions, `(unfair)` |
| `ewd426` | tlaplus/Examples `ewd426`, Quint | self-stabilisation: `eventually always`, `always possible` |
| `missionaries` | tlaplus/Examples `MissionariesAndCannibals`, Quint `puzzles/river` | maps keyed by enum, two parameters |
| `hanoi` | tlaplus/Examples `tower_of_hanoi` | lists, list comprehensions, `append`, `last` |
| `blocking_queue` | tlaplus/Examples `BlockingQueue` | bounded lists as queues, `last step is` |
| `readers_writers` | tlaplus/Examples `ReadersWriters`, Quint | sets of actor references, `T or none` |
| `single_lane_bridge` | tlaplus/Examples `SingleLaneBridge` | conditional expressions in initial values and indexes |
| `cigarette_smokers` | tlaplus/Examples `CigaretteSmokers` | set comprehensions, `count … in` |
| `chang_roberts` | tlaplus/Examples `chang_roberts` | ring channels, `elif`, message handlers |
| `paxos` | tlaplus/Examples `Paxos`, Quint | records, `powerset`, nested quantifiers, tuple `let` |
| `lamport_mutex` | tlaplus/Examples `lamport_mutex`, Quint | logical clocks, `for` with `send` in a process |
| `raft_election` | tlaplus/Examples `raft` (election only) | `may crash, restart resetting`, `(reorder, duplicate)`, timers |
| `alternating_bit` | SPIN `Examples/abp.pml` | lossy channels, `scenario` |
| `client_server_bank` | P `Tutorial/1_ClientServer` | multi-line union types, `monitor` with `pending`, `ignore`, `was` |
| `espresso_machine` | P `Tutorial/3_EspressoMachine` | state machine in a process, `receive`, `pick … weighted` |
| `failure_detector` | P `Tutorial/4_FailureDetector` | timers, `start … for`, `expired`, crashing nodes |
| `n_queens` | tlaplus/Examples `N-Queens` | configuration search: `any`, `assume`, no actions, `engine symbolic` |
| `prisoners` | tlaplus/Examples `Prisoners`, Quint `puzzles/prisoners` | nested `if`/`elif`, `implies` |
| `tictactoe` | Quint `games/tictactoe` | nested maps, lists of tuples, `done when` |
| `coffee_can` | tlaplus/Examples `CoffeeCan` | `conserved`, `was (…)` |
| `thread_pool` | Promela `run`, P `new` | `pool` and `spawn`, `then immediately` |

The ports are faithful in spirit, not line by line. They are also model-checked: `lucid-checker/tests/golden.rs` pins each one's full report in `lucid-checker/tests/expected/`, and the models with a TLA+ mirror in `lucid-checker/tests/tlc/` have the same state counts as TLC. Checking them found twelve bugs in the first ports (overflows, deadlocks without `done when`, unsafe moves, starvation under weak fairness); the fixes are in the files, and the comments say why where it is not obvious.
