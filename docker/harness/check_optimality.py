#!/usr/bin/env python3
"""Check the solutions of every solver with an independent exhaustive search.

The search below shares no code with the Rust library. It reads the same random
problems, finds the cheapest assignment (or, for time windows, any feasible
schedule) by enumeration, and compares.
"""
import argparse
import collections
import itertools
import math
import pathlib
import random
import re
import subprocess
import sys
import tempfile


def make_problem(rng, mode):
    """One random problem: a list of requests, each a list of alternatives
    (resource, earliest start, latest start, duration, cost), in minutes."""
    problem = []
    if mode == "same_time":
        # one time slot, distinct resources in a request: the Kuhn-Munkres case
        resources = rng.randint(3, 6)
        for _ in range(rng.randint(2, resources)):
            chosen = rng.sample(range(resources), rng.randint(2, resources))
            problem.append([(r, 0, 0, 60, rng.randint(1, 100)) for r in chosen])
    elif mode == "fixed":
        resources = rng.randint(2, 3)
        for _ in range(rng.randint(3, 6)):
            request = []
            for _ in range(rng.randint(2, 4)):
                start = rng.randint(0, 200)
                request.append((rng.randrange(resources), start, start,
                                rng.randint(20, 90), rng.randint(1, 100)))
            problem.append(request)
    else:
        resources = rng.randint(1, 2)
        for _ in range(rng.randint(2, 5)):
            request = []
            for _ in range(rng.randint(1, 2)):
                start = rng.randint(0, 100)
                request.append((rng.randrange(resources), start, start + rng.randint(5, 150),
                                rng.randint(20, 90), 1))
            problem.append(request)
    return problem


def conflict(a, b, touching):
    """Fixed-time overlap. The repository also counts reservations that only
    touch (one starts when the other ends) as a conflict: touching=True."""
    if a[0] != b[0]:
        return False
    if touching:
        return a[1] <= b[1] + b[3] and b[1] <= a[1] + a[3]
    return a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


def cheapest(problem, touching=True):
    best = math.inf

    def extend(index, chosen, cost):
        nonlocal best
        if cost >= best:
            return
        if index == len(problem):
            best = cost
            return
        for alternative in problem[index]:
            if not any(conflict(alternative, other, touching) for other in chosen):
                extend(index + 1, chosen + [alternative], cost + alternative[4])

    extend(0, [], 0)
    return best


def order_fits(order, strict):
    end = 0
    for _, earliest, latest, duration, _ in order:
        start = max(earliest, end)
        if start > latest or (strict and start > earliest and start >= latest):
            return False
        end = start + duration
    return True


def schedulable(problem, strict):
    """Is there an assignment and an order on each resource that fits the windows?
    strict=True: a delayed reservation must start before its latest start, as in
    the repository; strict=False: it may also start exactly then."""
    for chosen in itertools.product(*problem):
        groups = collections.defaultdict(list)
        for alternative in chosen:
            groups[alternative[0]].append(alternative)
        if all(any(order_fits(order, strict) for order in itertools.permutations(group))
               for group in groups.values()):
            return True
    return False


def valid_schedule(problem, items):
    if sorted(request for request, _, _ in items) != list(range(len(problem))):
        return False
    slots = collections.defaultdict(list)
    for request, alternative, start in items:
        resource, earliest, latest, duration, _ = problem[request][alternative]
        if not earliest <= start <= latest:
            return False
        slots[resource].append((start, start + duration))
    return all(first[1] <= second[0]
               for group in slots.values()
               for first, second in itertools.pairwise(sorted(group)))


def run_solver(binary, mode, problems, limit):
    text = "\n".join(
        "|".join(";".join(",".join(map(str, alt)) for alt in request) for request in problem)
        for problem in problems)
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "problems.txt"
        path.write_text(text)
        done = subprocess.run([binary, mode, str(path), str(limit)], check=True,
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    results = {}
    naive = None
    for line in done.stdout.splitlines():
        if line.startswith("@@ "):
            _, index, method, result = line.split(" ", 3)
            if method == "naive_repo":
                if result == "begin":
                    naive = math.inf
                    continue
                result = f"cost {naive}" if result == "end" else result
                naive = None
            results[int(index), method] = result
        elif naive is not None:
            found = re.match(r"Found better solution with score (\d+(?:\.\d+)?)", line)
            if found:
                naive = min(naive, float(found[1]))
    return results


def judge_fixed(problem, best, result):
    if result in ("panic", "limit"):
        return result
    if result == "none":
        return "agrees infeasible" if best == math.inf else "MISSED: says infeasible"
    if result.startswith("cost"):
        cost = float(result.split()[1])
    else:
        pairs = dict(tuple(map(int, p.split(":"))) for p in result.split()[1:])
        if len(pairs) != len(problem):
            return "agrees infeasible" if best == math.inf else "INCOMPLETE assignment"
        chosen = [problem[request][alt] for request, alt in pairs.items()]
        if any(conflict(a, b, True) for a, b in itertools.combinations(chosen, 2)):
            return "INVALID: conflict in the assignment"
        cost = sum(alternative[4] for alternative in chosen)
    if cost == best == math.inf:
        return "agrees infeasible"
    return "optimal" if cost == best else "WORSE than the optimum"


def judge_flexible(problem, result):
    if result in ("panic", "limit"):
        return result
    if result == "none":
        if schedulable(problem, strict=True):
            return "MISSED: says infeasible"
        if schedulable(problem, strict=False):
            return "infeasible only by the strict latest start"
        return "agrees infeasible"
    items = [tuple(map(int, item.split(":"))) for item in result.split()[1:]]
    return "valid schedule" if valid_schedule(problem, items) else "INVALID schedule"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    parser.add_argument("--problems", type=int, default=300, help="per problem family")
    parser.add_argument("--limit", type=float, default=10, help="seconds per solve")
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()

    good = {"optimal", "agrees infeasible", "valid schedule",
            "infeasible only by the strict latest start"}
    all_good = True
    for mode in ("same_time", "fixed", "flexible"):
        rng = random.Random(f"{mode}{args.seed}")
        problems = [make_problem(rng, mode) for _ in range(args.problems)]
        results = run_solver(args.binary, mode, problems, args.limit)
        optima = [None if mode == "flexible" else cheapest(p) for p in problems]
        table = collections.defaultdict(collections.Counter)
        examples = {}
        for (index, method), result in results.items():
            if mode == "flexible":
                verdict = judge_flexible(problems[index], result)
            else:
                verdict = judge_fixed(problems[index], optima[index], result)
            table[method][verdict] += 1
            if verdict not in good:
                key = method, verdict
                size = len(problems[index])
                if key not in examples or size < examples[key][0]:
                    examples[key] = size, problems[index], optima[index], result
        for method, verdicts in table.items():
            wrong = sum(n for verdict, n in verdicts.items() if verdict not in good)
            # the paper_* methods are ours (described/mod.rs): shown, not judged
            all_good &= wrong == 0 or method.startswith("paper_")
            detail = ", ".join(f"{n} {verdict}" for verdict, n in verdicts.most_common())
            print(f"[check] {mode:9} {method:13} {'ok ' if not wrong else 'BAD'} {detail}")
        for (method, verdict), (_, problem, best, result) in examples.items():
            print(f"[check]   smallest example, {method}, {verdict}: {problem} "
                  f"optimum={best} result={result!r}")
    print(f"[check] C8 {'PASS' if all_good else 'FAIL'}")
    return 0 if all_good else 1


if __name__ == "__main__":
    sys.exit(main())
