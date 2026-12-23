# CLAUDE.md

Guidance for working with this repository.

## What it is

`rmf_reservations`, a Rust library that assigns shared resources (chargers, parking spots, lifts) to
robots. Code of "Time-Ordered Ad-hoc Resource Sharing for Independent Robotic Agents" (IROS 2024,
arXiv 2408.07942). A request is a list of alternatives (resource, start time range, duration, cost);
exactly one alternative per request is awarded.

## Build and run

Needs a nightly compiler (`#![feature(btree_cursors, hasher_prefixfree_extras, test)]`).

    cargo build --release
    cargo test --lib
    touch running_log.txt    # the examples append to it and do not create it
    cargo run --release --example discrete_vs_nodiscrete

There is no `Cargo.lock` on `main`; `docker/Cargo.lock.2024-05` is the last one the authors committed.

## Architecture

- `src/lib.rs`: request types, `CostFunction`, `can_be_scheduled_after`
- `src/algorithms/greedy_solver.rs`: `ConflictTracker` (requests -> `Problem`), `naive_greedy_solver` (Algorithm 2)
- `src/algorithms/sat.rs`: fixed start times; `without_optimality_check` (first solution, Fig. 4),
  `from_hill_climber` (naive), `from_hill_climber_with_optimality_proof` (Algorithm 1), `generate_sat_devil`
- `src/algorithms/sat_flexible_time_model.rs`: start time ranges (Algorithm 3), `feasibility_analysis`
- `src/algorithms/kuhn_munkres.rs`: assignment without time
- `src/discretization`: time ranges -> fixed alternatives; `src/scenario_generation`: random problems with conflicts
- `src/database`, `src/wait_points`: online use
- `data_analysis/*.ipynb`: plots of Figs. 1, 4 and 8 with stored outputs

## Docker (replication)

    docker build -t rmf_reservation:demo .
    docker run --rm rmf_reservation:demo

- `Dockerfile`: nightly-2024-08-16, dependencies from the lock file, non-root, CPU only
- `docker/run_demo.sh`: timing benchmarks, then the independent check; ends with `[demo] RESULT: PASS|FAIL`
- `docker/harness/replicate_timing.rs`: scenarios of Figs. 1 and 4-8 (from the history of `examples/benchmark.rs`)
- `docker/harness/described/mod.rs`: the algorithms written from the text of the paper, for comparison
- `docker/harness/check_optimality.py`: exhaustive search in Python against every solver
- `BINARY=replicate_timing_dev` runs the unoptimised build, `REPETITIONS`, `LIMIT`, `PROBLEMS`, `OUT` set the size
