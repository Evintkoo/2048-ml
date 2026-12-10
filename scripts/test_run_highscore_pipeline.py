"""Tests for scripts/run_highscore_pipeline.py. Run: python3 -m unittest scripts/test_run_highscore_pipeline.py"""
import hashlib
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run_highscore_pipeline as rhp  # noqa: E402

REPO = Path(__file__).resolve().parent.parent


def write_corpus(dir_, name, games):
    """games: {game_id: n_rows}; feature columns are 17 zeros, action cycles 0..3."""
    header = ",".join([f"grid_{i}" for i in range(16)] + ["score_normalized", "action"])
    data, meta = [header], ["row_index,game_id,move_index,score"]
    row = 0
    for gid, n in games.items():
        for m in range(n):
            data.append(",".join(["0"] * 17 + [str(m % 4)]))
            meta.append(f"{row},{gid},{m},{m * 4}")
            row += 1
    csv = dir_ / f"{name}.csv"
    csv.write_text("\n".join(data) + "\n")
    csv.with_suffix(".metadata.csv").write_text("\n".join(meta) + "\n")
    return csv


class ThreadCap(unittest.TestCase):
    def test_threads_above_four_are_refused(self):  # F6 / T-RUN-THREADCAP
        err = io.StringIO()
        with redirect_stderr(err):
            code = rhp.main(["--stage", "pilot", "--threads", "5", "--out", tempfile.mkdtemp()])
        self.assertEqual(code, 2)
        event = json.loads(err.getvalue().strip().splitlines()[-1])
        self.assertEqual((event["event"], event["phase"]), ("run_failed", "preflight"))
        self.assertIn("threads > 4", event["reason"])


class Manifest(unittest.TestCase):
    def test_manifest_lists_sha256_of_outputs(self):  # T-RUN-MANIFEST
        d = Path(tempfile.mkdtemp())
        a = d / "a.txt"
        a.write_text("hello")
        m = rhp.write_manifest(d, "x", [a, d / "missing.txt"])
        files = json.loads(m.read_text())["files"]
        self.assertEqual(files, {str(a): hashlib.sha256(b"hello").hexdigest()})


class Corpus(unittest.TestCase):
    def test_keep_oldest_caps_at_whole_games(self):  # T-CORPUS-ROWS
        d = Path(tempfile.mkdtemp())
        part = write_corpus(d, "p", {2: 3, 0: 4, 1: 5})
        final = d / "out" / "training.csv"
        with redirect_stderr(io.StringIO()):
            rows = rhp.truncate_corpus([(part, part.with_suffix(".metadata.csv"), 0)], final, cap=10)
        self.assertEqual(rows, 9)  # games 0 (4) + 1 (5); game 2 (3) would exceed 10
        meta = final.with_suffix(".metadata.csv").read_text().splitlines()[1:]
        self.assertEqual([int(l.split(",")[1]) for l in meta], [0] * 4 + [1] * 5)
        self.assertEqual([int(l.split(",")[0]) for l in meta], list(range(9)))

    def test_dagger_aggregate_keeps_newest_and_offsets_ids(self):  # T-DAGGER-AGG
        d = Path(tempfile.mkdtemp())
        old = write_corpus(d, "old", {0: 4, 1: 4})
        new = write_corpus(d, "new", {0: 3, 1: 3})
        final = d / "agg" / "training.csv"
        with redirect_stderr(io.StringIO()):
            rows = rhp.truncate_corpus([(old, old.with_suffix(".metadata.csv"), None),
                                        (new, new.with_suffix(".metadata.csv"), 1_000_000)],
                                       final, cap=10, keep="newest")
        meta = final.with_suffix(".metadata.csv").read_text().splitlines()[1:]
        games = sorted({int(l.split(",")[1]) for l in meta})
        self.assertEqual(games, [1, 1_000_000, 1_000_001])  # newest 3+3, then old game 1 (4) = 10
        self.assertEqual(rows, 10)
        header = final.read_text().splitlines()[0]
        self.assertTrue(header.endswith("score_normalized,action"))

    def test_metadata_mismatch_is_refused(self):
        d = Path(tempfile.mkdtemp())
        part = write_corpus(d, "p", {0: 3})
        meta = part.with_suffix(".metadata.csv")
        meta.write_text("\n".join(meta.read_text().splitlines()[:-1]) + "\n")
        with self.assertRaises(ValueError):
            rhp.truncate_corpus([(part, meta, 0)], d / "f.csv", cap=10)


class Mirror(unittest.TestCase):
    def test_new_sources_have_tests(self):  # T-MIRROR
        for script in ["run_highscore_pipeline.py", "analyze_agent_behavior.py"]:
            self.assertTrue((REPO / "scripts" / f"test_{script}").exists(), script)
        for rs in (REPO / "src" / "search").glob("*.rs"):
            if rs.name == "mod.rs":
                continue
            self.assertIn("#[cfg(test)]", rs.read_text(), rs.name)
        self.assertIn("#[cfg(test)]", (REPO / "src" / "highscore.rs").read_text())


if __name__ == "__main__":
    unittest.main()
