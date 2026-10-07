#!/usr/bin/env python3
"""Arm (d) of the optimizer-vs-manual comparison: RandomizedSearchCV(n_iter=6).

Consumes the same matched-search protocol as the AutoML arms, selects on the same
inner validation rows through a PredefinedSplit, then refits the best parameters
on the AutoML model-training rows and scores the outer test rows once.
"""

import argparse
import csv
import hashlib
import json
import platform
import subprocess
import sys
import time
from pathlib import Path

import joblib
import numpy as np
import scipy
import sklearn
import threadpoolctl
from sklearn.metrics import accuracy_score, confusion_matrix, f1_score
from sklearn.model_selection import PredefinedSplit, RandomizedSearchCV
from threadpoolctl import threadpool_limits

from run_sklearn_framework_baseline import digest, inner_training_rows, load_dataset
from run_sklearn_matched_grid_search import classifier

N_ITER = 6
# The same value lists as MATCHED_GRID's Cartesian product in the Rust runner.
PARAM_DISTRIBUTIONS = {"n_estimators": [16, 32, 64], "max_depth": [4, 8]}


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.strip()


def run(protocol_path: Path, data_dir: Path, output_dir: Path):
    if output_dir.exists():
        raise SystemExit(f"refusing to overwrite {output_dir}")
    protocol = json.loads(protocol_path.read_text())
    output_dir.mkdir(parents=True)
    results = []
    with threadpool_limits(limits=1):
        pools = threadpoolctl.threadpool_info()
        for dataset_protocol in protocol["datasets"]:
            name = dataset_protocol["dataset"]
            source_path, rows = load_dataset(name, data_dir)
            if hashlib.sha256(source_path.read_bytes()).hexdigest() != dataset_protocol["source_sha256"]:
                raise ValueError(f"dataset source digest changed: {name}")
            by_id = {row_id: (features, label) for row_id, features, label in rows}
            fit_ids = dataset_protocol["inner_fit_source_rows"]
            # AutoML holds back part of its fit rows internally; train sklearn on the
            # rows AutoML actually trains on so both implementations see the same data.
            model_ids = dataset_protocol["model_training_source_rows"]
            validation_ids = dataset_protocol["inner_validation_source_rows"]
            test_ids = dataset_protocol["outer_test_source_rows"]
            if inner_training_rows(
                rows, dataset_protocol["outer_train_source_rows"], dataset_protocol["validation_fraction"]
            ) != fit_ids:
                raise ValueError(f"protocol fit rows differ from the shared split rule: {name}")
            if inner_training_rows(rows, fit_ids, dataset_protocol["validation_fraction"]) != model_ids:
                raise ValueError(f"protocol model-training rows differ from the shared rule: {name}")
            if set(test_ids) & (set(fit_ids) | set(validation_ids)):
                raise ValueError(f"outer test rows overlap selection rows: {name}")

            def arrays(ids):
                x = np.asarray([by_id[i][0] for i in ids], dtype=np.float64)
                y = np.asarray([by_id[i][1] for i in ids], dtype=np.int64)
                return x, y

            x_fit, y_fit = arrays(model_ids)
            x_val, y_val = arrays(validation_ids)
            x_test, y_test = arrays(test_ids)
            x_all = np.vstack([x_fit, x_val])
            y_all = np.concatenate([y_fit, y_val])
            test_fold = np.concatenate([-np.ones(len(model_ids), int), np.zeros(len(validation_ids), int)])
            labels = list(range(len(dataset_protocol["class_labels"])))
            dataset_offset = 0 if name == "iris" else 1 if name == "wine" else 2

            for model_index, model_name in enumerate(protocol["models"]):
                seed = protocol["seed"] + dataset_offset + (model_index + 1) * 1000
                started = time.perf_counter()
                search = RandomizedSearchCV(
                    classifier(model_name, 32, 8, seed),
                    PARAM_DISTRIBUTIONS,
                    n_iter=N_ITER,
                    scoring="accuracy",
                    cv=PredefinedSplit(test_fold),
                    refit=False,
                    random_state=seed,
                    n_jobs=1,
                )
                search.fit(x_all, y_all)
                best = search.best_params_
                model = classifier(model_name, best["n_estimators"], best["max_depth"], seed)
                model.fit(x_fit, y_fit)
                search_wall = time.perf_counter() - started

                cv = search.cv_results_
                trials = [
                    {
                        "trial": i,
                        "n_estimators": int(cv["param_n_estimators"][i]),
                        "max_depth": int(cv["param_max_depth"][i]),
                        "validation_accuracy": float(cv["mean_test_score"][i]),
                        "fit_and_validation_predict_seconds": float(
                            cv["mean_fit_time"][i] + cv["mean_score_time"][i]
                        ),
                    }
                    for i in range(len(cv["params"]))
                ]
                predicted = model.predict(x_test).astype(np.int64)
                case_dir = output_dir / name / model_name / "sklearn_randomized"
                case_dir.mkdir(parents=True)
                predictions_path = case_dir / "predictions.csv"
                with predictions_path.open("w", newline="") as stream:
                    writer = csv.writer(stream, lineterminator="\n")
                    writer.writerow(["source_row", "actual_label", "predicted_label"])
                    writer.writerows(zip(test_ids, y_test.tolist(), predicted.tolist()))
                joblib.dump(model, case_dir / "model.joblib")
                results.append(
                    {
                        "dataset": name,
                        "model": model_name,
                        "seed": seed,
                        "arm": "sklearn_randomized",
                        "trials_used": len(trials),
                        "fits_run": len(trials) + 1,
                        "unique_configurations": len({(t["n_estimators"], t["max_depth"]) for t in trials}),
                        "trials": trials,
                        "selected_configuration": {
                            **{k: int(v) for k, v in best.items()},
                            "validation_accuracy": float(cv["mean_test_score"][search.best_index_]),
                        },
                        "search_wall_seconds": search_wall,
                        "outer_test": {
                            "n_rows": len(test_ids),
                            "accuracy": float(accuracy_score(y_test, predicted)),
                            "macro_f1": float(
                                f1_score(y_test, predicted, labels=labels, average="macro", zero_division=0)
                            ),
                            "confusion_matrix": confusion_matrix(y_test, predicted, labels=labels).tolist(),
                            "predictions_file": str(predictions_path),
                            "predictions_sha256": digest(predictions_path),
                        },
                    }
                )

    results_path = output_dir / "sklearn-randomized-results.json"
    results_path.write_text(json.dumps(results, indent=2) + "\n")
    manifest = {
        "schema": "2048-ml.optimizer-vs-manual-sklearn-arm",
        "schema_version": 1,
        "created_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_revision": git("rev-parse", "HEAD"),
        "runner_sha256": digest(Path(__file__).resolve()),
        "protocol_file": str(protocol_path),
        "protocol_sha256": digest(protocol_path),
        "results_file": str(results_path),
        "results_sha256": digest(results_path),
        "n_iter": N_ITER,
        "param_distributions": PARAM_DISTRIBUTIONS,
        "python": sys.version,
        "platform": platform.platform(),
        "packages": {
            "scikit_learn": sklearn.__version__,
            "numpy": np.__version__,
            "scipy": scipy.__version__,
            "joblib": joblib.__version__,
            "threadpoolctl": threadpoolctl.__version__,
        },
        "thread_limit": 1,
        "threadpools": pools,
        "successful_cases": len(results),
    }
    (output_dir / "sklearn-randomized-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"sklearn randomized-search artifacts written to {output_dir}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--protocol", type=Path, required=True)
    parser.add_argument("--data-dir", type=Path, default=Path("data/framework_validation"))
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    run(args.protocol, args.data_dir, args.output_dir)
