#!/usr/bin/env python3
"""Verify the retained YAML-configured, fold-pruned HyperOptX smoke (2026-10-07)."""

import argparse
import hashlib
import json
from pathlib import Path

from compare_hyperopt_smoke_runs import read, without_timing


def digest(path: Path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(directory: Path):
    study = read(directory / "policy.model.study.json")
    repeat_study = read(directory / "policy-repeat.model.study.json")
    manifest = read(directory / "policy.model.manifest.json")
    repeat_manifest = read(directory / "policy-repeat.model.manifest.json")
    folds = manifest["training_configuration"]["cv_folds"]
    pruner = manifest["hyperparameter_optimization"]["pruner"]
    assert pruner["enabled"] and pruner["kind"] == "median"
    assert manifest["training_configuration"]["early_stopping_enabled"] is False
    assert manifest["training_config_sha256"] == digest(directory / "training-config.yaml")
    assert manifest["global_seed"] == 90628  # from the YAML, not a CLI flag

    trials = study["trials"]
    assert len(trials) == manifest["hyperparameter_optimization"]["n_trials"]
    pruned = [t for t in trials if t["pruned"]]
    assert pruned and len(pruned) == pruner["pruned_trials"]
    steps_run = 0
    for trial in trials:
        steps = [step for step, _ in trial["intermediate_values"]]
        assert steps == list(range(len(steps))), "steps are consecutive fold indices"
        steps_run += len(steps)
        if trial["pruned"]:
            assert len(steps) < folds, "a pruned trial stops before the last fold"
            assert trial["value"] == trial["intermediate_values"][-1][1]
        else:
            assert len(steps) == folds
    best = study["trials"][study["best_trial_idx"]]
    assert not best["pruned"]

    # Same-process-config repeat must give identical trials and model content.
    model, stable = without_timing(read(directory / "policy.model.json"), study)
    repeat_model, repeat_stable = without_timing(
        read(directory / "policy-repeat.model.json"), repeat_study
    )
    assert model == repeat_model and stable == repeat_stable
    for field in ("hyperparameter_optimization", "selected_n_estimators", "global_seed"):
        assert manifest[field] == repeat_manifest[field], field
    assert (
        manifest["held_out_evaluation"]["accuracy"]
        == repeat_manifest["held_out_evaluation"]["accuracy"]
    )

    unpruned = read(directory / "unpruned.model.study.json")
    assert not any(t["pruned"] for t in unpruned["trials"]) and len(unpruned["trials"]) == len(trials)
    unpruned_manifest = read(directory / "unpruned.model.manifest.json")
    assert unpruned_manifest["hyperparameter_optimization"]["pruner"]["enabled"] is False
    unpruned_best = unpruned["trials"][unpruned["best_trial_idx"]]["value"]

    summary = {
        "schema": "2048-ml.pruning-smoke-summary",
        "scope": "synthetic fixture; wiring and compute-saving evidence only, no model-quality inference",
        "automl_commit": manifest["automl_commit"],
        "trials": len(trials),
        "pruned_trials": len(pruned),
        "cv_folds": folds,
        "fold_fits_run": steps_run,
        "fold_fits_without_pruning": len(trials) * folds,
        "best_value": study["trials"][study["best_trial_idx"]]["value"],
        "repeat_identical_ignoring_durations": True,
        "unpruned_best_value_same_seed": unpruned_best,
        "pruned_search_found_unpruned_best": study["trials"][study["best_trial_idx"]]["value"] >= unpruned_best,
    }
    (directory / "pruning-smoke-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "directory", type=Path, nargs="?", default=Path("reports/configuration_smokes/2026-10-07")
    )
    verify(parser.parse_args().directory)
