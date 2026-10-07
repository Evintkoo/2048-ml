#!/usr/bin/env python3
"""Run the declared confirmatory protocol (plans/08-Research-Report/02-Methodology/03-hypotheses.md section 12).

Fits each arm with 5 training seeds on the 20k corpus, plays 2,000 paired games per fit on seeds
6,000,000.., plus random/heuristic baselines. Resumable: existing outputs are skipped.
"""
import argparse, subprocess, sys
from pathlib import Path

ARMS = {  # arm -> (model, extra train args)
    "random_forest_tuned": ("random_forest", ["--tune-trials", "12"]),
    "extra_trees_tuned": ("extra_trees", ["--tune-trials", "12"]),
    "random_forest_fixed": ("random_forest", []),
    "extra_trees_fixed": ("extra_trees", []),
    "adaboost": ("adaboost", []),
    "knn": ("knn", []),
    "naive_bayes": ("naive_bayes", []),
}
FIT_SEEDS = [42, 43, 44, 45, 46]
EVAL_SEED, N_GAMES = 6_000_000, 2000

p = argparse.ArgumentParser()
p.add_argument("--data", type=Path, required=True)
p.add_argument("--metadata", type=Path, required=True)
p.add_argument("--out", type=Path, default=Path("reports/confirmatory/2026-10-07"))
p.add_argument("--bin", type=Path, default=Path("target/rel2/release/game2048-ml"))
p.add_argument("--only", nargs="*", help="restrict to these arms")
a = p.parse_args()
binary = a.bin.resolve()
(a.out / "models").mkdir(parents=True, exist_ok=True)
(a.out / "scores").mkdir(exist_ok=True)

def run(cmd, log):
    print("+", " ".join(map(str, cmd)), flush=True)
    with open(log, "w") as f:
        subprocess.run([str(c) for c in cmd], check=True, stdout=f, stderr=subprocess.STDOUT)

for agent in ("random", "heuristic"):
    out = a.out / "scores" / f"{agent}.csv"
    if not out.exists():
        run([binary, "benchmark", "baseline", "--agent", agent, "--n-games", N_GAMES, "--seed", EVAL_SEED, "--output", out],
            a.out / "scores" / f"{agent}.log")
for arm, (model, extra) in ARMS.items():
    if a.only and arm not in a.only:
        continue
    for seed in FIT_SEEDS:
        stem = f"{arm}-s{seed}"
        model_path = a.out / "models" / f"{stem}.json"
        if not model_path.exists():
            run([binary, "train", "--data", a.data, "--metadata", a.metadata, "--model", model, "--seed", seed,
                 "--output", model_path, *extra], a.out / "models" / f"{stem}.log")
        score = a.out / "scores" / f"{stem}.csv"
        if not score.exists():
            run([binary, "benchmark", "run", "--model", model_path, "--n-games", N_GAMES, "--seed", EVAL_SEED,
                 "--output", score], a.out / "scores" / f"{stem}.log")
