#!/usr/bin/env python3
"""Cross-check Qedo ports of the TLA+ examples against the originals.

`examples` holds models ported from https://github.com/tlaplus/Examples. For
each one TLC checks the original specification, with the configuration (and
sometimes a small module that extends it) in the same folder. Both checkers
must find that every property holds, and the same number of distinct states.

Usage: cross_check_examples.py path/to/tla2tools.jar path/to/qedo \\
           path/to/Examples/specifications [name ...]
"""
import concurrent.futures
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "examples")

# (Qedo file, folder of the original, module, configurations). There is one
# configuration for each value that the Qedo model sweeps.
PAIRS = [
    ("asynch_interface", "SpecifyingSystems/AsynchronousInterface", "MCAsynchInterface", ["MCAsynchInterface"]),
    ("barrier", "barriers", "MCBarrier", ["MCBarrier"]),
    ("barriers", "barriers", "Barriers", ["Barriers"]),
    ("binary_search", "LoopInvariance", "MCBinarySearch", ["MCBinarySearch"]),
    ("cat", "Moving_Cat_Puzzle", "Cat", ["Cat5", "Cat6"]),
    ("chameneos", "Chameneos", "MCChameneos", ["MCChameneos"]),
    ("crdt", "FiniteMonotonic", "MCCRDT", ["MCCRDT"]),
    ("game_of_life", "GameOfLife", "GameOfLife", ["GameOfLife"]),
    ("inner_fifo", "SpecifyingSystems/FIFO", "MCInnerFIFO", ["MCInnerFIFO"]),
    ("internal_memory", "SpecifyingSystems/CachingMemory", "MCInternalMemory", ["MCInternalMemory"]),
    ("key_value_store", "KeyValueStore", "KeyValueStore", ["KeyValueStore"]),
    ("live_hour_clock", "SpecifyingSystems/Liveness", "LiveHourClock", ["LiveHourClock"]),
    ("majority", "Majority", "MCMajority", ["MCMajority"]),
    ("pcr_clean", "glowingRaccoon", "clean", ["clean"]),
    ("pcr_stages", "glowingRaccoon", "stages", ["stages"]),
    ("prisoner", "Prisoners_Single_Switch", "Prisoner", ["Prisoner_TRUE", "Prisoner_FALSE"]),
    ("reachable", "MisraReachability", "MCReachable", ["MCReachable"]),
    ("replicated_log", "FiniteMonotonic", "MCReplicatedLog", ["MCReplicatedLog"]),
    ("scheduling_allocator", "allocator", "SchedulingAllocator", ["SchedulingAllocator"]),
    ("simple_allocator", "allocator", "SimpleAllocator", ["SimpleAllocator"]),
    ("simple_concurrency", "TeachingConcurrency", "MCSimple", ["MCSimple"]),
    ("sliding_puzzle", "SlidingPuzzles", "SlidingPuzzles", ["SlidingPuzzles"]),
    ("spanning_tree", "SpanningTree", "SpanTree", ["SpanTree"]),
    ("sum_sequence", "LoopInvariance", "MCSumSequence", ["MCSumSequence"]),
    ("termination_detection", "ewd998", "AsyncTerminationDetection", ["AsyncTerminationDetection"]),
    ("transaction_commit", "transaction_commit", "TCommit", ["TCommit"]),
    ("two_phase", "transaction_commit", "MCTwoPhase", ["MCTwoPhase"]),
    ("voucher_life_cycle", "byihive", "VoucherLifeCycle", ["VoucherLifeCycle"]),
    ("write_through_cache", "SpecifyingSystems/CachingMemory", "MCWriteThroughCache", ["MCWriteThroughCache"]),
]

# Configurations that must fail, with the `possible` rule of the Qedo model
# that is reached in as many steps.
GOALS = [("sliding_puzzle", "SlidingPuzzles", "SlidingPuzzles", "SlidingPuzzles_fail", "solvable")]

# TLC reads proofs too, and these use modules of the TLA+ proof system that are
# not in its jar. Everything from this line on is proofs, so it is left out.
PROOFS = {
    "Barriers": "LEMMA Typing ==",
    "BinarySearch": "THEOREM Spec => []resultCorrect",
    "Simple": "THEOREM Correctness ==",
    "SumSequence": "LEMMA Lemma1 ==",
}
PROOF_MODULES = r",\s*(TLAPS|FiniteSetTheorems|SequencesExtTheorems|NaturalsInduction)\b|\bTLAPS\s*,"


def without_proofs(text, marker):
    if marker not in text:
        sys.exit(f"the original has changed: no line starts with {marker!r}")
    text = text[:text.index(marker)] + "\n====\n"
    text = text.replace("SequenceTheorems", "Sequences")
    return re.sub(r"^EXTENDS.*$", lambda m: re.sub(PROOF_MODULES, "", m.group()), text, count=1, flags=re.M)


def run_tlc(jar, specs, folder, module, cfg):
    with tempfile.TemporaryDirectory() as work:
        for source in (os.path.join(specs, folder), HERE):
            for name in os.listdir(source):
                stem, ext = os.path.splitext(name)
                if ext not in (".tla", ".cfg"):
                    continue
                target = os.path.join(work, name)
                if source != HERE and stem in PROOFS:
                    with open(os.path.join(source, name), encoding="utf-8") as f:
                        text = f.read()
                    if ext == ".tla":
                        text = without_proofs(text, PROOFS[stem])
                    with open(target, "w", encoding="utf-8") as f:
                        f.write(text)
                else:
                    shutil.copyfile(os.path.join(source, name), target)
        out = subprocess.run(
            # TLC unpacks its own modules there, which another run must not touch.
            ["java", f"-Djava.io.tmpdir={work}", "-XX:+UseParallelGC", "-cp", jar, "tlc2.TLC", "-deadlock",
             "-metadir", os.path.join(work, "states"), "-config", cfg + ".cfg", module + ".tla"],
            cwd=work, capture_output=True, text=True).stdout
    states = re.findall(r"([\d,]+) distinct states found", out)
    return {
        "states": int(states[-1].replace(",", "")) if states else None,
        "passed": "No error has been found" in out,
        "violated": "is violated" in out,
        "trace": len(re.findall(r"^State \d+:", out, re.M)),
        "out": out,
    }


def run_qedo(qedo, name):
    run = subprocess.run([qedo, "check", "--no-symmetry", os.path.join(HERE, name + ".qed")],
                         capture_output=True, text=True)
    states = [int(n.replace(",", "")) for n in re.findall(r"([\d,]+) reachable states", run.stdout)]
    return states, run.returncode == 0, run.stdout + run.stderr


def main():
    jar, qedo, specs = (os.path.abspath(p) for p in sys.argv[1:4])
    only = sys.argv[4:]
    pairs = [p for p in PAIRS if not only or p[0] in only]
    goals = [g for g in GOALS if not only or g[0] in only]
    failures = 0
    ported = {f[:-4] for f in os.listdir(HERE) if f.endswith(".qed")}
    unknown = set(only) - ported
    if unknown:
        sys.exit(f"there is no {', '.join(sorted(unknown))}")
    if ported != {p[0] for p in PAIRS}:
        sys.exit(f"not every model is compared: {ported ^ {p[0] for p in PAIRS}}")
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        runs = [[pool.submit(run_tlc, jar, specs, folder, module, cfg) for cfg in cfgs]
                for _, folder, module, cfgs in pairs]
        goal_runs = [pool.submit(run_tlc, jar, specs, folder, module, cfg) for _, folder, module, cfg, _ in goals]
        reports = {}
        for (name, _, _, _), tlc in zip(pairs, runs):
            states, passed, out = run_qedo(qedo, name)
            reports[name] = out
            results = [r.result() for r in tlc]
            theirs = [r["states"] for r in results]
            ok = passed and states == theirs and all(r["passed"] for r in results)
            print(f"{'ok ' if ok else 'BAD'} {name:<22} qedo {states} states, TLC {theirs}", flush=True)
            if not ok:
                failures += 1
                print(out)
                for r in results:
                    print("\n".join(r["out"].splitlines()[-40:]))
        for (name, _, _, cfg, goal), run in zip(goals, goal_runs):
            m = re.search(r'"%s" holds; it is reached in (\d+) step' % re.escape(goal), reports[name])
            steps, result = int(m.group(1)) if m else None, run.result()
            # TLC numbers the initial state as State 1.
            ok = result["violated"] and result["trace"] - 1 == steps
            print(f"{'ok ' if ok else 'BAD'} {cfg:<22} qedo trace {steps} steps, TLC trace {result['trace'] - 1} steps")
            failures += not ok
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
