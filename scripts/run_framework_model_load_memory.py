#!/usr/bin/env python3
"""Measure persistent loaded-model RSS growth: one fresh process per saved model, repeated."""

import argparse
import json
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--models-dir", type=Path, default=Path("reports/framework_validation/model-memory-isolated-2026-09-30"))
parser.add_argument("--output", type=Path, default=Path("reports/framework_validation/model-load-memory-2026-10-07.json"))
parser.add_argument("--repeats", type=int, default=5)
args = parser.parse_args()
if args.output.exists():
    raise SystemExit(f"refusing to overwrite {args.output}")
binary = Path("target/debug/game2048-ml").resolve()
rows = []
for model in sorted(args.models_dir.rglob("*.model.json")):
    runs = [json.loads(subprocess.run([str(binary), "framework-model-memory", "--model-path", str(model)],
                                      check=True, text=True, capture_output=True).stdout)
            for _ in range(args.repeats)]
    inc = sorted(r["load_incremental_rss_bytes"] for r in runs)
    rows.append({"model": str(model), "file_bytes": runs[0]["model_file_bytes"],
                 "load_incremental_rss_bytes": inc, "median": inc[len(inc) // 2]})
args.output.write_text(json.dumps({"protocol": "RSS before/after TrainEngine::load in a fresh debug-build process; "
    "sysinfo RSS; includes allocator retention from parsing JSON", "repeats": args.repeats, "cases": rows}, indent=2))
for r in rows:
    print(f"{Path(r['model']).name:60} file={r['file_bytes']:>10} median_rss_delta={r['median']:>11}")
