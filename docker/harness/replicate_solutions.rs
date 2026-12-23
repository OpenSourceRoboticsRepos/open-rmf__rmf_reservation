//! Solve the random problems of a text file with every algorithm and print the
//! solutions, for the independent check in check_optimality.py.
//!
//! usage: replicate_solutions <fixed|same_time|flexible> <problems.txt> <limit_s>
//! A problem is one line: requests separated by '|', alternatives by ';', and
//! resource,earliest,latest,duration,cost (minutes) in each alternative.
//! Result lines start with '@@'; the other lines are printed by the solvers.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, TimeZone, Utc};
use fnv::FnvHashMap;
use rmf_reservations::algorithms::greedy_solver::ConflictTracker;
use rmf_reservations::algorithms::kuhn_munkres::ReservationsKuhnMunkres;
use rmf_reservations::algorithms::sat::FixedTimeSATSolver;
use rmf_reservations::algorithms::sat_flexible_time_model::{Problem, SATFlexibleTimeModel};
use rmf_reservations::algorithms::AlgorithmState;
use rmf_reservations::cost_function::static_cost::StaticCost;
use rmf_reservations::database::ClockSource;
use rmf_reservations::{ReservationParameters, ReservationRequestAlternative, StartTimeRange};

mod described;

#[derive(Clone)]
struct EpochClock;

fn epoch() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap()
}

impl ClockSource for EpochClock {
    fn now(&self) -> DateTime<Utc> {
        epoch()
    }
}

fn parse_alternative(text: &str) -> ReservationRequestAlternative {
    let fields: Vec<&str> = text.split(',').collect();
    let minutes = |i: usize| Duration::minutes(fields[i].parse::<i64>().unwrap());
    ReservationRequestAlternative {
        parameters: ReservationParameters {
            resource_name: fields[0].to_string(),
            start_time: StartTimeRange {
                earliest_start: Some(epoch() + minutes(1)),
                latest_start: Some(epoch() + minutes(2)),
            },
            duration: Some(minutes(3)),
        },
        cost_function: Arc::new(StaticCost::new(fields[4].parse().unwrap())),
    }
}

/// Run `f` with a stop flag raised after `limit_s`; "panic" and "limit" are results too.
fn guarded(limit_s: f64, f: impl FnOnce(Arc<AtomicBool>) -> String) -> String {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (done, wait) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let limit = StdDuration::from_secs_f64(limit_s);
        if let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(limit) {
            flag.store(true, Ordering::Relaxed);
        }
    });
    let result = catch_unwind(AssertUnwindSafe(|| f(stop.clone())));
    drop(done);
    watchdog.join().unwrap();
    match result {
        Err(_) => "panic".to_string(),
        Ok(_) if stop.load(Ordering::Relaxed) => "limit".to_string(),
        Ok(text) => text,
    }
}

fn show(assignment: &HashMap<usize, usize>) -> String {
    let mut pairs: Vec<_> = assignment.iter().collect();
    pairs.sort();
    let pairs: Vec<String> = pairs.iter().map(|(r, a)| format!("{r}:{a}")).collect();
    format!("solution {}", pairs.join(" "))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args[1].as_str();
    let limit_s: f64 = args[3].parse().unwrap();
    let text = std::fs::read_to_string(&args[2]).unwrap();

    for (id, line) in text.lines().enumerate() {
        let requests: Vec<Vec<ReservationRequestAlternative>> = line
            .split('|')
            .map(|request| request.split(';').map(parse_alternative).collect())
            .collect();
        let mut resources: Vec<String> = requests
            .iter()
            .flatten()
            .map(|alternative| alternative.parameters.resource_name.clone())
            .collect();
        resources.sort();
        resources.dedup();

        if mode == "flexible" {
            let problem = Problem { requests };
            let result = guarded(limit_s, |stop| {
                let model = SATFlexibleTimeModel {
                    clock_source: EpochClock,
                };
                match model.feasibility_analysis(&problem, stop) {
                    Err(_) => "none".to_string(),
                    Ok(schedule) => {
                        let items: Vec<String> = schedule
                            .values()
                            .flatten()
                            .map(|a| {
                                let start = (a.start_time - epoch()).num_minutes();
                                format!("{}:{}:{}", a.id.0, a.id.1, start)
                            })
                            .collect();
                        format!("schedule {}", items.join(" "))
                    }
                }
            });
            println!("@@ {id} flexible {result}");
            continue;
        }

        if mode == "same_time" {
            let result = guarded(limit_s, |_| {
                let mut system = ReservationsKuhnMunkres::create_with_resources(&resources);
                for request in &requests {
                    system.request_resources(request.clone());
                }
                let (_, assignment) = system.solve();
                show(
                    &assignment
                        .into_iter()
                        .filter_map(|(request, a)| a.map(|a| (request, a)))
                        .collect(),
                )
            });
            println!("@@ {id} kuhn_munkres {result}");
        }

        let mut system = ConflictTracker::create_with_resources(&resources);
        for request in &requests {
            system.request_resources(request.clone());
        }
        let problem = system.generate_literals_and_remap_requests();

        let result = guarded(limit_s, |stop| {
            let (sender, states) = mpsc::channel();
            FixedTimeSATSolver::from_hill_climber_with_optimality_proof(
                problem.clone(),
                sender,
                stop,
            );
            match states.iter().last() {
                Some(AlgorithmState::OptimalSolution(solution)) => show(&solution),
                _ => "none".to_string(),
            }
        });
        println!("@@ {id} sat_heuristic {result}");

        let result = guarded(limit_s, |stop| {
            match problem.naive_greedy_solver(FnvHashMap::default(), stop) {
                Some((_, assignment)) => show(
                    &assignment
                        .iter()
                        .enumerate()
                        .filter_map(|(request, a)| a.map(|a| (request, a)))
                        .collect(),
                ),
                None => "none".to_string(),
            }
        });
        println!("@@ {id} greedy {result}");

        for method in ["paper_greedy", "paper_sat", "paper_naive"] {
            let result = guarded(limit_s, |stop| {
                let outcome = match method {
                    "paper_greedy" => described::greedy(&problem, &requests, stop),
                    _ => described::sat_search(&problem, &requests, method == "paper_sat", stop).1,
                };
                match outcome {
                    described::Outcome::Optimal(solution) => show(&solution.into_iter().collect()),
                    _ => "none".to_string(),
                }
            });
            println!("@@ {id} {method} {result}");
        }

        // The naive search returns nothing and takes no stop flag: its costs are
        // read from what it prints, and it only gets the small problems.
        if requests.len() <= 4 {
            println!("@@ {id} naive_repo begin");
            let result = guarded(limit_s, |_| {
                FixedTimeSATSolver::from_hill_climber(problem.clone());
                "end".to_string()
            });
            println!("@@ {id} naive_repo {result}");
        }
    }
}
