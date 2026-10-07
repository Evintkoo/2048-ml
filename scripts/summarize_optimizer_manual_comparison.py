#!/usr/bin/env python3
"""Descriptive paired summary of the optimizer-vs-manual comparison (declared protocol 8.1)."""

import csv
import json
import sys
from pathlib import Path

import numpy as np

SEEDS = (42, 2026, 2027)
ARMS = ("automl_tpe", "automl_random", "manual_default", "sklearn_randomized")
# (minuend, subtrahend): the difference is minuend - subtrahend on the same case.
COMPARISONS = (
    ("automl_tpe", "manual_default"),
    ("automl_random", "manual_default"),
    ("sklearn_randomized", "manual_default"),
    ("automl_tpe", "automl_random"),
    ("automl_tpe", "sklearn_randomized"),
)
METRICS = ("accuracy", "macro_f1", "search_wall_seconds")
BOOTSTRAP_RESAMPLES = 10_000
BOOTSTRAP_SEED = 2026


def load_cases(root: Path):
    """Flatten every arm of every (seed, dataset, model) case into one row."""
    rows = []
    for seed in SEEDS:
        sources = [
            json.loads((root / f"seed{seed}/automl-arms/optimizer-arms-results.json").read_text()),
            json.loads((root / f"seed{seed}/sklearn/sklearn-randomized-results.json").read_text()),
        ]
        grid = json.loads((root / f"seed{seed}/grid/automl-matched-search-results.json").read_text())
        for case in sources[0]:
            for arm in case["arms"]:
                rows.append(flatten(seed, case["dataset"], case["model"], arm["arm"], arm))
        for case in sources[1]:
            rows.append(flatten(seed, case["dataset"], case["model"], case["arm"], case))
        for case in grid:  # reference only: exhaustive grid in grid order, not a declared arm
            rows.append(
                {
                    "seed": seed,
                    "dataset": case["dataset"],
                    "model": case["model"],
                    "arm": "grid_reference",
                    "trials_used": len(case["trials"]),
                    "unique_configurations": len(case["trials"]),
                    "n_estimators": case["selected_configuration"]["n_estimators"],
                    "max_depth": case["selected_configuration"]["max_depth"],
                    "validation_accuracy": case["selected_configuration"]["validation_accuracy"],
                    "accuracy": case["outer_test"]["accuracy"],
                    "macro_f1": case["outer_test"]["macro_f1"],
                    "search_wall_seconds": sum(
                        t["fit_and_validation_predict_seconds"] for t in case["trials"]
                    ),
                }
            )
    return rows


def flatten(seed, dataset, model, arm, record):
    return {
        "seed": seed,
        "dataset": dataset,
        "model": model,
        "arm": arm,
        "trials_used": record["trials_used"],
        "unique_configurations": record["unique_configurations"],
        "n_estimators": record["selected_configuration"]["n_estimators"],
        "max_depth": record["selected_configuration"]["max_depth"],
        "validation_accuracy": record["selected_configuration"]["validation_accuracy"],
        "accuracy": record["outer_test"]["accuracy"],
        "macro_f1": record["outer_test"]["macro_f1"],
        "search_wall_seconds": record["search_wall_seconds"],
    }


def bootstrap_mean_ci(values, rng):
    values = np.asarray(values, dtype=float)
    means = rng.choice(values, size=(BOOTSTRAP_RESAMPLES, len(values)), replace=True).mean(axis=1)
    low, high = np.percentile(means, [2.5, 97.5])
    return float(values.mean()), float(low), float(high)


def paired_differences(rows):
    by_key = {(r["model"], r["seed"], r["dataset"], r["arm"]): r for r in rows}
    rng = np.random.default_rng(BOOTSTRAP_SEED)
    results = []
    for scope in ("random_forest", "extra_trees", "pooled"):
        models = ("random_forest", "extra_trees") if scope == "pooled" else (scope,)
        keys = sorted({(m, s, d) for (m, s, d, _a) in by_key if m in models})
        for plus, minus in COMPARISONS:
            entry = {"scope": scope, "comparison": f"{plus} - {minus}", "n_pairs": len(keys)}
            for metric in METRICS:
                diffs = [by_key[(*k, plus)][metric] - by_key[(*k, minus)][metric] for k in keys]
                mean, low, high = bootstrap_mean_ci(diffs, rng)
                entry[metric] = {
                    "mean_difference": mean,
                    "bootstrap_95ci": [low, high],
                    "cases_better": sum(d > 0 for d in diffs),
                    "cases_equal": sum(d == 0 for d in diffs),
                    "cases_worse": sum(d < 0 for d in diffs),
                }
            results.append(entry)
    return results


def arm_means(rows):
    out = {}
    for scope in ("random_forest", "extra_trees", "pooled"):
        for arm in ARMS + ("grid_reference",):
            chosen = [r for r in rows if r["arm"] == arm and scope in (r["model"], "pooled")]
            out[f"{scope}/{arm}"] = {
                "n_cases": len(chosen),
                **{m: float(np.mean([r[m] for r in chosen])) for m in METRICS},
                "mean_trials_used": float(np.mean([r["trials_used"] for r in chosen])),
                "mean_unique_configurations": float(
                    np.mean([r["unique_configurations"] for r in chosen])
                ),
            }
    return out


def summarize(root: Path):
    rows = load_cases(root)
    fields = list(rows[0])
    with (root / "optimizer-manual-cases.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: (r["model"], r["seed"], r["dataset"], r["arm"])))
    summary = {
        "schema": "2048-ml.optimizer-vs-manual-summary",
        "schema_version": 1,
        "interpretation": "Descriptive only: 3 datasets x 3 seeds per model (seeds reuse the same data); no hypothesis test, no winner claim.",
        "bootstrap": {
            "unit": "(dataset, seed) pair within model scope",
            "resamples": BOOTSTRAP_RESAMPLES,
            "rng": f"numpy.random.default_rng({BOOTSTRAP_SEED})",
            "interval": "percentile 95%",
        },
        "arm_means": arm_means(rows),
        "paired_differences": paired_differences(rows),
    }
    (root / "optimizer-manual-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"wrote {root / 'optimizer-manual-summary.json'} ({len(rows)} case-arm rows)")


if __name__ == "__main__":
    summarize(Path(sys.argv[1]))
