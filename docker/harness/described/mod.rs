//! Algorithms 1 and 2 and the naive search, written from the text of the paper,
//! to compare with the implementation in the repository.

use std::collections::{BTreeSet, BinaryHeap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use fnv::FnvHashMap;
use ordered_float::OrderedFloat;
use rmf_reservations::algorithms::greedy_solver::Problem;
use rmf_reservations::ReservationRequestAlternative;
use varisat::{ExtendFormula, Lit, Solver, Var};

type Requests = Vec<Vec<ReservationRequestAlternative>>;
type Key = (usize, usize);

pub enum Outcome {
    /// (request, alternative) pairs
    Optimal(Vec<Key>),
    Infeasible,
    Limit,
}

impl Outcome {
    pub fn status(&self) -> &'static str {
        match self {
            Outcome::Optimal(_) => "optimal",
            Outcome::Infeasible => "infeasible",
            Outcome::Limit => "limit",
        }
    }
}

fn costs(requests: &Requests) -> Vec<Vec<f64>> {
    let cost = |a: &ReservationRequestAlternative| {
        let start = a.parameters.start_time.earliest_start.unwrap();
        a.cost_function.cost(&a.parameters, &start)
    };
    requests
        .iter()
        .map(|request| request.iter().map(cost).collect())
        .collect()
}

/// The two searches as the paper describes them (Sec. IV-A), one new clause per
/// SAT call. Naive: negate each assignment, until UNSAT. Heuristic (Algorithm 1):
/// after an improvement, require instead at least one cheaper alternative.
/// The repository differs in two ways: `from_hill_climber` branches on
/// assumptions, and `from_hill_climber_with_optimality_proof` adds all the
/// previous clauses again before each call.
/// Returns the number of solutions visited and the outcome.
pub fn sat_search(
    problem: &Problem,
    requests: &Requests,
    heuristic: bool,
    stop: Arc<AtomicBool>,
) -> (usize, Outcome) {
    let costs = costs(requests);
    let mut vars = FnvHashMap::default();
    let mut names = FnvHashMap::default();
    let mut solver = Solver::new();
    for (request, alternatives) in problem.literals() {
        let options: Vec<Var> = (0..alternatives)
            .map(|alternative| {
                let var = Var::from_index(vars.len());
                names.insert(var, (request, alternative));
                vars.insert((request, alternative), var);
                var
            })
            .collect();
        let any: Vec<Lit> = options.iter().map(|v| v.positive()).collect();
        solver.add_clause(&any);
        for i in 0..options.len() {
            for j in i + 1..options.len() {
                solver.add_clause(&[options[i].negative(), options[j].negative()]);
            }
        }
    }
    for (key, conflicts) in problem.get_banned_reservation_combinations().iter() {
        for other in conflicts.iter().filter(|other| *other != key) {
            solver.add_clause(&[vars[key].negative(), vars[other].negative()]);
        }
    }
    let mut solutions = 0;
    let mut best = f64::INFINITY;
    let mut solution = vec![];
    while solver.solve().unwrap() {
        if stop.load(Ordering::Relaxed) {
            return (solutions, Outcome::Limit);
        }
        solutions += 1;
        let model = solver.model().unwrap();
        let chosen = model.iter().filter(|lit| lit.is_positive());
        let chosen: Vec<(usize, usize)> = chosen.map(|lit| names[&lit.var()]).collect();
        let cost: f64 = chosen.iter().map(|&(r, a)| costs[r][a]).sum();
        let clause: Vec<Lit> = if heuristic && cost < best {
            chosen
                .iter()
                .flat_map(|&(r, a)| {
                    let row = &costs[r];
                    let cheaper = (0..row.len()).filter(move |&b| row[b] < row[a]);
                    cheaper.map(move |b| (r, b))
                })
                .map(|key| vars[&key].positive())
                .collect()
        } else {
            chosen.iter().map(|key| vars[key].negative()).collect()
        };
        if cost < best {
            best = cost;
            solution = chosen;
        }
        solver.add_clause(&clause);
    }
    let outcome = if solutions == 0 {
        Outcome::Infeasible
    } else {
        Outcome::Optimal(solution)
    };
    (solutions, outcome)
}

/// Algorithm 2: take the cheapest alternative of each request; for each conflict,
/// branch on banning one side, the other, or both; stop when the cheapest open
/// node has no conflict. The repository instead forces alternatives and returns
/// the first conflict-free node that it generates.
pub fn greedy(problem: &Problem, requests: &Requests, stop: Arc<AtomicBool>) -> Outcome {
    let costs = costs(requests);
    let conflicts = problem.get_banned_reservation_combinations();
    let allocate = |banned: &BTreeSet<Key>| -> Option<(f64, Vec<Key>)> {
        let mut total = 0.0;
        let mut chosen = vec![];
        for (request, row) in costs.iter().enumerate() {
            let alternative = (0..row.len())
                .filter(|&a| !banned.contains(&(request, a)))
                .min_by_key(|&a| OrderedFloat(row[a]))?;
            total += row[alternative];
            chosen.push((request, alternative));
        }
        Some((total, chosen))
    };
    let mut open = BinaryHeap::new();
    let mut seen = HashSet::new();
    let mut add = |open: &mut BinaryHeap<_>, banned: BTreeSet<Key>| {
        if seen.insert(banned.clone()) {
            if let Some((cost, chosen)) = allocate(&banned) {
                open.push((OrderedFloat(-cost), chosen, banned));
            }
        }
    };
    add(&mut open, BTreeSet::new());
    while let Some((_, chosen, banned)) = open.pop() {
        if stop.load(Ordering::Relaxed) {
            return Outcome::Limit;
        }
        let mut free = true;
        for (i, a) in chosen.iter().enumerate() {
            for b in &chosen[i + 1..] {
                if !conflicts.get(a).is_some_and(|set| set.contains(b)) {
                    continue;
                }
                free = false;
                for extra in [vec![*a], vec![*b], vec![*a, *b]] {
                    let mut child = banned.clone();
                    child.extend(extra);
                    add(&mut open, child);
                }
            }
        }
        if free {
            return Outcome::Optimal(chosen);
        }
    }
    Outcome::Infeasible
}
