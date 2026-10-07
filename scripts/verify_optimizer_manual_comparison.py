#!/usr/bin/env python3
"""Independent verifier for the optimizer-vs-manual comparison artifacts (protocol 8.1)."""

import csv
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
from sklearn.metrics import accuracy_score, f1_score

from summarize_optimizer_manual_comparison import SEEDS, load_cases, paired_differences, arm_means

GRID = {(n, d) for n in (16, 32, 64) for d in (4, 8)}
RETAINED = "matched-grid-search-corrected-2026-09-27-seed{seed}/matched-search-protocol.json"


def sha(path: Path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path: Path):
    return json.loads(path.read_text())


def check(condition, message):
    if not condition:
        raise AssertionError(message)


def verify_arm(arm_record, arm, protocol_dataset, root: Path, problems_note):
    trials = arm_record["trials"]
    expected = 1 if arm == "manual_default" else 6
    check(arm_record["trials_used"] == expected == len(trials), f"{arm}: trial budget")
    configs = [(t["n_estimators"], t["max_depth"]) for t in trials]
    check(all(c in GRID for c in configs) or arm == "manual_default", f"{arm}: config outside grid")
    selected = arm_record["selected_configuration"]
    chosen = (selected["n_estimators"], selected["max_depth"])
    if arm == "manual_default":
        check(configs == [(32, 8)] and chosen == (32, 8), "manual configuration changed")
    else:
        best = max(t["validation_accuracy"] for t in trials)
        check(abs(selected["validation_accuracy"] - best) < 1e-12, f"{arm}: selection is not the validation max")
        if arm != "sklearn_randomized":  # earliest trial breaks ties
            first = next(t for t in trials if t["validation_accuracy"] == best)
            check(chosen == (first["n_estimators"], first["max_depth"]), f"{arm}: tie rule")
        else:
            check(chosen in configs, "sklearn selected an unevaluated configuration")
    check(len({c for c in configs}) == arm_record["unique_configurations"], f"{arm}: unique count")

    given = Path(arm_record["outer_test"]["predictions_file"])
    # Rust records repo-relative paths; the sklearn runner records paths relative to scripts/.
    predictions = next(p for p in (given, Path("scripts") / given) if p.exists())
    check(sha(predictions) == arm_record["outer_test"]["predictions_sha256"], f"{arm}: prediction hash")
    with predictions.open() as stream:
        rows = list(csv.DictReader(stream))
    check(
        [int(r["source_row"]) for r in rows] == protocol_dataset["outer_test_source_rows"],
        f"{arm}: test rows differ from the protocol",
    )
    actual = [int(r["actual_label"]) for r in rows]
    predicted = [int(r["predicted_label"]) for r in rows]
    labels = list(range(len(protocol_dataset["class_labels"])))
    accuracy = accuracy_score(actual, predicted)
    macro = f1_score(actual, predicted, labels=labels, average="macro", zero_division=0)
    check(abs(accuracy - arm_record["outer_test"]["accuracy"]) < 1e-12, f"{arm}: accuracy recompute")
    check(abs(macro - arm_record["outer_test"]["macro_f1"]) < 1e-9, f"{arm}: macro-F1 recompute")


def verify(root: Path):
    notes = {"seeds": {}, "tpe_equals_random_trial_sequence_cases": 0, "cases": 0}
    for seed in SEEDS:
        base = root / f"seed{seed}"
        protocol_path = base / "grid/matched-search-protocol.json"
        protocol = read(protocol_path)
        check(protocol["seed"] == seed and protocol["models"] == ["random_forest", "extra_trees"], "protocol")
        retained = protocol_path.parents[3] / RETAINED.format(seed=seed)
        if retained.exists():  # the split must equal the earlier retained corrected split
            old = read(retained)
            for new_ds, old_ds in zip(protocol["datasets"], old["datasets"]):
                for key in (
                    "outer_test_source_rows",
                    "inner_fit_source_rows",
                    "inner_validation_source_rows",
                    "model_training_source_rows",
                ):
                    check(new_ds[key] == old_ds[key], f"split drifted from retained protocol: {key}")
        for ds in protocol["datasets"]:
            selection = set(ds["inner_fit_source_rows"]) | set(ds["inner_validation_source_rows"])
            check(not (selection & set(ds["outer_test_source_rows"])), "outer test overlaps selection rows")
            check(
                set(ds["model_training_source_rows"]) <= set(ds["inner_fit_source_rows"]),
                "model rows outside inner fit",
            )

        arms_manifest = read(base / "automl-arms/optimizer-arms-manifest.json")
        check(arms_manifest["protocol_sha256"] == sha(protocol_path), "arms protocol hash")
        check(arms_manifest["results_sha256"] == sha(base / "automl-arms/optimizer-arms-results.json"), "arms results hash")
        check(arms_manifest["trial_budget"] == 6 and arms_manifest["tpe_n_startup_trials"] == 3, "arm budget")
        sk_manifest = read(base / "sklearn/sklearn-randomized-manifest.json")
        check(sk_manifest["protocol_sha256"] == sha(protocol_path), "sklearn protocol hash")
        check(sk_manifest["results_sha256"] == sha(base / "sklearn/sklearn-randomized-results.json"), "sklearn results hash")
        check(sk_manifest["n_iter"] == 6 and sk_manifest["packages"]["scikit_learn"] == "1.6.1", "sklearn setup")
        check(arms_manifest["automl_commit"] == read(base / "grid/automl-matched-search-manifest.json")["automl_commit"], "automl commit")

        by_dataset = {ds["dataset"]: ds for ds in protocol["datasets"]}
        arm_cases = read(base / "automl-arms/optimizer-arms-results.json")
        sk_cases = read(base / "sklearn/sklearn-randomized-results.json")
        check(len(arm_cases) == 6 and len(sk_cases) == 6, "six cases per seed")
        for case in arm_cases:
            arms = {a["arm"]: a for a in case["arms"]}
            check(set(arms) == {"automl_tpe", "automl_random", "manual_default"}, "arm set")
            for name, record in arms.items():
                verify_arm(record, name, by_dataset[case["dataset"]], root, notes)
            tpe = [(t["n_estimators"], t["max_depth"]) for t in arms["automl_tpe"]["trials"]]
            rnd = [(t["n_estimators"], t["max_depth"]) for t in arms["automl_random"]["trials"]]
            notes["tpe_equals_random_trial_sequence_cases"] += tpe == rnd
            notes["cases"] += 1
        for case in sk_cases:
            verify_arm(case, "sklearn_randomized", by_dataset[case["dataset"]], root, notes)
        notes["seeds"][str(seed)] = {"protocol_sha256": sha(protocol_path), "automl_commit": arms_manifest["automl_commit"]}

    summary = read(root / "optimizer-manual-summary.json")
    rows = load_cases(root)
    check(len({(r["model"], r["seed"], r["dataset"]) for r in rows}) == 18, "18 cases")
    check(len(rows) == 18 * 5, "case-arm rows (4 declared arms + grid reference)")
    check(json.loads(json.dumps(arm_means(rows))) == summary["arm_means"], "arm means recompute")
    check(json.loads(json.dumps(paired_differences(rows))) == summary["paired_differences"], "paired differences recompute")
    result = {"schema": "2048-ml.optimizer-vs-manual-verification", "passed": True, "cases": 18, **notes}
    (root / "optimizer-manual-verification.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"optimizer-vs-manual verification passed: {json.dumps(result)}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
