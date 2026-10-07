#!/usr/bin/env python3
"""Analyze RQ4 extensions: score vs data size, between-fit range, corpus difference (paired bootstrap over eval seeds)."""
import argparse, json
from pathlib import Path
import numpy as np, pandas as pd

CANDS = ["random_forest", "extra_trees", "adaboost", "knn", "naive_bayes"]
p = argparse.ArgumentParser()
p.add_argument("--dir", type=Path, default=Path("reports/sensitivity/2026-10-07"))
p.add_argument("--confirmatory", type=Path, default=Path("reports/confirmatory/2026-10-07"))
a = p.parse_args()
rng = np.random.default_rng(20261008)

def fits(tag, model):
    fs = sorted((a.dir / "scores").glob(f"{tag}-{model}-s*.csv"))
    return [pd.read_csv(f).set_index("seed")["score"] for f in fs]

def boot(d):
    b = rng.choice(d, (10000, len(d)), replace=True).mean(axis=1); return [float(x) for x in np.percentile(b, [2.5, 97.5])]

out = {"size_curve": {}, "corpus_difference": {}, "stability": {}}
for model in CANDS:
    curve = {}
    for n in (1000, 2500, 5000, 10000):
        fs = fits(f"a{n}", model)
        if fs:
            means = [float(f.mean()) for f in fs]
            curve[n] = {"mean": float(np.mean(means)), "fit_range": [min(means), max(means)], "n_fits": len(fs)}
    out["size_curve"][model] = curve
    fa, fb = fits("a5000", model), fits("b5000", model)
    if fa and fb:
        da = pd.concat(fa, axis=1).mean(axis=1); db = pd.concat(fb, axis=1).mean(axis=1)
        d = (db - da).to_numpy(); mean_a = float(da.mean()); ci = boot(d)
        ma = [float(f.mean()) for f in fa]; mb = [float(f.mean()) for f in fb]
        fit_range = max(max(ma) - min(ma), max(mb) - min(mb))
        stable = bool(fit_range < 0.05 * mean_a and ci[0] > -0.05 * mean_a and ci[1] < 0.05 * mean_a)
        out["corpus_difference"][model] = {"mean_a5000": mean_a, "mean_b5000": float(db.mean()), "diff_b_minus_a": float(d.mean()),
                                           "ci95": ci, "between_fit_range": fit_range, "relative_to_mean": fit_range / mean_a}
        out["stability"][model] = "stable" if stable else "sensitive"
(a.dir / "analysis.json").write_text(json.dumps(out, indent=2))
for m in CANDS:
    print(m, {n: round(v["mean"]) for n, v in out["size_curve"][m].items()}, out["stability"].get(m))
