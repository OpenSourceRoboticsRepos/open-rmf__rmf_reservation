//! Timing benchmarks of the paper (Figs. 1 and 4-8), without editing the
//! repository. The scenario of each figure is the one that the authors'
//! examples/benchmark.rs used at the commit named beside it.
//!
//! usage: replicate_timing <figure> <x> <repetitions> <limit_s> <out.csv>
//! CSV lines: figure,x,repetition,method,seconds,status
//! The solvers print every solution on stdout: send stdout to /dev/null.

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};

use chrono::{DateTime, Duration, TimeZone, Utc};
use fnv::FnvHashMap;
use rmf_reservations::algorithms::greedy_solver::{ConflictTracker, Problem};
use rmf_reservations::algorithms::sat::{generate_sat_devil, FixedTimeSATSolver};
use rmf_reservations::algorithms::sat_flexible_time_model::{self, SATFlexibleTimeModel};
use rmf_reservations::algorithms::AlgorithmState;
use rmf_reservations::cost_function::static_cost::StaticCost;
use rmf_reservations::database::ClockSource;
use rmf_reservations::discretization::fixed_timestep::FixedTimestep;
use rmf_reservations::discretization::DescretizationStrategy;
use rmf_reservations::scenario_generation::generate_test_scenario_with_known_best;
use rmf_reservations::{ReservationParameters, ReservationRequestAlternative, StartTimeRange};

mod described;

type Requests = Vec<Vec<ReservationRequestAlternative>>;

#[derive(Default, Clone)]
struct EpochClock;

impl ClockSource for EpochClock {
    fn now(&self) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).unwrap()
    }
}

/// Run `f` with a stop flag that is raised after `limit`.
fn timed<R>(limit: StdDuration, f: impl FnOnce(Arc<AtomicBool>) -> R) -> (f64, bool, R) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (done, wait) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        if let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(limit) {
            flag.store(true, Ordering::Relaxed);
        }
    });
    let timer = Instant::now();
    let result = f(stop.clone());
    let seconds = timer.elapsed().as_secs_f64();
    drop(done);
    watchdog.join().unwrap();
    (seconds, stop.load(Ordering::Relaxed), result)
}

fn to_problem(requests: &Requests, resources: &Vec<String>) -> Problem {
    let mut system = ConflictTracker::create_with_resources(resources);
    for request in requests {
        system.request_resources(request.clone());
    }
    system.generate_literals_and_remap_requests()
}

/// Same scenario as examples/discrete_vs_nodiscrete.rs
fn time_range_requests(range: Duration) -> (Requests, Vec<String>) {
    let resources: Vec<String> = (0..5).map(|i| format!("Station {}", i)).collect();
    let start = Utc.with_ymd_and_hms(2023, 7, 8, 6, 10, 11).unwrap();
    let request: Vec<_> = resources
        .iter()
        .map(|name| ReservationRequestAlternative {
            parameters: ReservationParameters {
                resource_name: name.clone(),
                duration: Some(Duration::minutes(200)),
                start_time: StartTimeRange {
                    earliest_start: Some(start),
                    latest_start: Some(start + range),
                },
            },
            cost_function: Arc::new(StaticCost::new(1.0)),
        })
        .collect();
    (vec![request; 5], resources)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let figure = args[1].as_str();
    let x: usize = args[2].parse().unwrap();
    let repetitions: usize = args[3].parse().unwrap();
    let limit = StdDuration::from_secs_f64(args[4].parse().unwrap());
    let mut out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&args[5])
        .unwrap();

    for repetition in 0..repetitions {
        let mut log = |method: &str, seconds: f64, status: &str| {
            writeln!(out, "{figure},{x},{repetition},{method},{seconds:.9},{status}").unwrap();
        };

        if figure == "fig8" || figure == "fig8min" {
            // fig8: the range that the authors' code uses, 4 * x hours.
            // fig8min: the range that the axis of the figure names, 20 * x minutes.
            let range = if figure == "fig8" {
                Duration::hours(4 * x as i64)
            } else {
                Duration::minutes(20 * x as i64)
            };
            let (requests, resources) = time_range_requests(range);
            let latest = requests[0][0].parameters.start_time.latest_start.unwrap();
            let discrete =
                FixedTimestep::new(Duration::minutes(10), latest, EpochClock).discretize(&requests);
            let problem = to_problem(&discrete, &resources);
            let (t, _, _) = timed(limit, |_| {
                FixedTimeSATSolver::without_optimality_check(problem.clone())
            });
            log("discrete", t, &format!("alternatives={}", discrete[0].len()));
            let flexible = sat_flexible_time_model::Problem { requests };
            let model = SATFlexibleTimeModel {
                clock_source: EpochClock,
            };
            let (t, _, r) = timed(limit, |stop| model.feasibility_analysis(&flexible, stop));
            log("continuous", t, if r.is_ok() { "feasible" } else { "none" });
            continue;
        }

        let (requests, resources) = match figure {
            // Figs. 1 and 5 (fb00b35, x = 3..8) and Fig. 4 (HEAD, x = 10..40)
            "fig1" | "naive" | "fig4" => generate_sat_devil(x, x - 2),
            // Fig. 6 (4fb27b2, x = number of conflicts)
            "fig6" => generate_test_scenario_with_known_best(5, 10, x),
            // Fig. 7 (f924062, x = number of resources = max. requests on each)
            "fig7" => generate_test_scenario_with_known_best(x, x, 5),
            other => panic!("unknown figure {}", other),
        };
        let problem = to_problem(&requests, &resources);

        if figure == "naive" {
            let (t, _, _) = timed(limit, |_| {
                FixedTimeSATSolver::from_hill_climber(problem.clone())
            });
            log("naive_repo", t, "ok");
            continue;
        }

        if figure == "fig4" {
            let (t, _, _) = timed(limit, |_| {
                FixedTimeSATSolver::without_optimality_check(problem.clone())
            });
            log("sat_first", t, "ok");
        } else {
            let (sender, states) = mpsc::channel();
            let (t, stopped, _) = timed(limit, |stop| {
                FixedTimeSATSolver::from_hill_climber_with_optimality_proof(
                    problem.clone(),
                    sender,
                    stop,
                )
            });
            let status = match states.iter().last() {
                _ if stopped => "limit",
                Some(AlgorithmState::OptimalSolution(_)) => "optimal",
                Some(AlgorithmState::UnSolveable) => "infeasible",
                _ => "none",
            };
            log("sat_heuristic", t, status);
        }

        let (t, stopped, r) = timed(limit, |stop| {
            problem.naive_greedy_solver(FnvHashMap::default(), stop)
        });
        let status = match r {
            Some(_) => "solved",
            None if stopped => "limit",
            None => "none",
        };
        log("greedy", t, status);

        if matches!(figure, "fig1" | "fig6" | "fig7") {
            let (t, _, r) = timed(limit, |stop| described::greedy(&problem, &requests, stop));
            log("greedy_paper", t, r.status());
        }

        if figure == "fig1" {
            for (method, heuristic) in [("naive_paper", false), ("heuristic_paper", true)] {
                let (t, _, (n, r)) = timed(limit, |stop| {
                    described::sat_search(&problem, &requests, heuristic, stop)
                });
                log(method, t, &format!("{} solutions={n}", r.status()));
            }
        }
    }
}
