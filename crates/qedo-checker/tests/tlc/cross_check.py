#!/usr/bin/env python3
"""Cross-check the Qedo checker against TLC.

Each Qedo model below has a hand-written TLA+ mirror in this folder. For every
pair this script compares the number of distinct reachable states, and for the
`_fail` configurations it checks that TLC finds a violation whose trace has the
same length as the shortest trace Qedo reports.

Usage: cross_check.py path/to/tla2tools.jar path/to/qedo
"""
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SCENARIOS = os.path.join(HERE, "..", "..", "..", "qedo-core", "tests", "scenarios")

# (TLA+ module, Qedo file, configs to run, Qedo result line that gives the trace
# length for the failing config)
PAIRS = [
    ("DieHard", "die_hard.qed", "4 gallons is reachable"),
    ("Crossing", "crossing.qed", "cars and people never move together"),
    ("Transfers", "transfers.qed", "money is conserved"),
    ("Missionaries", "missionaries.qed", "everyone can cross"),
    ("Hanoi", "hanoi.qed", "solvable"),
    ("Peterson", "peterson.qed", None),
    ("EWD426", "ewd426.qed", None),
    ("CoffeeCan", "coffee_can.qed", None),
    ("Dining", "dining_philosophers.qed", None),
    ("TicTacToe", "tictactoe.qed", None),
]


def qedo_file(name):
    local = os.path.join(HERE, name)
    return local if os.path.exists(local) else os.path.join(SCENARIOS, name)


def run_tlc(jar, module, cfg):
    with tempfile.TemporaryDirectory() as meta:
        out = subprocess.run(
            ["java", "-XX:+UseParallelGC", "-cp", jar, "tlc2.TLC", "-deadlock",
             "-metadir", meta, "-config", cfg + ".cfg", module + ".tla"],
            cwd=HERE, capture_output=True, text=True).stdout
    states = re.findall(r"(\d+) distinct states found", out)
    violated = "is violated" in out or "Temporal properties were violated" in out
    trace = len(re.findall(r"^State \d+:", out, re.M))
    return (int(states[-1]) if states else None), violated, trace, out


def run_qedo(qedo, path):
    out = subprocess.run([qedo, "check", "--no-symmetry", path], capture_output=True, text=True).stdout
    m = re.search(r"([\d,]+) reachable states", out)
    return (int(m.group(1).replace(",", "")) if m else None), out


def main():
    jar, qedo = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    failures = 0
    for module, lfile, witness in PAIRS:
        lstates, lout = run_qedo(qedo, qedo_file(lfile))
        tstates, tviolated, _, tout = run_tlc(jar, module, module)
        ok = lstates == tstates and not tviolated
        print(f"{'ok ' if ok else 'BAD'} {module:<13} qedo {lstates} states, TLC {tstates}"
              + (" (TLC found a violation)" if tviolated else ""))
        failures += not ok
        if witness is None:
            continue
        _, fviolated, ftrace, _ = run_tlc(jar, module, module + "_fail")
        m = re.search(r'"%s" (?:fails after|holds; it is reached in) (\d+) step' % re.escape(witness), lout)
        lsteps = int(m.group(1)) if m else None
        # TLC numbers the initial state as State 1.
        ok = fviolated and lsteps is not None and ftrace == lsteps + 1
        print(f"{'ok ' if ok else 'BAD'} {module + '_fail':<13} qedo trace {lsteps} steps, "
              f"TLC trace {ftrace - 1 if ftrace else None} steps")
        failures += not ok
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
