#!/usr/bin/env python3
"""RQ2 replication (declared in 03-hypotheses.md section 13): fresh clone, separate build, thread counts 1 and 8.

Same host and same author: this is a clean-environment rebuild, NOT an independent replication.
Compares prediction-file SHA-256 of framework-validate against the retained runs.
"""
import argparse, hashlib, json, os, subprocess, sys
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument("--workdir", type=Path, required=True, help="empty directory for the clone")
p.add_argument("--out", type=Path, default=Path("reports/framework_validation/clean-clone-replication-2026-10-07.json"))
a = p.parse_args()
root = Path.cwd().resolve()
head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
automl_url = str(root / "automl")
clone = a.workdir.resolve() / "clone"
if clone.exists():
    sys.exit(f"refusing to reuse {clone}")
def sh(cmd, cwd=None, env=None):
    subprocess.run(cmd, cwd=cwd, check=True, env=env)
sh(["git", "clone", "-q", str(root), str(clone)])
sh(["git", "-c", "protocol.file.allow=always", "-c", f"submodule.automl.url={automl_url}", "submodule", "update", "--init", "--recursive"], cwd=clone)
sh(["cargo", "build", "--release", "-j2"], cwd=clone)
binary = clone / "target/release/game2048-ml"
sha = lambda f: hashlib.sha256(f.read_bytes()).hexdigest()
retained = {42: root / "reports/framework_validation/pinned-82d8483-run-1", 2026: root / "reports/framework_validation/pinned-82d8483-seed2026-run-1"}
rows, ok = [], True
for seed, ref in retained.items():
    for threads in ("1", "8"):
        outdir = a.workdir.resolve() / f"seed{seed}-t{threads}"
        sh([str(binary), "framework-validate", "--data-dir", str(root / "data/framework_validation"), "--output-dir", str(outdir),
            "--seed", str(seed)], cwd=clone, env={**os.environ, "RAYON_NUM_THREADS": threads})
        for pred in sorted(ref.glob("*.predictions.csv")):
            new = outdir / pred.name
            match = new.exists() and sha(new) == sha(pred)
            ok &= match
            rows.append({"seed": seed, "threads": threads, "file": pred.name, "match": match})
result = {"clone_commit": head, "all_match": ok, "n_files": len(rows), "n_match": sum(r["match"] for r in rows),
          "caveat": "same host, same author, clean rebuild; not an independent replication", "rows": rows}
a.out.write_text(json.dumps(result, indent=2))
print(f"{result['n_match']}/{result['n_files']} prediction files identical; all_match={ok}")
