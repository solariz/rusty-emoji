#!/usr/bin/env python3
"""Measures process start to the first frame sent to the compositor, and the memory (PSS).

    tools/launch.py [--first-start] <runs> <program> [arguments]

Run it inside the Plasma session. The window flashes up once per run. All runs share a temporary cache
folder, so your real one is never touched. With --first-start, the program's own part of it is removed
before every run, so the program has to make its images. The rest stays, because an empty folder would
also make Qt read all installed fonts again, which takes several 100 ms.
"""
import os, re, shutil, statistics, subprocess, sys, tempfile, time

args = sys.argv[1:]
first_start = args[:1] == ["--first-start"]
if first_start:
    args.pop(0)
runs, cmd = int(args[0]), args[1:]
attach = re.compile(rb"wl_surface[@#](\d+)\.attach\(wl_buffer")
commit = re.compile(rb"wl_surface[@#](\d+)\.commit")


def launch(cache, settle):
    """Returns the time to the first frame in ms and the PSS in MB after `settle` seconds."""
    env = dict(os.environ, WAYLAND_DEBUG="client", QT_QPA_PLATFORM="wayland", XDG_CACHE_HOME=cache)
    start = time.perf_counter()
    proc = subprocess.Popen(cmd, env=env, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL)
    filled, elapsed = set(), None
    for line in proc.stderr:
        now = time.perf_counter()
        if m := attach.search(line):
            filled.add(m[1])
        if (m := commit.search(line)) and m[1] in filled:
            elapsed = (now - start) * 1000
            break
    if elapsed is None:
        sys.exit("no frame seen")
    time.sleep(settle)
    if proc.poll() is not None:
        # It closes when it loses the focus, so do not click anything during the measurement.
        sys.exit(f"the program ended early with exit code {proc.returncode}")
    with open(f"/proc/{proc.pid}/smaps_rollup") as f:
        pss = int(re.search(r"Pss:\s+(\d+)", f.read())[1]) / 1024
    proc.kill()
    proc.wait()
    time.sleep(0.1)
    return elapsed, pss


with tempfile.TemporaryDirectory() as shared:
    launch(shared, 1)  # warms the file cache and makes the images
    times = []
    for run in range(runs):
        settle = 0.5 if run == runs - 1 else 0
        if first_start:
            shutil.rmtree(os.path.join(shared, "rusty-emoji"), ignore_errors=True)
        elapsed, pss = launch(shared, settle)
        times.append(elapsed)
print(f"median {statistics.median(times):.1f} ms, min {min(times):.1f}, max {max(times):.1f}, PSS {pss:.1f} MB")
