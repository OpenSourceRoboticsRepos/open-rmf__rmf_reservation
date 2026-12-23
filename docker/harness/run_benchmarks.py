#!/usr/bin/env python3
"""Run the timing benchmarks of the paper and compare the medians with it.

Paper values: Fig. 4 from the raw data that the authors committed (running_log.txt
at 26ef6ab); the others are medians read from the figures.
"""
import argparse
import collections
import csv
import pathlib
import statistics
import subprocess
import sys

PAPER = {
    ("fig4", "sat_first"): {10: 2.57e-3, 20: 23.3e-3, 30: 78.4e-3, 40: 209e-3},
    ("fig1", "sat_heuristic"): {3: 1.8e-4, 4: 5e-4, 5: 1.3e-3, 6: 8.5e-3, 7: 0.17, 8: 6.7},
    ("fig1", "greedy"): {3: 7.5e-5, 4: 1.9e-4, 5: 3e-4, 6: 5.2e-4, 7: 9.5e-4, 8: 1.15e-3},
    ("naive", "naive_repo"): {3: 2.2e-4, 4: 1.5e-2, 5: 0.8},
    ("fig6", "sat_heuristic"): {4: 8.5e-4, 9: 1.15e-3},
    ("fig6", "greedy"): {4: 0.02, 5: 0.16, 6: 0.28, 7: 0.65, 8: 1.05, 9: 1.9},
    ("fig7", "sat_heuristic"): {4: 5.2e-4, 15: 2.2e-3},
    ("fig7", "greedy"): {4: 1.8e-3, 6: 0.015, 8: 0.11, 10: 0.38, 12: 0.95, 15: 1.3},
    ("fig8", "discrete"): {2: 0.74, 3: 1.3, 4: 1.9, 5: 2.5, 6: 3.4, 7: 4.2},
    ("fig8", "continuous"): {2: 3.1e-3, 3: 3.1e-3, 4: 3.2e-3, 5: 3.2e-3, 6: 3.4e-3, 7: 3.6e-3},
}
SIZES = {
    "fig4": (10, 20, 30, 40),
    "fig1": (3, 4, 5, 6, 7, 8),
    "naive": (3, 4, 5),
    "fig8": (2, 3, 4, 5, 6, 7),
    "fig8min": (2, 7),
    "fig6": (4, 5, 6, 7, 8, 9),
    "fig7": tuple(range(4, 16)),
}


def medians(path):
    times = collections.defaultdict(list)
    statuses = collections.defaultdict(collections.Counter)
    with open(path, newline="") as file:
        for figure, x, _, method, seconds, status in csv.reader(file):
            key = figure, method, int(x)
            times[key].append(float(seconds))
            statuses[key][status.split(" ")[0]] += 1
    return times, statuses


def criteria(times):
    def m(figure, method, x):
        return statistics.median(times[figure, method, x])

    def near(figure, method, factor):
        ratios = [m(figure, method, x) / value for x, value in PAPER[figure, method].items()]
        return all(1 / factor <= r <= factor for r in ratios), f"{min(ratios):.2f}-{max(ratios):.2f}"

    ok, span = near("fig4", "sat_first", 3)
    last = m("fig4", "sat_first", 40)
    yield "C1", ok and last < 1, f"Fig. 4 ours/paper {span} (within 3x); {last:.3f} s at 40 (< 1 s)"

    ok, span = near("fig1", "sat_heuristic", 5)
    growth = m("fig1", "sat_heuristic", 8) / m("fig1", "sat_heuristic", 5)
    yield "C2", ok and growth > 100, f"Fig. 1/5 SAT ours/paper {span} (within 5x); 8 vs 5: {growth:.0f}x (> 100)"

    ratio = m("naive", "naive_repo", 5) / m("fig1", "sat_heuristic", 5)
    yield "C3", ratio > 100, f"Fig. 1 naive / heuristic at 5: {ratio:.0f}x (> 100)"

    greedy = m("fig1", "greedy", 8)
    ratio = m("fig1", "sat_heuristic", 8) / greedy
    yield "C4", greedy < 0.01 and ratio > 100, f"Fig. 5 greedy at 8: {greedy:.2g} s (< 0.01); SAT / greedy {ratio:.0f}x (> 100)"

    sat = m("fig6", "sat_heuristic", 9)
    ratio = m("fig6", "greedy", 9) / sat
    growth = m("fig6", "greedy", 9) / m("fig6", "greedy", 4)
    yield "C5", sat < 0.01 and ratio > 100 and growth > 10, f"Fig. 6 at 9 conflicts: SAT {sat:.2g} s (< 0.01), greedy / SAT {ratio:.0f}x (> 100); greedy 9 vs 4: {growth:.0f}x (> 10)"

    ratio = m("fig7", "greedy", 15) / m("fig7", "sat_heuristic", 15)
    growth = m("fig7", "greedy", 15) / m("fig7", "greedy", 4)
    slow = m("fig7", "sat_heuristic", 15) / m("fig7", "sat_heuristic", 4)
    yield "C6", ratio > 50 and growth > 50 and slow < 10, f"Fig. 7 at 15: greedy / SAT {ratio:.0f}x (> 50); 15 vs 4: greedy {growth:.0f}x (> 50), SAT {slow:.1f}x (< 10)"

    ok, span = near("fig8", "discrete", 4)
    ratio = min(m("fig8", "discrete", x) / m("fig8", "continuous", x) for x in SIZES["fig8"])
    flat = [m("fig8", "continuous", x) for x in SIZES["fig8"]]
    spread = max(flat) / min(flat)
    yield "C7", ok and ratio > 100 and spread < 2, f"Fig. 8 discrete ours/paper {span} (within 4x); discrete / continuous >= {ratio:.0f}x (> 100); continuous max/min {spread:.2f} (< 2)"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    parser.add_argument("out", type=pathlib.Path, help="CSV file, appended")
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--limit", type=float, default=10, help="seconds per solve")
    parser.add_argument("--figures", nargs="*", default=list(SIZES), choices=list(SIZES))
    parser.add_argument("--summary-only", action="store_true")
    args = parser.parse_args()

    if not args.summary_only:
        for figure in args.figures:
            for x in SIZES[figure]:
                subprocess.run([args.binary, figure, str(x), str(args.repetitions),
                                str(args.limit), str(args.out)],
                               check=True, stdout=subprocess.DEVNULL)
    times, statuses = medians(args.out)
    print(f"[bench] {'figure':8}{'x':>3} {'method':15}{'n':>4} {'median s':>10} {'min':>9} {'max':>9} {'paper':>9}  status")
    for (figure, method, x), values in sorted(times.items()):
        paper = PAPER.get((figure, method), {}).get(x)
        print(f"[bench] {figure:8}{x:>3} {method:15}{len(values):>4} {statistics.median(values):>10.3g} "
              f"{min(values):>9.2g} {max(values):>9.2g} {'-' if paper is None else format(paper, '.3g'):>9}  "
              f"{dict(statuses[figure, method, x])}")
    if not set(SIZES) - {"fig8min"} <= {key[0] for key in times}:
        print("[bench] criteria not evaluated: some figures were not run")
        return 0
    failed = 0
    for name, passed, text in criteria(times):
        failed += not passed
        print(f"[bench] {name} {'PASS' if passed else 'FAIL'} {text}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
