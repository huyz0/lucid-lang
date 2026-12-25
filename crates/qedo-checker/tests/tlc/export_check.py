#!/usr/bin/env python3
"""Exports models with `qedo export --tla` and compares what TLC and Qedo say.

For each model this compares whether something goes wrong in a step, the
verdict on every rule and on deadlocks, and the number of distinct states
where both tools count the same things.

Usage:
  export_check.py tla2tools.jar qedo model.qed...
  export_check.py tla2tools.jar qedo --random FIRST LAST [--keep DIR]

`--random` writes the models of `random_models.py` with these seeds. One in
five refines another model, or nearly does, and one uses another file. Models
where the tools disagree are kept in DIR.
"""
import collections
import concurrent.futures
import itertools
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

import random_models

LIMIT = 60
# What TLC says when a step or a rule has no value.
BROKEN = re.compile(
    r"TLC threw|[Ee]valuat|Attempted|argument of Assert|AssertionError|unexpected exception|not enumerable|Error: The .*argument")
# Mistakes of TLC itself, which happen with -continue when it reports a lot.
CRASH = re.compile(
    r"java\.lang\.ArrayIndexOutOfBounds|java\.io\.\w*Exception|java\.lang\.NullPointer|"
    r"This is probably a TLC bug")
# What Qedo says about a rule that is just not true.
ORDINARY = re.compile(r"$|from here|the pattern is complete|this step changes|no step is possible")
# What TLC says when it cannot read the module.
UNREADABLE = re.compile(
    r"\*\*\* Errors|Parsing or semantic|Lexical error|Fatal errors|Unknown operator|"
    r"Could not parse|Multiply-defined|does not (?:exist|parse)")
# Errors that are answers. Any other means that TLC did not get to one.
ANSWERS = re.compile(
    r"Error: (?:Invariant|Action property|Property|Temporal propert|The (?:invariant|property) of|"
    r"The behavior up to|The following behavior|The number of states|Deadlock reached|"
    r"This was|The error occurred|The nested|In evaluat)")


def run(command, cwd=None):
    try:
        done = subprocess.run(command, capture_output=True, text=True, timeout=LIMIT, cwd=cwd)
        return done.returncode, done.stdout, done.stderr
    except subprocess.TimeoutExpired:
        return None, "", ""


class Tlc:
    def __init__(self, jar, work):
        self.jar = os.path.abspath(jar)
        # Loading its classes takes TLC longer than most models do.
        self.archive = os.path.join(work, "tlc.jsa")

    def __call__(self, folder, module, config, *options):
        with tempfile.TemporaryDirectory(dir=folder) as own:
            path = os.path.join(own, "run.cfg")
            with open(path, "w") as f:
                f.write(config)
            shared = "SharedArchiveFile" if os.path.exists(self.archive) else "ArchiveClassesAtExit"
            code, out, err = run(
                ["java", f"-Djava.io.tmpdir={own}", f"-XX:{shared}={self.archive}",
                 "-Xshare:auto", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-Xmx1g",
                 "-cp", self.jar, "tlc2.TLC", "-workers", "1", "-metadir", own,
                 "-config", path, *options, module + ".tla"], folder)
        return None if code is None else re.sub("(?m)^Picked up .*\n", "", out + err)


def finished(out):
    """Whether TLC got to an answer."""
    if re.search("tautology|is equal to FALSE", out) or BROKEN.search(out):
        return True
    strange = [l for l in out.splitlines() if l.startswith("Error:") and not ANSWERS.match(l)]
    return not strange and re.search(r"\d+ distinct states? found", out) is not None or "by the initial state" in out


def gist(out):
    """The lines of TLC's output that say what it found."""
    keep = [l for l in out.splitlines() if re.search(r"Error|violated|conflict|Unknown|FALSE$|^Attempted|^In |^The (exc|err|fir|sec|key)|^java|: java|tautology", l)]
    return "\n".join(dict.fromkeys(l for l in keep if "behavior" not in l))[:600]


def rules_of(text):
    """The operators for each rule, by the rule's name in Qedo, and which of
    them TLC has to find violated."""
    names, goals = {}, set()
    for top, said, name in re.findall(r"^\\\* (.*)\n((?:\\\* .*\n)*)(\w+) ==", text, re.M):
        names.setdefault(top, []).append(name)
        if said.endswith("ossible if TLC finds this violated.\n"):
            goals.add(name)
    return names, goals


def body(text, name):
    return re.search(rf"^{name} ==(.*?)(?=^\S|\Z)", text, re.M | re.S)[1]


def rule_at(text, line):
    """The operator that line `line` of a module belongs to."""
    before = text.splitlines()[:int(line)]
    return next((m[1] for l in reversed(before) if (m := re.match(r"(\w+)(?:\(.*\))? ==", l))), None)


def violations(out, text):
    """The rules that TLC names as violated, and those that it stopped at."""
    found, stops = set(), set()
    where = r"(?:(\w+)|line (\d+), col \d+ to line \d+, col \d+ of module \w+)"
    for name, line, how in re.findall(
            rf"(?:Invariant|[Pp]roperty) {where} is violated( by the initial state)?", out):
        rule = name or rule_at(text, line)
        found.add(rule)
        if how:
            stops.add(rule)
    stops |= set(re.findall(r"The (?:invariant|property) of (\w+) is equal to FALSE", out))
    return found | stops, stops


def first_error(out):
    """How many states TLC needs until something goes wrong, if it says so."""
    found = []
    for part in re.split(r"(?m)^(?=Error: )", out):
        found.append((part, len(re.findall(r"(?m)^State \d+: ", part))))
    if "Evaluating invariant TypeOK failed" in out:
        # Another error came up while TLC looked for the run, and cut it short.
        return None
    counts = []
    for (part, own), (_, after) in zip(found, found[1:] + [("", 0)]):
        # The run follows as an "error" of its own.
        n = own or after
        if "Invariant TypeOK is violated" in part and n:
            # Qedo reports the step before it leads to such a state.
            counts.append(n - 1)
        elif BROKEN.search(part.splitlines()[0]) and n:
            counts.append(n)
    return min(counts, default=None)


def compare(tlc, folder, module, check, left_out):
    """Says how the tools disagree about one module, or None."""
    with open(os.path.join(folder, module + ".tla")) as f:
        text = f.read()
    with open(os.path.join(folder, module + ".cfg")) as f:
        lines = f.read().splitlines()
    names, goals = rules_of(text)
    cut = set(check["incomplete"]) - {"int"}
    if check["error"]:
        return "skip", "no initial state" if "initial" in check["error"] else check["error"]
    if check["states"] == 0:
        # TLC still reports a rule that is false whatever the state.
        return "skip", "no initial state"
    verdicts = {r["name"]: r["verdict"] for r in check["results"]}
    broken = verdicts.pop("no runtime errors") == "fails"
    # The states until something goes wrong.
    lengths = [len(r["trace"]["steps"]) for r in check["results"]
               if r["name"] == "no runtime errors" and broken and r.get("trace")]
    # A rule that has no value in some state, such as one that divides by zero.
    for r in check["results"]:
        trace = r.get("trace") or {}
        if any(l.startswith(r["name"] + ": ") for l in left_out):
            continue
        if r["name"] in verdicts and trace.get("steps") and not ORDINARY.match(trace.get("failure") or ""):
            broken = True
            lengths.append(len(trace["steps"]))
    stuck = verdicts.pop("no deadlock", "holds") == "fails"
    if "max states" in cut or "max depth" in cut or "simulation" in cut:
        return "skip", "too many states"

    base = [l for l in lines if not l.startswith(("INVARIANT", "PROPERTY"))]
    lost = [r for r in verdicts if r not in names
            and not any(l.startswith(f"{r}: ") for l in left_out)]
    if lost:
        return "error", f"the export says nothing about {lost}"
    asked = [l for l in lines if l.startswith("PROPERTY")]
    runs = [l for l in asked if re.search(r"<>|~>|\[\](?!\[)", body(text, l.split()[1]))]
    now = [l for l in lines if l.startswith(("INVARIANT", "PROPERTY")) and l not in runs]
    now += [f"INVARIANT {g}" for g in sorted(goals)]
    # TLC names only the first rule that a state breaks, and Qedo does not go
    # on from a state where something went wrong.
    now.sort(key=lambda l: l != "INVARIANT TypeOK")
    base.append("CONSTRAINT TypeOK")
    violated, ends, crashes = set(), False, 0
    free = [l for l in base if not l.startswith("CHECK_DEADLOCK")] + ["CHECK_DEADLOCK FALSE"]
    while True:
        out = tlc(folder, module, "\n".join(base + now) + "\n", "-continue")
        if out is None:
            return "skip", "TLC took too long"
        if UNREADABLE.search(out):
            return "error", f"TLC cannot read the module\n{gist(out)}"
        if "can't handle a number this big" in out:
            return "skip", "too big a number for TLC"
        crashed = CRASH.search(out)
        if not crashed and not finished(out):
            return "error", f"TLC gave no answer\n{out[-600:]}"
        # TLC stops at some even with -continue, sometimes with an error of its own.
        found, stops = violations(out, text)
        if crashed:
            # What it found so far counts, and the rest needs another try.
            stops = found
            crashes += 1
            if crashes > 9:
                return "skip", "TLC crashes"
            if not found:
                continue
        violated |= found
        # And at a deadlock.
        if "Deadlock reached" in out and not ends:
            ends, base = True, free
            continue
        if not stops and BROKEN.search(out) or "TypeOK" in violated:
            break
        # Of the rules that one state breaks, TLC names only the first.
        left = [l for l in now if l.split()[1] not in violated]
        if stops and left == now:
            return "error", f"TLC stops at something that is no rule\n{gist(out)}"
        now = left
        missing = {n for r, v in verdicts.items() if v in ("fails", "witnessed") for n in names.get(r, ())}
        missing -= violated
        if not stops and not (missing & {l.split()[1] for l in now} and found):
            break
    wrong = "TypeOK" in violated or BROKEN.search(out)
    # Qedo gives no verdict on some rules. TLC may have one, or an error.
    unknown = [r for r, v in verdicts.items() if v == "unknown"]
    if unknown and not broken:
        return "skip", "Qedo has no verdict"
    if bool(wrong) != broken:
        return "error", f"a step or rule goes wrong: Qedo {broken}, TLC {bool(wrong)}\n{gist(out)}"
    if broken:
        # TLC stops at the first error. What it found until then has to be true.
        if "TypeOK" in violated:
            # Rules about steps count the step to such a state, too.
            violated -= {l.split()[1] for l in lines if l.startswith("PROPERTY")}
        for rule, ops in names.items():
            if violated & set(ops) and verdicts.get(rule) in ("holds",):
                return "verdict", f'"{rule}" holds in Qedo, and not in TLC\n{gist(out)}'
            if ops and set(ops) <= violated & goals and verdicts.get(rule) == "fails":
                return "verdict", f'"{rule}" is not possible in Qedo, but in TLC\n{gist(out)}'
        # Both look at the nearest states first.
        length = first_error(out)
        # A rule that asks what was possible before the step, or is after it,
        # goes wrong one state away from the step that it asks about.
        beside = re.search(r"^(Was|Next)_(Can|Sends|Receives)_", text, re.M)
        if length and beside and min(abs(length - n) for n in lengths) == 1:
            length = min(lengths)
        skipped = check.get("skipped_orders")
        if length is not None and lengths and length != min(lengths) and not skipped:
            return "error", f"something goes wrong after {min(lengths)} states in Qedo, {length} in TLC\n{gist(out)}"
        return "ok", "goes wrong in both" + ("" if length else ", at a place TLC does not say")
    if ends != stuck:
        return "deadlock", f"deadlock: Qedo {stuck}\n{gist(out)}"
    # Runs that leave the explored part are cut in different ways: in TLC, a
    # fair step out of it rules the run out.
    dropped = ""
    if check["incomplete"]:
        dropped = ", rules about runs not compared" if runs else ""
        verdicts = {r: v for r, v in verdicts.items()
                    if not any(f"PROPERTY {n}" in runs for n in names.get(r, ()))}
        runs = []
    for l in runs:
        name = l.split()[1]
        # With a VIEW, TLC misses some runs that break a rule.
        whole = [c for c in free if not c.startswith("VIEW")]
        found = tlc(folder, module, "\n".join(whole + [l]) + "\n")
        if found is None:
            return "skip", "TLC took too long"
        # Of a rule that cannot fail, TLC says that it is a tautology.
        if "tautology" in found:
            continue
        # The module was read, so this is a mistake of TLC. It happens with
        # some mixes of ENABLED and LET. `First` binds its arguments, so that
        # it does not happen there.
        if "is either undefined or not an operator" in found:
            return "error" if "First(" in text else "skip", "TLC loses a variable"
        # Printing the run that breaks a rule can crash TLC.
        if CRASH.search(found):
            if "Temporal properties were violated" not in found:
                return "skip", "TLC crashes"
            violated.add(name)
            continue
        if BROKEN.search(found) and whole != free:
            return "skip", "TLC goes wrong in a state that Qedo ignores"
        if BROKEN.search(found) or UNREADABLE.search(found) or not finished(found):
            return "error", f"TLC cannot check {name}\n{gist(found)}"
        if "Temporal properties were violated" in found:
            violated.add(name)
        elif "is violated" in found:
            violated.add(name)
        elif "No error has been found" not in found:
            return "error", f"TLC says nothing about {name}\n{gist(found)}"
    for rule, verdict in verdicts.items():
        ops = set(names.get(rule, ()))
        if not ops:
            continue
        if ops <= goals:
            # Possible only if TLC reaches every one of them.
            said = "witnessed" if ops <= violated else "fails"
        else:
            said = "fails" if ops & violated else "holds"
        if said != verdict:
            return "verdict", f'"{rule}" {verdict} in Qedo, {said} in TLC\n{gist(out)}'
    # The configurations for what is possible have to say so on their own.
    for goal in sorted(goals):
        with open(os.path.join(folder, f"{module}_{goal}.cfg")) as f:
            found = tlc(folder, module, f.read())
        if found is None or CRASH.search(found):
            return "skip", "TLC took too long or crashed"
        if not finished(found):
            return "error", f"TLC gave no answer to {goal}\n{gist(found)}"
        if (goal in violations(found, text)[0]) != (goal in violated):
            return "error", f"{module}_{goal}.cfg says something else\n{gist(found)}"
    states = re.findall(r"(\d+) distinct states found", out)
    if "Record(" not in text and not cut and not check.get("skipped_orders") and int(states[-1]) != check["states"]:
        return "states", f"Qedo {check['states']} states, TLC {states[-1]}"
    note = f", {len(left_out)} rules left out" if left_out else ""
    return "ok", f"{check['states']} states{note}{dropped}"


def check(tlc, qedo, path, folder):
    """One result for each module of a model."""
    code, out, err = run([qedo, "export", "--tla", path, "--out", folder])
    name = os.path.basename(path)
    if code != 0:
        kind = "error" if code != 2 else "unsupported" if "UNSUPPORTED" in err else "invalid"
        # Only models made for it may be refused, so that no gap goes unseen.
        refused = name.startswith("refused_")
        if (kind == "unsupported") != refused and not name.startswith("random"):
            kind = "error"
        if "error: " not in err and kind == "invalid":
            kind = "error"
        return [(kind, err.strip())]
    modules = [os.path.basename(l)[:-4] for l in out.splitlines() if l.endswith(".tla")]
    # TLA+ has no words for these; everything else has to be there.
    left_out = [l.removeprefix("LEFT OUT ") for l in err.splitlines() if l.startswith("LEFT OUT ")]
    odd = [l for l in left_out if not re.search(r"TLA\+ (cannot say|has no)|TLA\+ tools cannot compare|depends on the order of values|calls too many others or itself", l)]
    if odd and not name.startswith("left_out"):
        return [("error", odd[0])]
    code, out, err = run([qedo, "check", "--json", "--no-symmetry", "--workers", "1", path])
    if code is None:
        return [("skip", "Qedo took too long")]
    models = json.loads(out)["models"]
    return [compare(tlc, folder, module, m["check"], left_out)
            for module, m in zip(modules, models, strict=True)]


def main():
    jar, qedo, *rest = sys.argv[1:]
    qedo = os.path.abspath(qedo)
    keep = None
    if "--keep" in rest:
        at = rest.index("--keep")
        keep = os.path.abspath(rest[at + 1])
        del rest[at:at + 2]
        os.makedirs(keep, exist_ok=True)
    seeds = range(int(rest[1]), int(rest[2]) + 1) if rest[0] == "--random" else None
    counts, notes, bad = collections.Counter(), collections.Counter(), 0
    with tempfile.TemporaryDirectory() as work:
        tlc = Tlc(jar, work)

        def one(job):
            folder = tempfile.mkdtemp(dir=work)
            try:
                path = job
                if seeds is not None:
                    path = os.path.join(folder, f"random{job}.qed")
                    text = random_models.model(job)
                    refines = job % 5 == 3
                    if refines:
                        # One that refines another, or almost.
                        pair = random_models.Pair(job, f"simple{job}.qed")
                        with open(os.path.join(folder, f"simple{job}.qed"), "w") as f:
                            f.write(pair.text)
                        text = pair.refined
                    with open(path, "w") as f:
                        f.write(text)
                    if job % 5 == 2:
                        # The same from another file, where all names have a dot.
                        used = f"used{job}.qed"
                        os.rename(path, os.path.join(folder, used))
                        with open(path, "w") as f:
                            f.write(f'use "{used}" as M\n')
                found = check(tlc, qedo, path, folder)
                if seeds is not None and refines:
                    # These always make sense, and every rule has a translation.
                    # Only TLC itself may give up.
                    whole = re.compile(r"ok \d+ states|skip TLC .*")
                    found = [(kind, note) if kind in BAD or whole.fullmatch(f"{kind} {note}")
                             else ("error", f"not compared: {kind}: {note}") for kind, note in found]
                if keep and any(kind in BAD for kind, _ in found):
                    shutil.copytree(folder, os.path.join(keep, os.path.basename(path)[:-4]), dirs_exist_ok=True)
                return job, found
            finally:
                shutil.rmtree(folder, ignore_errors=True)

        jobs = list(seeds) if seeds is not None else rest
        first = [one(jobs[0])]
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            for job, found in itertools.chain(first, pool.map(one, jobs[1:])):
                for kind, note in found:
                    counts[kind] += 1
                    if kind in BAD:
                        bad += 1
                        print(f"BAD {job}: {kind}: {note}\n", flush=True)
                    elif seeds is None:
                        print(f"{kind:<11} {os.path.basename(job)}: {note.splitlines()[0]}", flush=True)
                    elif kind != "ok":
                        notes[f"{kind}: {re.sub('[0-9]+', 'N', note.splitlines()[0])[:120]}"] += 1
    for note, n in notes.most_common(20):
        print(f"{n:>6} {note}")
    print(", ".join(f"{n} {kind}" for kind, n in counts.most_common()))
    # Leaving out too much would hide what goes wrong. Of the random models,
    # one in twelve makes no sense or has no state to start from.
    refused = counts["skip"] + counts["invalid"] + (counts["unsupported"] if seeds is not None else 0)
    if refused > 5 + sum(counts.values()) / 6:
        print("too many models were not compared")
        bad += 1
    sys.exit(1 if bad else 0)


BAD = ("error", "deadlock", "verdict", "states")

if __name__ == "__main__":
    main()
