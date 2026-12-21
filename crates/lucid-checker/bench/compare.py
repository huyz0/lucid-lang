"""Compare two release binaries on Linux. Example: compare.py BASE NEW --workers 4"""

import os
from pathlib import Path
from statistics import median
import sys
import tempfile
import time


def measure(binary, model, flags, scheduler=False):
    with tempfile.TemporaryFile() as output:
        start = time.perf_counter()
        pid = os.posix_spawn(
            binary, [binary, "check", *flags, str(model)], os.environ,
            file_actions=[(os.POSIX_SPAWN_DUP2, output.fileno(), 1)],
        )
        _, status, usage = os.wait4(pid, 0)
        seconds = time.perf_counter() - start
        output.seek(0)
        report = output.read()
        if not os.WIFEXITED(status) or b"reachable" not in report:
            raise RuntimeError(f"{binary} failed on {model} (status {status})")
        metrics = (seconds, usage.ru_maxrss / 1024)
        if scheduler:
            metrics += (usage.ru_utime + usage.ru_stime, usage.ru_nvcsw, usage.ru_nivcsw)
        return (status, report), *metrics


def main(base, new, *flags):
    scheduler = "--scheduler" in flags
    flags = [flag for flag in flags if flag != "--scheduler"]
    print("Median of three runs, baseline -> candidate")
    headings = ["seconds", "peak RSS (MiB)"]
    if scheduler:
        headings.extend(["CPU seconds", "voluntary switches", "involuntary switches"])
    print(f"{'model':20} " + "  ".join(f"{h:>20}" for h in headings))
    for model in sorted(Path(__file__).with_name("models").glob("*.lucid")):
        samples = [[], []]
        expected = None
        for i in (0, 1, 1, 0, 0, 1):
            result, *metrics = measure((base, new)[i], model, flags, scheduler)
            if expected is not None and result != expected:
                raise RuntimeError(f"Exit status or output differs on {model}")
            expected = result
            samples[i].append(metrics)
        left, right = ([median(col) for col in zip(*runs)] for runs in samples)
        columns = [
            f"{a:8.{digits}f} -> {b:8.{digits}f}"
            for a, b, digits in zip(left, right, (3, 1, 3, 0, 0))
        ]
        print(f"{model.stem:20} " + "  ".join(columns), flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
