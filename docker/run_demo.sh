#!/bin/bash
# Demo: timing benchmarks of Figs. 1 and 4-8, then the independent check of the
# solutions. Settings: REPETITIONS (per point), LIMIT (seconds per solve),
# BINARY (replicate_timing: optimised; replicate_timing_dev: as "cargo run" builds),
# PROBLEMS (per family of the check), OUT (folder for timing.csv).
set -u
OUT="${OUT:-$(mktemp -d)}"
status=0
python3 /opt/harness/run_benchmarks.py "${BINARY:-replicate_timing}" "$OUT/timing.csv" \
    --repetitions "${REPETITIONS:-5}" --limit "${LIMIT:-10}" || status=1
python3 /opt/harness/check_optimality.py replicate_solutions \
    --problems "${PROBLEMS:-300}" --limit "${LIMIT:-10}" || status=1
if [ "$status" -eq 0 ]; then
    echo "[demo] RESULT: PASS"
else
    echo "[demo] RESULT: FAIL (see the criteria above)"
fi
exit "$status"
