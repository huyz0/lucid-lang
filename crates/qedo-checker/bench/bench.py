#!/usr/bin/env python3
"""Times the checker on the benchmark models: wall time, peak memory, states.

Usage: python3 bench/bench.py [path/to/qedo] [extra `qedo check` flags...]
"""
import os, re, resource, subprocess, sys, time

here = os.path.dirname(os.path.abspath(__file__))
qedo = sys.argv[1] if len(sys.argv) > 1 else os.path.join(here, "../../../target/release/qedo")
extra = sys.argv[2:]
print(f"{'model':<20} {'seconds':>8} {'peak MB':>8}  result")
for name in sorted(os.listdir(os.path.join(here, "models"))):
    if not name.endswith(".qed"):
        continue
    path = os.path.join(here, "models", name)
    start = time.time()
    pid = os.fork()
    if pid == 0:
        devnull = os.open(os.devnull, os.O_WRONLY)
        out = os.open("/tmp/qedo-bench.out", os.O_WRONLY | os.O_CREAT | os.O_TRUNC)
        os.dup2(out, 1)
        os.dup2(devnull, 2)
        os.execv(qedo, [qedo, "check", *extra, path])
    _, status, usage = os.wait4(pid, 0)
    secs = time.time() - start
    text = open("/tmp/qedo-bench.out").read()
    lines = [l for l in text.splitlines() if "reachable" in l]
    print(f"{name.removesuffix('.qed'):<20} {secs:8.2f} {usage.ru_maxrss // 1024:8d}  {lines[-1] if lines else '?'}")
