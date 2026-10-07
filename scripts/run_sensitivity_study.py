#!/usr/bin/env python3
"""RQ4 extensions declared in 03-hypotheses.md section 13: data-size and corpus sensitivity. Resumable."""
import argparse, subprocess
from pathlib import Path

CANDS = {"random_forest": "random_forest", "extra_trees": "extra_trees", "adaboost": "adaboost",
         "knn": "knn", "naive_bayes": "naive_bayes"}
SIZES, FIT_SEEDS, EVAL_SEED, N_GAMES = [1000, 2500, 5000, 10000], [42, 43, 44], 6_000_000, 2000
p = argparse.ArgumentParser()
p.add_argument("--corpus-a", type=Path, required=True, help="20k corpus training.csv (metadata alongside as training.metadata.csv)")
p.add_argument("--corpus-b", type=Path, required=True, help="independent 5k corpus training.csv")
p.add_argument("--out", type=Path, default=Path("reports/sensitivity/2026-10-07"))
p.add_argument("--bin", type=Path, default=Path("target/rel2/release/game2048-ml"))
a = p.parse_args()
binary = a.bin.resolve()
meta = lambda d: d.with_name("training.metadata.csv")

def run(cmd, log):
    print("+", " ".join(map(str, cmd)), flush=True)
    with open(log, "w") as f:
        subprocess.run([str(c) for c in cmd], check=True, stdout=f, stderr=subprocess.STDOUT)

def fit_and_score(tag, data, metadata, out):
    for model in CANDS:
        for seed in FIT_SEEDS:
            stem = f"{tag}-{model}-s{seed}"
            mp, sp = out / "models" / f"{stem}.json", out / "scores" / f"{stem}.csv"
            if not mp.exists():
                run([binary, "train", "--data", data, "--metadata", metadata, "--model", model, "--seed", seed, "--output", mp],
                    out / "models" / f"{stem}.log")
            if not sp.exists():
                run([binary, "benchmark", "run", "--model", mp, "--n-games", N_GAMES, "--seed", EVAL_SEED, "--output", sp],
                    out / "scores" / f"{stem}.log")

for sub in ("models", "scores", "subsets"):
    (a.out / sub).mkdir(parents=True, exist_ok=True)
for n in SIZES:
    d, m = a.out / "subsets" / f"a{n}.csv", a.out / "subsets" / f"a{n}.metadata.csv"
    if not d.exists():
        run(["python3", "scripts/subset_corpus.py", "--data", a.corpus_a, "--metadata", meta(a.corpus_a), "--n-games", n,
             "--out-data", d, "--out-metadata", m], a.out / "subsets" / f"a{n}.log")
    fit_and_score(f"a{n}", d, m, a.out)
fit_and_score("b5000", a.corpus_b, meta(a.corpus_b), a.out)
