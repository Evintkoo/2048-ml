#!/usr/bin/env python3
"""High-score pipeline (plans/10-High-Score/001-high-score-agent.md, Tasks 4-8). Resumable: every stage
skips finished outputs, and `benchmark highscore` skips finished games.

Stages: pilot | eval | oracle | repro | bc | train | eval-ml | dagger | analyze | all
Usage: scripts/run_highscore_pipeline.py --stage STAGE [--out reports/highscore/2026-12-10] [--threads 4]
"""
import argparse
import hashlib
import json
import subprocess
import sys
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

MAX_THREADS = 4
MEM_CAP_MB = 3072
T_SEED_EVAL = 9_200_000
SEED_PILOT = 9_300_000
SEED_BC = 9_400_000
SEED_DAGGER = 9_500_000  # round r uses SEED_DAGGER + r * 100_000
T_CORPUS_ROWS = 2_400_000
# Investigator 2026-12-10: keep the evaluation short; expectimax 50 games, no uncapped rollout run.
N_EVAL = {"expectimax": 50, "heuristic": 100, "random": 100}
N_ML_EVAL = 100
FIT_SEEDS = [42, 43, 44]
DAGGER_ROUNDS = 2
DAGGER_GAMES = 300
DAGGER_EPSILON = 0.1
PILOT_GAMES = 5
PILOT_MS_PER_MOVE = 25.0
PILOT_CANDIDATES = [
    {"kind": "DistinctTilesMinus", "k": 2, "min": 3},
    {"kind": "DistinctTilesMinus", "k": 3, "min": 2},
    {"kind": "Fixed", "depth": 2},
]
PROB_CUTOFF = 1e-4


def log(level, event, **fields):
    print(json.dumps({"ts": datetime.now(timezone.utc).isoformat(), "level": level, "event": event, **fields}),
          file=sys.stderr, flush=True)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def write_manifest(out, stage, paths):
    manifest = out / f"manifest-{stage}.json"
    manifest.write_text(json.dumps({
        "stage": stage, "created_utc": datetime.now(timezone.utc).isoformat(),
        "files": {str(p): sha256(p) for p in sorted(map(Path, paths)) if Path(p).exists()},
    }, indent=2))
    return manifest


def run(cmd, log_path=None, mem_cap_mb=None):
    """Run a command; optionally kill it above mem_cap_mb resident memory. Returns (exit_code, peak_mb)."""
    cmd = [str(c) for c in cmd]
    print("+", " ".join(cmd), file=sys.stderr, flush=True)
    out = open(log_path, "a") if log_path else None
    proc = subprocess.Popen(["nice", "-n", "10", *cmd], stdout=out or None, stderr=subprocess.STDOUT if out else None)
    peak = [0.0]
    killed = [False]

    def watch():
        while proc.poll() is None:
            try:
                rss = subprocess.run(["ps", "-o", "rss=", "-p", str(proc.pid)], capture_output=True, text=True).stdout
                mb = float(rss.strip() or 0) / 1024
            except (ValueError, OSError):
                mb = 0.0
            peak[0] = max(peak[0], mb)
            if mem_cap_mb and mb > mem_cap_mb:
                killed[0] = True
                proc.kill()
                return
            time.sleep(2)

    watcher = threading.Thread(target=watch, daemon=True)
    watcher.start()
    code = proc.wait()
    watcher.join(timeout=5)
    if out:
        out.close()
    if killed[0]:
        log("error", "run_failed", phase="memory_cap", peak_mb=round(peak[0]), cap_mb=mem_cap_mb)
        return 137, peak[0]
    return code, peak[0]


def check(code, phase):
    if code != 0:
        log("error", "run_failed", phase=phase, exit_code=code)
        sys.exit(1)


class Pipeline:
    def __init__(self, args):
        self.out = args.out
        self.bin = args.bin.resolve()
        self.threads = args.threads
        self.tune_trials = args.tune_trials
        self.out.mkdir(parents=True, exist_ok=True)

    # ---------------------------------------------------------------- helpers
    def search_config_path(self):
        """Expectimax settings of the high-score agent."""
        return self.out / "search-config.json"

    def teacher_config_path(self):
        """Expectimax settings that label imitation and DAgger corpora (and shadow ML games)."""
        return self.out / "teacher-config.json"

    def highscore(self, agent, n, seed, out_csv, trace=None, threads=None, extra=(), log_name=None, config=None):
        cmd = [self.bin, "benchmark", "highscore", "--agent", agent, "--n-games", n, "--seed", seed,
               "--threads", threads or self.threads, "--output", out_csv, *extra]
        if trace:
            cmd += ["--trace", trace]
        config = config or self.search_config_path()
        if config.exists():
            cmd += ["--search-config", config]
        code, _ = run(cmd, log_name or Path(out_csv).with_suffix(".log"))
        check(code, f"highscore:{agent}")

    @staticmethod
    def read_games(csv_path):
        import csv
        with open(csv_path) as f:
            return list(csv.DictReader(f))

    # ---------------------------------------------------------------- stages
    def pilot(self):
        frozen = self.out / "frozen-thresholds.json"
        if frozen.exists():
            log("info", "stage_skipped", stage="pilot", reason="frozen-thresholds.json exists")
            return
        pilot_dir = self.out / "pilot"
        pilot_dir.mkdir(exist_ok=True)
        results = []
        chosen = None
        for i, rule in enumerate(PILOT_CANDIDATES):
            cfg = {"prob_cutoff": PROB_CUTOFF, "depth_rule": rule, "spawn_prob_4": 0.1}
            cfg_path = pilot_dir / f"candidate-{i}.json"
            cfg_path.write_text(json.dumps(cfg))
            out_csv = pilot_dir / f"candidate-{i}.csv"
            code, _ = run([self.bin, "benchmark", "highscore", "--agent", "expectimax", "--n-games", PILOT_GAMES,
                           "--seed", SEED_PILOT, "--threads", self.threads, "--output", out_csv,
                           "--search-config", cfg_path], pilot_dir / f"candidate-{i}.log")
            check(code, "pilot")
            games = self.read_games(out_csv)
            moves = sum(int(g["move_count"]) for g in games)
            ms = sum(int(g["ms"]) for g in games)
            ms_per_move = ms / max(moves, 1)
            scores = [int(g["score"]) for g in games]
            results.append({"candidate": i, "config": cfg, "ms_per_move": ms_per_move,
                            "mean_score": sum(scores) / len(scores), "max_tiles": [int(g["max_tile"]) for g in games]})
            log("info", "pilot_candidate", candidate=i, ms_per_move=round(ms_per_move, 2), mean_score=results[-1]["mean_score"])
            if ms_per_move <= PILOT_MS_PER_MOVE:
                chosen = cfg
                break
        if chosen is None:
            chosen = results[-1]["config"]
            log("info", "pilot_fallback", reason="no candidate within budget; using the cheapest")
        self.search_config_path().write_text(json.dumps(chosen))
        frozen.write_text(json.dumps({
            "frozen_utc": datetime.now(timezone.utc).isoformat(),
            "rule": f"first candidate with ms/move <= {PILOT_MS_PER_MOVE} over {PILOT_GAMES} games (seed {SEED_PILOT})",
            "T_PROB_CUTOFF": chosen["prob_cutoff"], "T_DEPTH_RULE": chosen["depth_rule"],
            "pilot": results}, indent=2))
        write_manifest(self.out, "pilot", [frozen, self.search_config_path(), *pilot_dir.iterdir()])

    def eval(self):
        if not self.search_config_path().exists():
            log("error", "run_failed", phase="eval", reason="pilot not frozen")
            sys.exit(1)
        d = self.out / "eval"
        d.mkdir(exist_ok=True)
        outputs = []
        for agent, n in N_EVAL.items():
            csv_path, trace = d / f"{agent}.csv", d / f"{agent}.jsonl"
            self.highscore(agent, n, T_SEED_EVAL, csv_path, trace)
            outputs += [csv_path, trace]
        write_manifest(self.out, "eval", outputs)

    def oracle(self):
        d = self.out / "eval"
        results = {}
        for trace in sorted(d.glob("*.jsonl")):
            proc = subprocess.run(["python3", "scripts/game_oracle.py", "replay", str(trace)], capture_output=True, text=True)
            summary = json.loads(proc.stdout.strip().splitlines()[-1]) if proc.stdout.strip() else {}
            results[trace.name] = {"exit_code": proc.returncode, "summary": summary,
                                   "mismatches": proc.stderr.strip().splitlines()[:20]}
            log("info" if proc.returncode == 0 else "error", "oracle_replay", trace=trace.name,
                exit_code=proc.returncode, problems=summary.get("problems"))
        (self.out / "oracle-replay.json").write_text(json.dumps(results, indent=2))
        if any(r["exit_code"] != 0 for r in results.values()):
            sys.exit(1)

    def repro(self):
        d = self.out / "repro"
        d.mkdir(exist_ok=True)
        self.highscore("expectimax", 3, T_SEED_EVAL, d / "expectimax.csv", d / "expectimax.jsonl")
        first = {json.loads(l)["game_id"]: json.loads(l) for l in open(self.out / "eval" / "expectimax.jsonl")}
        again = {json.loads(l)["game_id"]: json.loads(l) for l in open(d / "expectimax.jsonl")}
        verdict = {str(g): first.get(g) == again[g] for g in sorted(again)}
        (self.out / "repro.json").write_text(json.dumps({"identical": verdict}, indent=2))
        log("info", "repro_check", identical=verdict)
        if not all(verdict.values()):
            sys.exit(1)

    # ---------------------------------------------------------------- imitation
    def corpus_dir(self, name):
        return Path("data/raw") / f"highscore-{name}"

    def bc(self):
        """Behaviour-cloning corpus: boards from expectimax games, labelled by expectimax (its own moves)."""
        d = self.corpus_dir("bc")
        final = d / "training.csv"
        if final.exists():
            log("info", "stage_skipped", stage="bc")
            return
        d.mkdir(parents=True, exist_ok=True)
        teacher = json.loads(self.teacher_config_path().read_text())
        pilot = json.loads((self.out / "frozen-thresholds.json").read_text())["pilot"]
        match = [c for c in pilot if c["config"]["depth_rule"] == teacher["depth_rule"]]
        games_csv = self.out / "pilot" / f"candidate-{match[0]['candidate']}.csv"
        pilot_games = self.read_games(games_csv)
        mean_moves = sum(int(g["move_count"]) for g in pilot_games) / len(pilot_games)
        n_games = max(1, int(T_CORPUS_ROWS / mean_moves * 1.1) + 2)
        raw = d / "raw.csv"
        self.highscore("expectimax", n_games, SEED_BC, d / "games.csv", config=self.teacher_config_path(),
                       extra=["--relabel-output", raw], log_name=d / "collect.log")
        truncate_corpus([(raw, raw.with_suffix(".metadata.csv"), 0)], final, T_CORPUS_ROWS)
        self.validate(final)
        write_manifest(d, "bc", [final, final.with_suffix(".metadata.csv"), d / "games.csv"])

    def validate(self, csv_path):
        code, _ = run([self.bin, "data-collector", "validate", "--input", csv_path], csv_path.with_suffix(".validate.log"))
        check(code, "validate")

    def train_round(self, round_name, corpus):
        mdir = self.out / "models"
        mdir.mkdir(exist_ok=True)
        for seed in FIT_SEEDS:
            model = mdir / f"{round_name}-s{seed}.json"
            if model.exists():
                continue
            extra = ["--tune-trials", self.tune_trials] if self.tune_trials else []
            code, peak = run([self.bin, "train", "--data", corpus, "--metadata", corpus.with_suffix(".metadata.csv"),
                              "--model", "random_forest", "--seed", seed, "--output", model, *extra],
                             mdir / f"{round_name}-s{seed}.log", mem_cap_mb=MEM_CAP_MB)
            log("info", "train_done", round=round_name, seed=seed, peak_mb=round(peak), exit_code=code)
            check(code, f"train:{round_name}:{seed}")

    def eval_round(self, round_name):
        d = self.out / "eval-ml"
        d.mkdir(exist_ok=True)
        for seed in FIT_SEEDS:
            model = self.out / "models" / f"{round_name}-s{seed}.json"
            stem = d / f"{round_name}-s{seed}"
            self.highscore("model", N_ML_EVAL, T_SEED_EVAL, stem.with_suffix(".csv"), stem.with_suffix(".jsonl"),
                           threads=1, extra=["--model", model, "--shadow-expectimax"],
                           config=self.teacher_config_path())

    def best_seed(self, round_name):
        best = None
        for seed in FIT_SEEDS:
            games = self.read_games(self.out / "eval-ml" / f"{round_name}-s{seed}.csv")
            mean = sum(int(g["score"]) for g in games) / len(games)
            if best is None or mean > best[1]:
                best = (seed, mean)
        return best[0]

    def train(self):
        self.train_round("bc", self.corpus_dir("bc") / "training.csv")

    def eval_ml(self):
        self.eval_round("bc")

    def dagger(self):
        previous_round, previous_corpus = "bc", self.corpus_dir("bc") / "training.csv"
        for r in range(1, DAGGER_ROUNDS + 1):
            name = f"dagger{r}"
            d = self.corpus_dir(name)
            d.mkdir(parents=True, exist_ok=True)
            corpus = d / "training.csv"
            if not corpus.exists():
                seed = self.best_seed(previous_round)
                model = self.out / "models" / f"{previous_round}-s{seed}.json"
                new = d / "new.csv"
                self.highscore("model", DAGGER_GAMES, SEED_DAGGER + r * 100_000, d / "games.csv", threads=1,
                               extra=["--model", model, "--epsilon", DAGGER_EPSILON, "--relabel-output", new],
                               log_name=d / "collect.log", config=self.teacher_config_path())
                # Oldest data first; keep the newest games when capping. Game ids are offset per round.
                truncate_corpus([(previous_corpus, previous_corpus.with_suffix(".metadata.csv"), None),
                                 (new, new.with_suffix(".metadata.csv"), r * 1_000_000)],
                                corpus, T_CORPUS_ROWS, keep="newest")
                self.validate(corpus)
                write_manifest(d, name, [corpus, corpus.with_suffix(".metadata.csv"), d / "games.csv"])
            self.train_round(name, corpus)
            self.eval_round(name)
            previous_round, previous_corpus = name, corpus

    def analyze(self):
        d = self.out
        traces = [f"{a}={d / 'eval' / (a + '.jsonl')}" for a in N_EVAL]
        for p in sorted((d / "eval-ml").glob("*.jsonl")):
            traces.append(f"{p.stem}={p}")
        cmd = ["python3", "scripts/analyze_agent_behavior.py", "--out-dir", d / "behavior", "--best", "expectimax"]
        for t in traces:
            cmd += ["--trace", t]
        code, _ = run(cmd, d / "behavior.log")
        check(code, "analyze")


def truncate_corpus(parts, final, cap, keep="oldest"):
    """Concatenate (csv, metadata, game_id_offset) parts in order, keep whole games up to `cap` rows, and
    write `final` + metadata ordered by (game_id, move_index) with row_index renumbered.
    keep='oldest' keeps the lowest game ids of the first parts; 'newest' drops from the start instead.
    An offset of None keeps game ids as they are."""
    import pandas as pd
    frames = []
    for csv_path, meta_path, offset in parts:
        data = pd.read_csv(csv_path)
        meta = pd.read_csv(meta_path)
        if len(data) != len(meta):
            raise ValueError(f"{csv_path}: {len(data)} rows but metadata has {len(meta)}")
        if offset:
            meta["game_id"] = meta["game_id"] + offset
        frames.append((data, meta))
    data = pd.concat([f[0] for f in frames], ignore_index=True)
    meta = pd.concat([f[1] for f in frames], ignore_index=True)
    order = meta.sort_values(["game_id", "move_index"], kind="stable").index
    data, meta = data.loc[order].reset_index(drop=True), meta.loc[order].reset_index(drop=True)
    sizes = meta.groupby("game_id", sort=True).size()
    games = list(sizes.index) if keep == "oldest" else list(reversed(sizes.index))
    kept, total = [], 0
    for g in games:
        if total + sizes[g] > cap:
            break
        kept.append(g)
        total += sizes[g]
    mask = meta["game_id"].isin(set(kept))
    data, meta = data[mask].reset_index(drop=True), meta[mask].reset_index(drop=True)
    meta["row_index"] = range(len(meta))
    final.parent.mkdir(parents=True, exist_ok=True)
    data.to_csv(final, index=False, float_format="%.17f")
    meta.to_csv(final.with_suffix(".metadata.csv"), index=False)
    log("info", "corpus_written", path=str(final), rows=len(data), games=len(kept))
    return len(data)


def main(argv=None):
    p = argparse.ArgumentParser()
    p.add_argument("--stage", required=True,
                   choices=["pilot", "eval", "oracle", "repro", "bc", "train", "eval-ml", "dagger", "analyze", "all"])
    p.add_argument("--out", type=Path, default=Path("reports/highscore/2026-12-10"))
    p.add_argument("--bin", type=Path, default=Path("target/diag/release/game2048-ml"))
    p.add_argument("--threads", type=int, default=MAX_THREADS)
    p.add_argument("--tune-trials", type=int, default=0, help="0 = fixed RandomForest defaults")
    args = p.parse_args(argv)
    if not 1 <= args.threads <= MAX_THREADS:
        log("error", "run_failed", phase="preflight", reason=f"threads > {MAX_THREADS}" if args.threads > MAX_THREADS else "threads < 1")
        return 2
    pipe = Pipeline(args)
    stages = ["pilot", "eval", "oracle", "repro", "bc", "train", "eval-ml", "dagger", "analyze"] if args.stage == "all" else [args.stage]
    for stage in stages:
        log("info", "stage_start", stage=stage)
        getattr(pipe, stage.replace("-", "_"))()
        log("info", "stage_end", stage=stage)
    return 0


if __name__ == "__main__":
    sys.exit(main())
