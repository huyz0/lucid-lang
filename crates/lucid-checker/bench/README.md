# Comparing checker builds

Build each revision with `cargo build --locked --release -p lucid-checker`
and keep the binaries at separate paths. From the repository root on Linux, run

```sh
python3 crates/lucid-checker/bench/compare.py /path/to/base /path/to/new
python3 crates/lucid-checker/bench/compare.py /path/to/base /path/to/new --workers 20
python3 crates/lucid-checker/bench/compare.py /path/to/base /path/to/new --workers 20 --scheduler
python3 crates/lucid-checker/bench/compare.py /path/to/base /path/to/new --workers 8
python3 crates/lucid-checker/bench/compare.py /path/to/base /path/to/new --workers 1 --max-states 100000
```

The script interleaves three runs per binary and reports median wall time and
peak resident memory. It checks that stdout and exit status match on every
run. A model that finds a counterexample can legitimately exit nonzero.
Avoid time limits because they can change the explored graph between runs.

Use `--scheduler` to include total process CPU seconds and voluntary and
involuntary context switches from Linux wait4. Switch counts are scheduling
signals. They do not measure how long a thread waited for a lock.

## Contention during state expansion

The baseline for this section includes the evaluator and channel changes
below. The test machine was an x86-64 WSL guest with 20 logical processors.
Temporary builds timed each 32-state run with elapsed and thread CPU clocks.
For batches with at least four runs per worker, CPU occupancy is summed
run CPU time divided by worker count times elapsed expansion time. Finish
gap is the sum of participating workers' time from their last run to the
barrier return, divided by the same denominator. It includes scheduling
delays. These single-run measurements cannot identify hardware cache misses.

| Model | CPU occupancy, 8 → 20 | Finish gap, 20 | CPU µs per run, 8 → 20 | Reusable collections |
| --- | ---: | ---: | ---: | ---: |
| Lamport | 97.2% → 92.7% | 1.3% | 163 → 224 | 52.7% |
| Paxos | 98.5% → 94.0% | 1.3% | 919 → 1442 | 49.1% |
| Dining | 97.5% → 91.2% | 2.3% | 253 → 318 | 4.5% |
| Raft | 97.4% → 93.9% | 1.1% | 163 → 238 | 68.4% |
| Bank | 97.0% → 93.0% | 1.2% | 159 → 233 | 79.9% |
| Failure detector | 96.1% → 89.4% | 1.8% | 107 → 164 | 66.6% |

At 20 workers only 5–6% of run indices went to the same worker as in the
previous batch. Reuse stays within each run. The first state is decoded
normally. For each following state, a full byte match against a previous
slot preserves the decoded value and its allocations. Each slot encoding
is self-delimiting. Unchanged slots can move when earlier values change
length. The last column counts exact matches among top-level heap-backed
slots after the first state of each run in a separate 20-worker build.

Another temporary build timed the atomic index claim and exclusive slot
handoff, including timer overhead, in expansion passes with over 64 runs.
At 20 workers this took 267 ns per successful claim on Lamport, 118 ns
on Paxos, 104 ns on Dining and 107 ns on Raft. The shares of summed
worker elapsed time were 0.103%, 0.008%, 0.029% and 0.044%. This excludes
pool startup and barrier time. The measurements support keeping dynamic
work distribution. They do not separate cache bandwidth, frequency changes
and shared-core effects.

Doubling the run size to 64 was inconsistent. In one 20-worker trial,
Lamport went from 0.720 to 0.737 s and Raft from 3.302 to 3.183 s.
In a separate trial, comparing all slots instead of only heap-backed
slots took Dining from 1.696 to 1.663 s and Raft from 3.041 to 2.980 s.
The retained version checks all slots and keeps 32 states per run.

### End-to-end results

Median of four alternating release runs per build, default limits. Output
and exit status matched on every comparison. The host became heavily
loaded during Bank, Failure Detector and Tic-tac-toe. The 20-worker Failure
Detector baseline varied from 1.237 to 3.691 s.

| Model | 8 workers, s | Peak MiB | 20 workers, s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Raft | 4.934 → 4.626 | 849.5 → 849.7 | 3.146 → 2.982 | 891.0 → 890.2 |
| Dining | 1.994 → 1.948 | 607.5 → 607.6 | 1.734 → 1.686 | 640.1 → 639.0 |
| Lamport | 1.013 → 0.846 | 264.2 → 263.6 | 0.693 → 0.603 | 293.4 → 293.5 |
| Paxos | 0.765 → 0.728 | 83.6 → 83.6 | 0.502 → 0.483 | 93.8 → 94.0 |
| Bank | 2.078 → 2.302 | 449.8 → 449.4 | 1.462 → 1.358 | 521.5 → 512.1 |
| Failure detector | 1.712 → 1.406 | 369.1 → 369.4 | 3.179 → 2.822 | 410.8 → 408.9 |
| Tic-tac-toe | 0.097 → 0.105 | 15.6 → 15.6 | 0.109 → 0.105 | 15.6 → 15.6 |

At 20 workers median process CPU seconds fell from 41.19 to 38.26 on
Raft, 10.59 to 10.56 on Dining, 9.54 to 7.92 on Lamport and 8.10 to
7.78 on Paxos. Lamport gained more at eight workers, so the 8-to-20
speedup changed from 1.46× to 1.40×. Dining changed from 1.15× to 1.16×.
Full builder checkpoints taken before finalization with a shared model
token matched the previous eight-worker binary byte for byte on all seven
models at both worker counts.

Repeats under varying host load gave the following wall seconds. Bank
at eight workers improved from 1.938 to 1.856 (five runs), Raft from
5.697 to 5.283 (four runs). Peak RSS fell by 1.0 and 2.2 MiB respectively.
Failure Detector gave 1.810 → 1.855 at eight workers and 1.613 → 1.345
at 20 (three runs each). Tic-tac-toe gave 0.087 → 0.089 and 0.076 → 0.082
(six runs each). Paxos at 20 gave 0.760 → 0.817 (five runs, individual
times 0.660–1.616 s). The direction of these smaller changes is uncertain.
Across the main suite and repeats the largest median RSS increase was
0.27 MiB.

## Lamport, Paxos and state expansion

Ten interleaved runs at eight workers compared the previous two versions.
Lamport's small slowdown repeated (1.030 → 1.045 s). Paxos varied in the
other direction (0.795 → 0.787 s). The table below uses the version with
the Dining and worker changes as its baseline. The candidate adds the
evaluator, loop, assignment and channel changes. The release builds used
an isolated WSL x86-64 source snapshot and default limits. Report bytes
and exit status matched on every run. Medians use five samples for Lamport
and Paxos, three for the other models.

| Model | 8 workers, s | Peak MiB | 20 workers, s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Lamport | 1.038 → 0.980 | 263.9 → 263.5 | 0.704 → 0.670 | 294.2 → 293.3 |
| Paxos | 0.774 → 0.724 | 83.5 → 83.3 | 0.506 → 0.479 | 93.8 → 93.4 |
| Raft | 4.295 → 4.144 | 850.8 → 850.6 | 3.120 → 3.057 | 892.2 → 893.2 |
| Dining | 2.041 → 1.977 | 607.4 → 603.4 | 1.788 → 1.722 | 634.5 → 639.1 |
| Bank | 1.724 → 1.752 | 449.8 → 449.8 | 1.284 → 1.298 | 520.7 → 518.0 |
| Failure detector | 1.306 → 1.261 | 369.6 → 370.6 | 0.985 → 0.971 | 411.1 → 411.0 |
| Tic-tac-toe | 0.065 → 0.063 | 15.6 → 15.6 | 0.051 → 0.049 | 15.6 → 15.6 |

Both worker counts got faster on Lamport and Paxos. Their 8-to-20 speedups
changed little (1.47× → 1.46× and 1.53× → 1.51× respectively). At 20,
median CPU seconds fell from 10.01 to 9.23 for Lamport and 8.70 to 8.13 for
Paxos. In a separately timed evaluator prototype, expansion accounted for
522 of 703 ms of Lamport BFS and 486 of 536 ms of Paxos BFS at 20 workers.

### Experiments

- Let constraint locals grow on demand. Avoid initializing 64 values for
  every check. This change alone took Lamport from 0.715 to 0.700 s at 20
  workers in a separate trial.
- Borrow folded constant collections, copy only the selected field from a
  local record, and iterate domains without a temporary vector of references.
  Reuse the loop list when uniquely owned, preserving the order of remaining
  values across forks and process checkpoints.
- Format assignment paths only on error. Iterate channel slots and distinct
  delivery positions without allocating index vectors. Recycle a receive
  frame when its pattern fails.
- A 32,768-state batch cap saved about 6 MiB on Raft at 20 workers but
  increased voluntary switches from 24,630 to 28,393. The trial had heavy
  scheduling interference, including individual Raft times above 8 s.
  Keep the prior batch size. In that comparison the uncapped candidate
  measured 636.3 vs 636.9 MiB for Dining and 890.8 vs 892.7 MiB for Raft.
  The eight-worker Failure Detector repeat measured 369.3 MiB for both.
  Bank repeated at 1.837 → 1.832 s at eight workers.

In a final five-run 20-worker repeat, Bank measured 1.336 → 1.284 s
(515.2 → 513.1 MiB), Dining 1.835 → 1.777 s (640.1 → 640.5 MiB) and
Raft 3.250 → 3.355 s (893.4 → 888.5 MiB). Raft CPU seconds fell from
43.33 to 41.87 while involuntary switches rose from 35,435 to 48,970.
Raft wall time at 20 workers remains inconclusive. Temporary builds
serialized the builder before finalization with a shared model token.
All seven models at both worker counts matched the eight-worker baseline
checkpoint byte for byte.

## Dining and worker dispatch

The baseline here includes the parallel numbering and assembly changes
below. WSL x86-64 release builds ran in alternating order with default limits.
Values are medians of four runs for Dining and Raft and three for other
models. All exit statuses and reports matched. Switches are voluntary
process context switches from `wait4`, an indirect measure of waiting.

| Model | Workers | Seconds | Peak MiB | Switches |
| --- | ---: | ---: | ---: | ---: |
| Dining | 8 | 2.241 → 2.057 | 667.1 → 605.3 | 4992 → 3742 |
| Dining | 20 | 2.006 → 1.771 | 703.0 → 638.3 | 12471 → 8840 |
| Raft | 8 | 4.367 → 4.309 | 852.3 → 849.3 | 21780 → 19574 |
| Raft | 20 | 3.224 → 3.122 | 896.0 → 892.8 | 28489 → 24672 |
| Bank | 8 | 1.776 → 1.746 | 467.6 → 451.1 | 11933 → 8491 |
| Bank | 20 | 1.344 → 1.274 | 538.7 → 518.0 | 19259 → 14653 |
| Lamport | 8 | 1.043 → 1.056 | 265.6 → 263.6 | 6747 → 4376 |
| Lamport | 20 | 0.730 → 0.714 | 293.6 → 294.0 | 10551 → 7339 |
| Failure detector | 8 | 1.330 → 1.302 | 371.9 → 368.9 | 12378 → 11277 |
| Failure detector | 20 | 1.025 → 0.979 | 416.8 → 409.9 | 18956 → 16636 |
| Paxos | 8 | 0.783 → 0.796 | 84.8 → 83.6 | 1792 → 1585 |
| Paxos | 20 | 0.516 → 0.509 | 96.1 → 93.9 | 4506 → 3482 |
| Tic-tac-toe | 8 | 0.065 → 0.066 | 15.6 → 15.6 | 271 → 279 |
| Tic-tac-toe | 20 | 0.050 → 0.051 | 15.6 → 15.6 | 742 → 776 |

Lamport's 0.45 MiB increase at 20 workers did not persist. A ten-run repeat
gave 294.3 → 293.3 MiB and 0.723 → 0.710 s. At eight workers Lamport and
Paxos each took an extra 13 ms in the suite.

### Isolating the costs

At eight workers, Dining had 51 parallel edge passes averaging 50,410
edges each. Raft had 229 averaging 89,911. Give edge preparation one job
per 16,384 edges, keeping smaller passes on the coordinator. For provisional
IDs, allow one job per 24,576 candidates rounded up, capped at four.
The coordinator can still append bytes concurrently. Expansion and initial
shard lookup retain the full pool.

In a separate three-way trial, just changing those budgets reduced Dining's
voluntary switches from 4916 to 3927 at eight workers and 12339 to 8723 at
20. Times were 2.333 → 2.286 s and 1.973 → 1.970 s. A prototype splitting
edges into static contiguous chunks with caller participation took 2.323
and 1.936 s. The small differences didn't justify a second dispatch path.

The larger improvement came from work after BFS. The full Tarjan search
now uses dense product IDs directly, avoiding two product-sized arrays.
Only restricted fairness searches need an inverse map. Skip allocations
for acyclic singletons, mark membership only after acceptance succeeds,
and reuse the membership buffer for counterexamples. The earlier Dining
slowdown cannot be attributed entirely to scheduling.

Before compacting successor records, repeat runs showed roughly 2 MiB
more peak RSS for Lamport at 20 workers and 1 MiB more for Failure Detector
at eight. Each unresolved transition now needs 24 bytes instead of 40 on
64-bit targets. The previous encoding end gives the next start. Consuming
IDs in edge order also lets the checker patch targets, record parents and
deduplicate edges together. The table above includes this change.

## Parallel numbering and graph assembly

These WSL x86-64 release builds share the same source snapshot, including
the earlier Bank and worker changes. Each pair shows the baseline immediately
before this experiment → the version with bounded parallel ID fixups and
in-place edge preparation. Results are medians of three interleaved runs per
build with default limits. All reports and exit codes matched.

| Model | 8 workers, s | Peak MiB | 20 workers, s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Bank | 1.931 → 2.094 | 474.3 → 468.4 | 1.450 → 1.427 | 545.2 → 542.9 |
| Dining | 2.178 → 2.237 | 673.4 → 670.6 | 2.058 → 2.033 | 706.3 → 704.8 |
| Failure detector | 1.568 → 1.364 | 379.6 → 371.2 | 1.240 → 1.037 | 448.5 → 415.8 |
| Lamport | 1.107 → 1.063 | 267.2 → 264.9 | 0.791 → 0.759 | 295.9 → 293.6 |
| Paxos | 0.787 → 0.775 | 94.3 → 85.2 | 0.538 → 0.521 | 107.3 → 96.3 |
| Raft | 4.914 → 4.690 | 854.1 → 851.6 | 3.653 → 3.364 | 904.3 → 896.4 |
| Tic-tac-toe | 0.064 → 0.064 | 15.3 → 15.3 | 0.051 → 0.051 | 15.3 → 15.3 |

At eight workers a separate six-run repeat gave Bank 1.806 → 1.787 s
(478.6 → 473.9 MiB) and Dining 2.240 → 2.302 s (677.3 → 667.2 MiB).
Dining's 2.8% slowdown persisted. Its median CPU time rose from 10.44 to
10.82 s and voluntary switches from 2,618 to 4,854. Bank varied between
runs. Treat small timing differences cautiously on this shared host.

### Where time went

Separate instrumented runs summed elapsed milliseconds around each BFS
batch. Numbering includes gathering candidates and shard lookup. Assembly
includes edge preparation and ordered property checks. These are individual
samples and exclude work after exploration.

| Model | Workers | Expansion, ms | Numbering, ms | Assembly, ms |
| --- | ---: | ---: | ---: | ---: |
| Raft | 8 | 3552 → 3397 | 573 → 509 | 463 → 291 |
| Raft | 20 | 2056 → 2016 | 643 → 489 | 522 → 310 |
| Bank | 8 | 1359 → 1385 | 175 → 167 | 94 → 100 |
| Bank | 20 | 825 → 797 | 194 → 185 | 106 → 108 |
| Dining | 8 | 777 → 802 | 77 → 74 | 68 → 67 |

In the original 20-worker Raft sample above, serial ID assignment and
state append took 191 ms and table fixups took 68 ms in large batches.
The new code ranks first occurrences with a bitmap and prefix counts.
Workers translate provisional IDs while the coordinator appends state
bytes in discovery order. Limiting fixups to one job per 8,192 candidates
(rounded up, at most eight jobs) reduces dispatch for short passes.
Expansion and shard lookup still have access to the full pool.

Workers resolve and deduplicate edges in their existing buffers for batches
with at least 64 runs of up to 32 states and at most 64 units. The coordinator
appends the results in BFS order. Runs needing event interning or step
witnesses use ordered processing, as do batches near the state limit.

For an independent ordering check, temporary builds serialized the entire
builder with a common model token immediately before finalization. For all
seven models, both new worker counts matched the old eight-worker checkpoint
byte for byte, including state bytes, parent links, event IDs and edge order.
The in-tree bit-flip test compares serial and parallel searches at four limits.

## Bank investigation

The earlier Bank result of 1.679 → 1.889 seconds did not repeat. In that
run CPU time barely moved (17.870 → 17.946 seconds), while involuntary
switches rose from 20,100 to 29,279. Scheduling is a plausible contributor.
The counters do not establish causation.

Six release builds ran in rotating order on WSL with 20 workers, six times
each. Every run matched the exit status and report. Each variant below
changes one aspect of the SIMD build. The mutex variant isolates the
handoff, and the copy variant stages edges before appending them.

| Bank build | Median seconds | Peak MiB |
| --- | ---: | ---: |
| Previous persistent pool | 1.406 | 555.9 |
| SIMD and worker changes | 1.398 | 549.5 |
| Ordinary slice equality | 1.404 | 544.7 |
| Per-slot mutex handoff | 1.407 | 553.3 |
| Temporary edge copy | 1.393 | 546.0 |
| Separate shard result buffers | 1.376 | 556.7 |

The largest median change from toggling one optimization was 1.6%.
Reintroducing separate shard buffers also raised peak memory. The checker
keeps the shared buffer.

### Monitor and watch changes

Bank monitors now skip incompatible event kinds before preparing locals,
and reuse the existing thread-local buffers for frames and tentative writes.
A blocked handler preserves prior changes. Completed watch results use
boxed slices, saving one capacity word per expansion and successor. A
separate channel iteration experiment showed no clear benefit and was dropped.

The following comparison uses four interleaved runs per build at 20 workers.
Each pair shows the SIMD build above → monitor and watch changes. Raft uses
its normal five-million-state cutoff. Compare within this run, since
machine load varied across experiments.

| Model | Wall seconds | CPU seconds | Peak MiB |
| --- | ---: | ---: | ---: |
| bank3 | 1.506 → 1.442 | 17.518 → 16.489 | 545.7 → 541.3 |
| raft3 | 3.766 → 3.611 | 43.083 → 42.165 | 907.1 → 902.5 |

Under QEMU with the Neoverse N2 CPU model, both Linux ARM64 builds matched
the native report and exit code using `--workers 20 --max-states 100000`.
Bank reached 100,008 states and Raft reached 100,000. All 79 ARM64 library
tests and the monitor bindings case passed. Emulation checks correctness,
and the table above contains only native x86-64 measurements.

## Portable SIMD and worker changes

The checker compares 16–64 byte encoded state views in 16-byte windows after
a hash tag matches. Shorter and longer views use ordinary slice equality.
All windows stay inside the slice, including unaligned and overlapping
windows. Hashing and checkpoint encoding are unchanged. An experimental
AVX2 hash lost to scalar multiplication on longer inputs on the i5-13600KF.

Release assembly from Rust 1.100.1 showed NEON XOR and OR on
`aarch64-apple-darwin` and `aarch64-unknown-linux-gnu`, and SSE2 on
`x86_64-apple-darwin` and `x86_64-unknown-linux-gnu`. This uses compiler
vectorization with default target features, so code generation can vary
with compiler versions. No CPU-specific build flags are required.

To reproduce on a Mac or Linux ARM64 host, run the following from the root.
Inspect the emitted `.s` file under the Cargo target directory for
`equal_view` and its callers. Compare throughput on the native host.

```sh
cargo test --locked --release -p lucid-checker --lib
cargo rustc --locked --release -p lucid-checker --lib -- --emit=asm
```

All 79 library tests passed under QEMU Linux ARM64 (musl). The comparison,
collision and batch tests also passed with Cortex-A53, Neoverse N1, N2 and
V1 CPU models. Mac builds were cross-compiled only. No native cloud or Mac
timings were collected.

Workers now use an atomic handoff for exclusive slot references. They write
in place, eliminating per-slot mutexes and the extra result vector. The
shards share one reusable record buffer, and exhaustive exploration appends
edges directly to the graph. An unsafe queue prototype and recursive work
splitting showed no consistent advantage and were discarded.

| Model | 20 workers seconds | Peak MiB |
| --- | ---: | ---: |
| bank3 | 1.679 → 1.889 | 565.4 → 547.2 |
| dining6 | 2.098 → 2.125 | 709.9 → 714.1 |
| failure_detector3 | 1.282 → 1.299 | 448.1 → 443.6 |
| lamport4 | 0.789 → 0.764 | 297.5 → 296.5 |
| paxos | 0.628 → 0.614 | 108.8 → 108.6 |
| raft3 | 4.259 → 3.715 | 909.3 → 904.3 |
| tictactoe | 0.059 → 0.061 | 13.6 → 13.6 |

These WSL medians compare the previous persistent pool against the combined
changes. Scheduling varied, particularly on Bank and Raft. Reports and exit
codes agreed. The results do not isolate SIMD speedup or show a consistent
reduction in context switches.

## Persistent worker pool (earlier measurement)

The baseline here is the optimized checker immediately before adding the pool.
Both binaries ran on WSL with the normal model limits. Each pair shows
pre-pool → pooled. The 20- and 8-worker comparisons ran separately.

| Model | 20 workers seconds | 20 workers MiB | 8 workers seconds | 8 workers MiB |
| --- | ---: | ---: | ---: | ---: |
| bank3 | 1.570 → 1.535 | 621.6 → 561.8 | 2.046 → 1.968 | 497.9 → 475.2 |
| dining6 | 2.032 → 2.013 | 737.7 → 714.7 | 2.400 → 2.444 | 682.1 → 682.9 |
| failure_detector3 | 1.575 → 1.379 | 544.9 → 450.0 | 1.728 → 1.753 | 403.9 → 379.6 |
| lamport4 | 0.808 → 0.758 | 328.0 → 297.4 | 1.326 → 1.261 | 272.4 → 266.5 |
| paxos | 0.548 → 0.541 | 118.1 → 109.1 | 0.888 → 0.871 | 102.1 → 94.6 |
| raft3 | 3.739 → 3.619 | 1000.5 → 902.5 | 5.339 → 5.104 | 885.9 → 857.2 |
| tictactoe | 0.054 → 0.055 | 14.2 → 14.2 | 0.069 → 0.065 | 14.5 → 14.5 |

The sum of model medians fell from 10.326 to 9.900 seconds at 20 workers
and from 13.796 to 13.466 seconds at 8 workers. The corresponding speedup
from 8 to 20 workers rose from 1.34× to 1.36×. Treat the scaling difference
as tentative given variable load and three samples per binary.

Two small increases did not repeat in separate checks. At eight workers,
six more dining runs per binary measured 693.1 → 683.5 MiB. Ten more
tic-tac-toe runs at 20 workers measured 489 → 484 ms under much heavier
load. These checks are excluded from the table.

The native checker starts a private Rayon Core pool on the first parallel
batch and reuses it for state expansion and shard insertion until exhaustive
exploration ends. Workers claim runs by atomic index and reuse step buffers.
The coordinator reserves space for unresolved successors, assigns numbers
in BFS order and fixes up provisional IDs without another parallel phase.
Merges of at most 4,096 candidates stay serial. Single-worker and WebAssembly
paths do not start a pool. Simulation and post-search checks are unchanged.

The first experiment using parallel iterators ran slower on all seven models.
A shared queue reduced context switches, but workers contended for the queue.
The table measures the final scheduling and buffer changes together.

## Follow-up measurements before pooling

Release builds on WSL, baseline `bcdfbe9` → pre-pool checker. Both runs use
the models' normal limits. Default parallelism was 20 workers. Machine load
varied during the comparisons. Compare within columns and treat the timing
differences as local observations.

| Model | Default seconds | Default MiB | 8 workers seconds | 8 workers MiB |
| --- | ---: | ---: | ---: | ---: |
| bank3 | 2.152 → 2.684 | 884.3 → 614.2 | 3.004 → 2.477 | 760.8 → 488.0 |
| dining6 | 2.732 → 2.562 | 863.5 → 746.2 | 2.964 → 2.661 | 810.0 → 687.6 |
| failure_detector3 | 3.066 → 1.541 | 769.3 → 555.8 | 1.959 → 1.910 | 494.5 → 403.1 |
| lamport4 | 1.044 → 1.340 | 371.2 → 331.8 | 1.332 → 1.313 | 287.7 → 273.1 |
| paxos | 0.764 → 0.675 | 177.6 → 118.6 | 1.048 → 0.985 | 164.3 → 102.8 |
| raft3 | 4.946 → 5.464 | 1326.1 → 1001.2 | 6.304 → 5.941 | 1021.2 → 882.3 |
| tictactoe | 0.099 → 0.070 | 14.3 → 14.3 | 0.086 → 0.074 | 14.2 → 14.2 |

### What changed after the first spike

- Lamport retained 49 MiB of encoded bytes, 31 MiB of successors and 8 MiB
  of expansion records in the worker pool even as the queue drained. Halving
  the batch limit to 2,048 states per worker reduced its median peak from
  389 to 331 MiB with scheduling held at one run per task. Workers also
  discard encoded bytes as soon as they recognize a stored state.
- Tic-tac-toe's widest batch had 48 runs of 32 states each. Grouping four
  runs per task gave at most 12 tasks for 20 workers. Scheduling one run at
  a time cut the median from 87 to 63 ms in isolation. Single-variable
  quantifiers and comprehensions now iterate directly over collections.
- Temporal checks switch from sparse maps to indexed arrays for automaton
  nodes reaching at least a quarter of the graph. Fairness checks reuse a
  buffer and avoid sorting repeated states before computing unions and
  intersections.

The memory improvement held at both worker counts. Bank, Lamport and Raft
ran slower at default parallelism in the final comparison. Smaller batches
increase the number of thread launches. A useful next experiment is to
measure thread startup separately on an idle machine before changing defaults.

## First spike (historical)

Baseline `bcdfbe9`, release builds on WSL with 20 available CPUs. Each pair
shows baseline → candidate. The default run uses each model's normal limits,
including the five-million-state cutoff for Raft. The single-worker run caps
each model at 100,000 states, so compare within each column only.

| Model | Default seconds | Default MiB | One worker seconds | One worker MiB |
| --- | ---: | ---: | ---: | ---: |
| bank3 | 1.748 → 1.633 | 856.8 → 723.3 | 0.512 → 0.494 | 29.4 → 29.9 |
| dining6 | 2.040 → 2.045 | 864.9 → 752.1 | 1.066 → 1.044 | 62.6 → 63.8 |
| failure_detector3 | 1.629 → 1.406 | 772.3 → 692.1 | 0.270 → 0.251 | 25.3 → 24.3 |
| lamport4 | 0.793 → 0.789 | 355.7 → 388.6 | 0.678 → 0.652 | 28.5 → 29.6 |
| paxos | 0.698 → 0.693 | 174.3 → 140.4 | 2.692 → 2.662 | 40.5 → 42.0 |
| raft3 | 4.107 → 3.637 | 1303.3 → 1134.9 | 0.544 → 0.507 | 25.9 → 24.1 |
| tictactoe | 0.066 → 0.080 | 14.5 → 14.5 | 0.259 → 0.286 | 14.1 → 14.1 |

The candidate reuses expansion buffers, keeps unseen event payloads separately,
and resolves previously stored successors before parallel insertion. It reads
state-only temporal conditions from packed bits and skips reverse edges from
already satisfied states in `always possible`.

Lamport4 used more memory and tic-tac-toe took longer in this initial run.
