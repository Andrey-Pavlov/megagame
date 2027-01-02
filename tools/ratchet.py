"""The speed ratchet: the same pieces of work may only get cheaper.

Counts the processor instructions of fixed scenes (crates/street/examples/cost.rs, crates/ships/examples/toll.rs) with Valgrind.
Unlike a stopwatch this gives the same number every time. tools/speed-best.txt holds the best result
so far. A scene that costs more than that fails; a cheaper one becomes the new best with --save.

    cargo build --release -p street --example cost
    cargo build --release -p ships --example toll
    python3 tools/ratchet.py [--save] [ships]

With a word, only the scenes that begin with it are counted; the others keep their best.
"""
import os, pathlib, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
BEST = ROOT / "tools/speed-best.txt"
# Every game has its own program with scenes.
TOOLS = [ROOT / "target/release/examples" / n for n in ("cost", "toll")]
# The same code in another folder is compiled a little differently: 2 percent was seen.
SLACK = 1.03
# A whole battle takes another course after every change, so it gets more room.
LOOSE = {"battle": 1.05}


def count(job):
    tool, name, core = job
    out = subprocess.run(["taskset", "-c", str(core), "valgrind", "--tool=callgrind", "--toggle-collect=measured_work", "--callgrind-out-file=/dev/null", str(tool), name], capture_output=True, text=True)
    m = re.search(r"Collected : (\d+)", out.stderr)
    if out.returncode or not m:
        sys.exit(f"{name} could not be measured:\n{out.stderr[-800:]}")
    return name, int(m[1]) / 1e6


def main():
    only = tuple(a for a in sys.argv[1:] if not a.startswith("--")) or ("",)
    names = [(t, n) for t in TOOLS for n in subprocess.run([str(t), "list"], capture_output=True, text=True, check=True).stdout.split() if n.startswith(only)]
    cores = sorted(os.sched_getaffinity(0))
    # The long one first. Every one has a core of its own, so none waits for another.
    names.sort(key=lambda n: "battle" not in n[1])
    with ThreadPoolExecutor(len(cores)) as pool:
        now = {}
        # Three battles count as one.
        for n, cost in pool.map(count, [(*n, cores[i % len(cores)]) for i, n in enumerate(names)]):
            n = n.rstrip("0123456789")
            now[n] = now.get(n, 0) + cost
    best = {}
    if BEST.exists():
        for l in BEST.read_text().splitlines():
            if l and not l.startswith("#"):
                n, v = l.split("=")
                best[n.strip()] = float(v)
    bad = False
    for n in sorted(now):
        old = best.get(n)
        over = old is not None and now[n] > old * LOOSE.get(n, SLACK)
        bad |= over
        print(f"{n:14} {now[n]:8.1f} million instructions" + (f", best {old:.1f} ({(now[n] / old - 1) * 100:+.1f} %)" if old else ", new") + ("  SLOWER" if over else ""))
    if "--save" in sys.argv and not bad:
        keep = best | {n: min(now[n], best.get(n, 9e9)) for n in now}
        BEST.write_text("# The best cost of every scene so far, in million instructions. Made by tools/ratchet.py --save.\n" + "".join(f"{n} = {keep[n]:.1f}\n" for n in sorted(keep)))
    if bad:
        sys.exit("SLOWER THAN THE BEST SO FAR: make it cheaper first")


main()
