---
venue: IROS
year: 2024
repo: open-rmf__rmf_reservation
url: "https://github.com/open-rmf/rmf_reservation"
commit: 54992f4
paper: Time-Ordered Ad-hoc Resource Sharing for Independent Robotic Agents
languages: "Rust, Jupyter notebooks"
ros: none
upstream_docker: none
replication_files: "CLAUDE.md, Dockerfile, docker/run_demo.sh, docker/Cargo.lock.2024-05, docker/harness/ (replicate_timing.rs, replicate_solutions.rs, described/mod.rs, run_benchmarks.py, check_optimality.py), docker/patches/suggested_fixes.patch (not applied)"
base_image: "rust:1.80.1-slim-bookworm (with nightly-2024-08-16)"
gpu_required: "no"
data: "synthetic (the paper's own problem generators, in the repository); authors' raw timings of Fig. 4 from the git history"
demo: "timing benchmarks of Figs. 1 and 4-8 with the repository's solvers, then every solver checked against an independent exhaustive search on 900 small random problems"
run_command: "docker build -t rmf_reservation:demo . && docker run --rm rmf_reservation:demo"
result: partial
result_detail: "All trends of Figs. 1 and 4-8 reproduced; an unoptimised build is consistent with the paper's absolute times (Fig. 4 ours/paper 1.14-1.33, Fig. 8 discretised 1.05-1.20), the optimised one is 6-8x faster there. Independent check (1200 fixed-time problems, 600 with time ranges, seeds 0 and 1): SAT with heuristic optimal in all; greedy above the optimum in 375 of 1135 feasible cases; time-range solver panics in 119 and calls 19 feasible problems infeasible. The demo prints FAIL (criteria C1, C2, C7: faster than the paper's range; C8: optimality)"
fixes: "none in upstream files; nightly-2024-08-16 pinned; the authors' last Cargo.lock restored from the history (without it a 2024 nightly cannot parse new dependencies); benchmark scenarios of each figure recovered from the history of examples/benchmark.rs"
image_size: 3.6 GB
build_minutes: 7
work_minutes: 95
date: "2026-12-23"
---

## Summary

`rmf_reservations` assigns shared resources to robots with a greedy search, a SAT solver with a
heuristic clause, and a SAT encoding of start time ranges. We ran the authors' own scenarios for
Figs. 1 and 4-8 and checked every solver against an independent exhaustive search in Python.

- Every trend of the six figures is reproduced.
- The paper's absolute times are consistent with an **unoptimised** build (what `cargo run --example` gives
  without `--release`), most clearly in Figs. 4 and 8; this is an inference. The optimised build is 6-8 times
  faster than the paper there.
- SAT with the heuristic is always optimal. The greedy solver, the naive SAT search and Kuhn-Munkres
  are not always right, and the time-range solver panics or misses schedules on small random problems.
- The result is **partial**: the optimality criterion failed, and the Gazebo and robot tests of
  Sec. VI are not in the repository.

## Repository

Rust library, nightly compiler, no ROS code. `examples/benchmark.rs` and
`examples/discrete_vs_nodiscrete.rs` are the authors' benchmarks; three notebooks in `data_analysis/`
hold the plots of Figs. 1, 8 and 4. The main branch has no `Cargo.lock` and no Docker files.
Issues (7, 9-12) are feature requests and a request for the paper; none reports the problems below.
Draft PR 8 (`arjo/feat/conditional_deps`) changes the time-range code, but its
`feasibility_analysis` still learns the clause described in finding 3 (line 1617 of that branch).

## Steps

1. **Paper and stored outputs.** Figures read from the page images. The notebook plots are the ones of
   Figs. 1, 4 and 8. The raw data of Fig. 4 was committed once (`running_log.txt` at 26ef6ab).
2. **Scenarios.** `examples/benchmark.rs` changed for each figure, so each scenario comes from the history
   (the generator and its arguments; the loop ranges at fb00b35 and 4fb27b2, 6-9 and 7-15, are not those of the figures):

   | Figure | Commit | Scenario in the code | Caption of the paper |
   | --- | --- | --- | --- |
   | 1, 5 | fb00b35 | `generate_sat_devil(n, n-2)`: n requests, n-2 alternatives | "10 alternatives" (Fig. 1), "n alternatives" (Fig. 5) |
   | 4 | 54992f4 | same, n = 10..40, first solution only | "n alternatives" |
   | 6 | 4fb27b2 | 5 resources, 0-10 requests on each, x conflicts | "10 requests submitted each with 5 alternatives" |
   | 7 | f924062 | x resources, 0-x requests on each, 5 conflicts | "10 alternatives per option", axis: number of requests |
   | 8 | 54992f4 | range of 4·t hours, t = 2..7, 10 min step | axis: 20·t minutes |

3. **Criterion**, written before the first build and not changed since. Times are medians.

   - C1 Fig. 4: first solution within 3x of the paper at 10/20/30/40, and < 1 s at 40.
   - C2 Figs. 1/5: SAT with heuristic within 5x of the paper at 3..8; median(8)/median(5) > 100.
   - C3 Fig. 1: the repository's naive SAT / SAT with heuristic > 100 at 5.
   - C4 Fig. 5: greedy < 10 ms at 8; SAT / greedy > 100 at 8.
   - C5 Fig. 6: at 9 conflicts SAT < 10 ms and greedy / SAT > 100; greedy 9 vs 4 > 10.
   - C6 Fig. 7: at 15 greedy / SAT > 50; 15 vs 4: greedy > 50x, SAT < 10x.
   - C7 Fig. 8: discretised within 4x of the paper; discretised / continuous > 100; continuous max/min < 2.
   - C8 every solver agrees with an independent exhaustive search on small random problems.

4. **Build.** The crate needs nightly (`#![feature(...)]`); nightly-2024-08-16 is the day of the last
   commit. Without a lock file that compiler fails on today's dependencies: ``cpufeatures-0.3.2 ...
   feature `edition2024` is required``. The authors' last `Cargo.lock` (before 977bb81) builds
   unchanged. The nightly of 2026-12-21 (rustc 1.103.0) without a lock file fails too, in `chrono` 0.4.37
   (``cannot find derive macro `RustcEncodable` ``, from the `rustc-serialize` feature in `Cargo.toml`), so the
   repository's CI, which uses the latest nightly, is expected to fail at `cargo build` on any change.
5. **Upstream tests:** `cargo test --lib`, 16 passed.
6. **Examples as shipped**: both need an existing `running_log.txt`.
   `benchmark` wrote no line in 60 s, because its first size (10) runs the naive search, which the
   authors' data for that size skipped (27-31 ns). `discrete_vs_nodiscrete` works.
7. **First run** (optimised, 5 repetitions): C1, C2, C7 failed because we were faster than the allowed
   range. Our checker also crashed on a number format; fixed, no criterion touched.
8. **Unoptimised build** added to test whether the build explains the factor. Its times are consistent with
   the paper (below), except the greedy solver of Fig. 6 at 4 to 8 conflicts, 2 to 12 times faster than the paper.
9. **Algorithms from the text of the paper** written in `docker/harness/described/mod.rs`, to separate
   the method from its implementation.
10. Runs: optimised 100 repetitions per point, 30 s limit per solve (18.5 min); unoptimised 20
    repetitions, 60 s limit (23 min); solution check with seeds 0 and 1. Containers had 2 CPUs, on
    a shared i7-11700KF (load 6-13).

## Result

Medians in seconds. "Paper": Fig. 4 from the authors' raw data, the others read from the figures.

| Figure, method, x | Paper | Unoptimised (n=20) | Optimised (n=100) |
| --- | --- | --- | --- |
| 4, SAT first solution, 10 | 0.00257 | 0.00292 | 0.00034 |
| 4, SAT first solution, 40 | 0.209 | 0.278 | 0.0342 |
| 1/5, SAT with heuristic, 5 | 0.0013 | 0.00068 | 0.00007 |
| 1/5, SAT with heuristic, 7 | 0.17 | 0.101 | 0.0057 |
| 1/5, SAT with heuristic, 8 | 6.7 | 14 (5 of 20 at the limit) | 1.06 (4 of 100 at the limit) |
| 1, naive SAT, 5 | 0.8 | 1.05 | 0.084 |
| 5, greedy, 8 | 0.00115 | 0.00054 | 0.00011 |
| 6, greedy, 4 / 9 conflicts | 0.02 / 1.9 | 0.0048 / 2.36 | 0.00075 / 0.049 |
| 6, SAT, 9 conflicts | 0.00115 | 0.00067 | 0.00009 |
| 7, greedy, 4 / 15 | 0.0018 / 1.3 | 0.0006 / 1.39 | 0.00007 / 0.101 |
| 7, SAT, 15 | 0.0022 | 0.0013 | 0.00018 |
| 8, discretised, t = 2 / 7 | 0.74 / 4.2 | 0.886 / 4.4 | 0.123 / 0.609 |
| 8, continuous, t = 2 / 7 | 0.0031 / 0.0036 | 0.0033 / 0.0032 | 0.00035 / 0.00036 |

| Criterion | Optimised (default demo) | Unoptimised |
| --- | --- | --- |
| C1 | FAIL, ours/paper 0.13-0.16 (faster) | PASS, 1.14-1.33 |
| C2 | FAIL, 0.03-0.16 (faster) | PASS, 0.39-2.09 |
| C3 | PASS, 1201x | PASS, 1549x |
| C4 | PASS, 9255x | PASS, 25751x |
| C5 | PASS, 533x | PASS, 3528x |
| C6 | PASS, 552x | PASS, 1087x |
| C7 | FAIL, 0.13-0.17 (faster) | PASS, 1.05-1.20 |
| C8 | FAIL | not run (same code) |

Independent check, seeds 0 and 1 together (1200 fixed-time problems, half of them with one common time
slot; 600 with time ranges):

| Solver | Outcome |
| --- | --- |
| SAT with heuristic | 1135 of 1135 optimal, 65 of 65 infeasible |
| Greedy | 760 of 1135 optimal, 375 above the optimum |
| Naive SAT (up to 4 requests) | 759 of 788 optimal, 29 above the optimum |
| Kuhn-Munkres (one time slot) | 564 of 598 optimal, 34 leave a request without a resource although all fit |
| SAT with time ranges | 374 valid schedules, 87 infeasible, 1 a boundary case, **119 panics, 19 feasible problems called infeasible** |

End of the default demo:

```
[bench] C6 PASS Fig. 7 at 15: greedy / SAT 1842x (> 50); 15 vs 4: greedy 5992x (> 50), SAT 3.9x (< 10)
[bench] C7 FAIL Fig. 8 discrete ours/paper 0.13-0.16 (within 4x); discrete / continuous >= 415x (> 100); continuous max/min 1.51 (< 2)
...
[check] C8 FAIL
[demo] RESULT: FAIL (see the criteria above)
```

### Findings

1. **Greedy is not optimal in the code.** `naive_greedy_solver` returns the first conflict-free node it
   generates (`greedy_solver.rs:625` and `:636`), not the cheapest one it takes from the queue, and
   `GreedySolver` reports it as `OptimalSolution`. Without those two early returns it was optimal in all
   1135 feasible cases. Algorithm 2 written from the paper is also always optimal.
   Smallest example (resource, cost; all at the same time): request 1 (R1, 80) or (R0, 41); request 2 (R0, 51)
   or (R2, 65). The optimum is 41 + 65 = 106, the solver returns 80 + 51 = 131.
2. **The time-range solver panics** at `sat_flexible_time_model.rs:814` (`unwrap` on `None`): the SAT
   model may set order variables of alternatives that were not chosen. Example, one resource (earliest start,
   latest start, duration): (20, 85, 25); (45, 50, 40); (5, 45, 35) or (0, 35, 30).
3. **The time-range solver misses schedules.** When reservation i is too late, the learned clause bans the
   earlier ones (`for j in last_gap..i`, line 892) without i and without their order, so valid schedules
   are lost. Example: one resource, requests (earliest 15, latest 60, duration 15), (30, 40, 20) and
   (5, 85, 20); the starts 15, 30 and 50 are valid, and the solver answers "No soln". With fixes for 2 and 3
   all 600 problems are right. `time_optimality_solver` has the same code as 2 and 3.
4. **Naive SAT is not the search of the paper.** `from_hill_climber` calls `solver.assume` in a loop
   (`sat.rs:200`), and varisat documents that each call replaces the previous assumptions, so only
   the last one is active. Example (resource, cost; same time): request 1 (R4, 39) or (R5, 42); request 2
   (R1, 83), (R3, 71), (R4, 15) or (R2, 91). The optimum is 57; the search ends above it in some runs. The naive
   search as described (negate each solution) needs 4738 SAT calls at n = 8 and takes 0.045 s.
5. **The repository's heuristic search adds all earlier clauses again at each step** (`sat.rs:351`).
   Algorithm 1 with one new clause per step takes 0.0136 s at n = 8, against 1.06 s. The gain of the
   heuristic over the naive search as described is then 1.3x at n = 5 and 3.3x at n = 8, not the orders of
   magnitude of Fig. 1. That the repeated clauses cause the difference is our reading; it was not
   isolated (the two versions also differ in printing and bookkeeping).
6. **Greedy vs SAT with Algorithm 2 as written:** still slower than SAT, by 23x at 9 conflicts (Fig. 6) and
   27x at x = 15 (Fig. 7), against 533x and 552x with the repository's greedy.
7. **Fig. 1, naive SAT at 6-8:** the notebook replaces times under 1 µs (search commented out) by 10000 s,
   so the medians at 10^4 s are placeholders, not measurements. At 6 some real
   runs are visible as outliers (about 10 to 200 s).
8. **Fig. 8 axis:** the code uses 8-28 hours, not 40-140 minutes. With the ranges of the axis the
   discretised solver takes 0.0076-0.095 s unoptimised (paper: 0.74-4.2 s), so the plotted data are
   the hours; its advantage at 40 minutes is only 2.4x.
9. **Figs. 6 and 7 mix feasible and infeasible problems:** 26-34% infeasible in Fig. 6 and 9-81% in Fig. 7
   (a TODO in the generator says that it "generates rubbish occasionally").
10. **Kuhn-Munkres** gives a missing pair a cost of only max + 1 (`kuhn_munkres.rs:123`), so leaving a
    request out can be cheaper than a full assignment. The paper only names this method as background.

The fixes for 1-3 are in `docker/patches/suggested_fixes.patch`. They are not applied in the image. With them,
upstream's 16 tests pass, and the check (seeds 0 to 4: 3000 fixed-time and 1500 time-range problems) finds the greedy
solver and the time-range solver right in every case. In 36000 smaller time-range problems (2 to 4 requests) the
original solver panics in 317 and misses 1467 schedules; the patched one is right in all. The solver counts a
delayed start exactly at the latest start as too late; the checker follows that rule.

## How to reproduce

```
git clone -b osrr-replication https://github.com/OpenSourceRoboticsRepos/open-rmf__rmf_reservation.git
cd open-rmf__rmf_reservation
docker build -t rmf_reservation:demo .
docker run --rm rmf_reservation:demo                      # about 2 minutes; prints FAIL, see above
docker run --rm rmf_reservation:demo cargo test --offline --lib
# the long runs of the tables
docker run --rm rmf_reservation:demo run_benchmarks.py replicate_timing /tmp/t.csv --repetitions 100 --limit 30
docker run --rm rmf_reservation:demo run_benchmarks.py replicate_timing_dev /tmp/t.csv --repetitions 20 --limit 60
docker run --rm rmf_reservation:demo check_optimality.py replicate_solutions --problems 300 --seed 1
```

## Limitations / notes

- Not run: the Gazebo and Smorphi robot tests of Sec. VI. The ROS 2 code and the scenarios are not in this repository.
- That the authors timed an unoptimised build is inferred from the match of the times, not confirmed.
  Their machines differ (EPYC 7B12, i7-11850H).
- Solves were stopped at 30 s or 60 s; the paper has outliers up to about 650 s. Medians are not affected,
  except that the SAT median at n = 8 has few samples in the unoptimised run.
- The upstream generators use an unseeded random source, so timings and counts vary a little between runs.
  Greedy results also vary for one problem, because of hash order.
- The repository counts reservations that only touch as a conflict; the checker follows that rule.
- `time_optimality_solver` is not in the paper and was not tested.

## Reviewer note (main session, 2026-12-23)

- Result `partial` confirmed: the trends of Figs. 1 and 4 to 8 are reproduced, but the criterion on optimality fails, and the robot tests are not in the repository.
- The solution check was repeated with 900 new random problems and a separate judge (integer programs solved with SciPy/HiGHS instead of enumeration). Same picture:

  | Solver | Outcome |
  | --- | --- |
  | SAT with heuristic | optimal in 563 of 563 feasible problems |
  | Greedy | 379 of 563 optimal, 184 above the optimum |
  | Naive SAT (up to 4 requests) | 383 of 398 optimal, 15 above the optimum |
  | Kuhn-Munkres (one time slot) | 281 of 297 optimal, 16 leave a request out; 2 panics in infeasible problems |
  | SAT with time ranges | 193 schedules, 44 infeasible, 52 panics, 11 feasible problems called infeasible |

- Three of the printed counter-examples were also checked by hand (greedy 77 instead of 71; a Kuhn-Munkres case with a full assignment of cost 277; a time-range case with the starts 10, 47 and 83 on one resource that the solver calls infeasible).
- Confirmed in the source: the two early returns of the greedy solver, the `unwrap` on order variables, the learned clause without reservation i, and the documentation of varisat 0.2 ("This replaces the current set of assumed literals").
- The paper's main method, SAT with the heuristic clause for fixed start times, gave the optimum in every feasible problem of both checks.
- The patch for the greedy and time-range solvers was tested again by a second agent on 3000 fixed-time and 1500 time-range problems, and on 36000 smaller time-range problems: right in all of them. The pull request is on hold: the Open-RMF rules ask for a description written by hand, a sign-off and a signed commit.
