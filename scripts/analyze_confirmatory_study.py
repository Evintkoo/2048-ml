#!/usr/bin/env python3
"""Analyze the declared confirmatory protocol: paired exact sign tests, bootstrap CIs, Holm, practical thresholds."""
import argparse, itertools, json
from pathlib import Path
import numpy as np, pandas as pd
from scipy.stats import binomtest

CANDIDATES = ["random_forest_tuned", "extra_trees_tuned", "adaboost", "knn", "naive_bayes"]
p = argparse.ArgumentParser()
p.add_argument("--dir", type=Path, default=Path("reports/confirmatory/2026-10-07"))
a = p.parse_args()
scores = a.dir / "scores"

def per_seed(arm):
    files = sorted(scores.glob(f"{arm}-s*.csv")) or [scores / f"{arm}.csv"]
    frames = [pd.read_csv(f).set_index("seed")["score"] for f in files]
    return pd.concat(frames, axis=1).mean(axis=1), [float(x.mean()) for x in frames]

data, fitspread = {}, {}
for arm in CANDIDATES + ["random_forest_fixed", "extra_trees_fixed", "random", "heuristic"]:
    data[arm], fitspread[arm] = per_seed(arm)
df = pd.DataFrame(data)
rng = np.random.default_rng(20261007)

def compare(x, y, threshold_ref):
    d = (df[x] - df[y]).to_numpy()
    nz = d[d != 0]
    pval = binomtest(int((nz > 0).sum()), len(nz), 0.5).pvalue if len(nz) else 1.0
    boots = rng.choice(d, (10000, len(d)), replace=True).mean(axis=1)
    lo, hi = np.percentile(boots, [2.5, 97.5])
    return {"a": x, "b": y, "mean_a": float(df[x].mean()), "mean_b": float(df[y].mean()), "diff": float(d.mean()),
            "ci95": [float(lo), float(hi)], "p_exact_sign": float(pval), "cohen_dz": float(d.mean() / d.std(ddof=1)),
            "threshold": threshold_ref, "n_pairs": len(d), "n_ties": int(len(d) - len(nz))}

def holm(rows):
    order = np.argsort([r["p_exact_sign"] for r in rows]); m = len(rows); run = 0.0
    for rank, i in enumerate(order):
        run = max(run, min(1.0, (m - rank) * rows[i]["p_exact_sign"])); rows[i]["p_holm"] = run
    return rows

h1 = holm([compare(c, "heuristic", 0.10 * df["heuristic"].mean()) for c in CANDIDATES])
for r in h1: r["supported"] = bool(r["ci95"][0] > r["threshold"] and r["p_holm"] < 0.05)
h2 = holm([compare(x, y, 0.05 * min(df[x].mean(), df[y].mean())) for x, y in itertools.combinations(CANDIDATES, 2)])
for r in h2: r["practical_and_significant"] = bool(abs(r["diff"]) >= r["threshold"] and r["p_holm"] < 0.05)
h3 = holm([compare("random_forest_tuned", "random_forest_fixed", 0.05 * df["random_forest_fixed"].mean()),
           compare("extra_trees_tuned", "extra_trees_fixed", 0.05 * df["extra_trees_fixed"].mean())])
for r in h3: r["supported"] = bool(r["diff"] >= r["threshold"] and r["p_holm"] < 0.05)
ranked = sorted(CANDIDATES, key=lambda c: -df[c].mean()); top = ranked[0]
beats = [r for r in h2 if top in (r["a"], r["b"])]
winner = top if all(r["practical_and_significant"] and ((r["a"] == top) == (r["diff"] > 0)) for r in beats) else None
out = {"n_games": len(df), "means": df.mean().to_dict(), "fit_mean_ranges": {k: [min(v), max(v)] for k, v in fitspread.items()},
       "H1": h1, "H2": h2, "H3": h3, "ranking": ranked, "winner": winner,
       "winner_rule": "highest mean AND Holm-significant AND >=5% practical vs every other candidate; else none"}
(a.dir / "analysis.json").write_text(json.dumps(out, indent=2))
print(json.dumps({k: out[k] for k in ("means", "ranking", "winner")}, indent=2))
for name, rows in (("H1", h1), ("H2", h2), ("H3", h3)):
    for r in rows:
        print(name, r["a"], "vs", r["b"], f"diff={r['diff']:.1f} ci={r['ci95'][0]:.1f},{r['ci95'][1]:.1f} pHolm={r['p_holm']:.3g}")
