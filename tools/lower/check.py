#!/usr/bin/env python3
"""Prove every method in tools/lower/cases and compare the results.

    python3 tools/lower/check.py target/debug/lucid [language...]

The line above each method says what to expect:

    // expect: proved [text of the report]
    // expect: wrong <check>
    // expect: unsupported <reason>

A wrong method marks the line the counterexample should name with `// here`.

`// host: <type>` names the type that has the methods. A case file is checked
against the model with the same name next to it, or against cases/model.lucid.
"""

import pathlib
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

CASES = pathlib.Path(__file__).resolve().parent / "cases"
SOURCES = {".go", ".java", ".kt", ".rs", ".ts"}
EXPECT = re.compile(r"^\s*// expect: (\w+) ?(.*)$")
METHOD = re.compile(r"(\w+)\s*\(")


def cases(source):
    """Yield (host, method, kind, detail, line) for each expectation in a file."""
    lines = source.read_text().splitlines()
    host = None
    for i, line in enumerate(lines):
        found = re.match(r"^\s*// host: (\S+)", line)
        host = found[1] if found else host
        found = EXPECT.match(line)
        if not found:
            continue
        # Skip annotations and Go receivers.
        while lines[i + 1].lstrip().startswith(("@", "#[")):
            i += 1
        text = re.sub(r"^\s*func \([^)]*\)", "", lines[i + 1])
        line = None
        if found[1] == "wrong":
            marked = [n for n, text in enumerate(lines, 1) if text.endswith("// here")]
            # The mistake may be in a helper above the method.
            line = next((n for n in marked if n > i), marked[-1])
        yield host, METHOD.search(text)[1], found[1], found[2], line


def prove(lucid, source, host, method, directory):
    model = source.with_suffix(".lucid")
    if not model.exists():
        model = CASES / "model.lucid"
    text = model.read_text().replace("METHOD", method).replace("HOST", host)
    path = pathlib.Path(directory) / f"{source.parent.name}-{source.stem}-{method}.lucid"
    path.write_text(text.replace("SOURCE", str(source)))
    command = [lucid, "prove", path, "--lower", "--action", "take", "--timeout-ms", "20000"]
    run = subprocess.run(command, capture_output=True, text=True)
    # Several first runs may build the translator, which they say on stderr.
    return run.returncode, run.stderr + run.stdout


def matches(kind, detail, line, code, report):
    if kind == "proved":
        return code == 0 and "PROVED" in report and detail in report
    if kind == "wrong":
        found = re.search(r"COUNTEREXAMPLE ([\w-]+)-\d+ .*:(\d+)\Z", report.strip(), re.S)
        return code == 1 and found and found[1] == detail and int(found[2]) == line
    if kind == "unsupported":
        return code == 2 and detail in report
    return False


def main():
    lucid = pathlib.Path(sys.argv[1]).resolve()
    chosen = sys.argv[2:]
    work = [
        (source, *case)
        for source in sorted(CASES.glob("*/**/*"))
        if source.suffix in SOURCES and "node_modules" not in source.parts
        if not chosen or source.relative_to(CASES).parts[0] in chosen
        for case in cases(source)
    ]
    if not work:
        sys.exit("no cases found")
    failed = 0
    with tempfile.TemporaryDirectory() as directory:

        def check(item):
            source, host, method, *_ = item
            return prove(lucid, source, host, method, directory)

        # The first run may build the translator.
        first = check(work[0])
        with ThreadPoolExecutor() as pool:
            results = [first, *pool.map(check, work[1:])]
    for (source, _, method, kind, detail, line), (code, report) in zip(work, results):
        if not matches(kind, detail, line, code, report):
            failed += 1
            end = "\n".join(line[:300] for line in report.splitlines()[-8:])
            print(f"{source.relative_to(CASES)} {method}: expected {kind} {detail}\n{end}\n")
    print(f"{len(work) - failed} of {len(work)} cases as expected")
    sys.exit(failed > 0)


if __name__ == "__main__":
    main()
