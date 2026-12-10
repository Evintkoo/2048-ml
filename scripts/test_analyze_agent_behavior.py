"""Tests for scripts/analyze_agent_behavior.py. Run from the repo root:
    python3 -m unittest scripts/test_analyze_agent_behavior.py
Fixtures are built here with the oracle's `move` (so every step replays) and
mirrored to tests/fixtures/traces/*.jsonl by `python3 scripts/test_analyze_agent_behavior.py --write-fixtures`.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import game_oracle  # noqa: E402
import analyze_agent_behavior as aab  # noqa: E402

SCRIPT = os.path.join(HERE, "analyze_agent_behavior.py")
FIXDIR = os.path.join(ROOT, "tests", "fixtures", "traces")
UP, DOWN, LEFT, RIGHT = 0, 1, 2, 3


def build_game(initial, moves, seed=1, ended_by="move_cap", teacher=None, explored=()):
    """moves: list of (action, spawn_index, spawn_value). Replays through the oracle."""
    board, score, steps = list(initial), 0, []
    for k, (a, si, sv) in enumerate(moves):
        mask = game_oracle.mask(board)
        after, gain, changed = game_oracle.move(board, a)
        assert changed, f"illegal move {k}"
        assert after[si] == 0, f"spawn into occupied cell at step {k}"
        score += gain
        spawned = list(after)
        spawned[si] = sv
        step = {"action": a, "mask_before": mask, "after_move": after, "gain": gain, "score": score,
                "spawn_index": si, "spawn_value": sv, "after_spawn": spawned,
                "game_over_after": game_oracle.is_terminal(spawned)}
        if teacher is not None:
            step["teacher_action"] = teacher[k]
        if k in explored:
            step["explored"] = True
        steps.append(step)
        board = spawned
    reason = {"terminal": "game_over", "move_cap": "move_limit"}[ended_by]
    return {"seed": seed, "game_id": seed, "agent": "t", "initial": list(initial), "steps": steps,
            "final_score": score, "final_board": board, "ended_by": ended_by, "end_reason": reason,
            "max_tile": max(board), "move_count": len(moves)}


def one_step(initial, seed=1):
    """Single-step game; action = first legal one (Up, Down, Left, Right), spawn a 2 in the first empty cell."""
    a = next(x for x in range(4) if game_oracle.move(initial, x)[2])
    after = game_oracle.move(initial, a)[0]
    return build_game(initial, [(a, after.index(0), 2)], seed=seed)


def z(**cells):
    b = [0] * 16
    for k, v in cells.items():
        b[int(k[1:])] = v
    return b


# Lost game: 25 steps, ends terminal (found by seeded random play from a crowded board).
LOST_INIT = [4, 8, 4, 8, 8, 4, 8, 4, 0, 0, 0, 0, 0, 0, 0, 2]
LOST_MOVES = [(1, 6, 2), (2, 7, 2), (3, 9, 2), (0, 13, 2), (1, 5, 2), (0, 12, 2), (2, 13, 2), (1, 0, 2),
              (3, 8, 2), (0, 14, 2), (3, 0, 2), (2, 7, 4), (0, 10, 4), (2, 14, 2), (2, 10, 2), (3, 13, 2),
              (3, 9, 2), (1, 5, 2), (0, 12, 2), (0, 13, 2), (3, 12, 2), (1, 4, 2), (0, 13, 4), (1, 0, 2),
              (0, 12, 2)]


def lost_game():
    return build_game(LOST_INIT, LOST_MOVES, seed=7, ended_by="terminal")


def share_game():
    # [2@0, 2@15]: Up (15->3), Left (row0 2+2 merge), Left, Right. Spawns chosen to keep every move legal.
    init = z(c0=2, c15=2)
    return build_game(init, [(UP, 8, 2), (LEFT, 5, 2), (LEFT, 15, 2), (RIGHT, 0, 2)], seed=2)


def reach_game():
    init = [128, 128, 0, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    return build_game(init, [(LEFT, 15, 2), (UP, 14, 2)], seed=3)


def disagreement_game():
    init = [128, 128, 0, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    # step0 board max 128 -> phase "<256"; steps 1..3 boards have max 256/512 -> phases "256","256","512"?
    return build_game(init, [(LEFT, 15, 2), (UP, 12, 2), (DOWN, 0, 2), (RIGHT, 1, 2)], seed=4,
                      teacher=[LEFT, DOWN, UP, RIGHT], explored={2})


def write_jsonl(path, games, extra_lines=None):
    with open(path, "w") as f:
        for g in games:
            f.write(json.dumps(g) + "\n")
        for line in extra_lines or []:
            f.write(line + "\n")


def run_cli(args):
    p = subprocess.run([sys.executable, SCRIPT] + args, capture_output=True, text=True, cwd=ROOT)
    return p


def last_json(stderr):
    return [json.loads(l) for l in stderr.strip().splitlines() if l.strip()][-1]


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = self.tmp.name

    def analyse(self, games, name="a", extra=()):
        trace = os.path.join(self.dir, f"{name}.jsonl")
        write_jsonl(trace, games)
        out = os.path.join(self.dir, "out")
        p = run_cli(["--trace", f"{name}={trace}", "--out-dir", out, "--no-figures", *extra])
        self.assertEqual(p.returncode, 0, p.stderr)
        with open(os.path.join(out, "behavior.json")) as f:
            return json.load(f)[name], out


class TestMetrics(Base):
    def test_move_share(self):
        # actions Up, Left, Left, Right over 4 decisions -> 1/4, 0, 2/4, 1/4 for Up, Down, Left, Right
        m, _ = self.analyse([share_game()])
        self.assertEqual(m["moves"], 4)
        self.assertEqual(m["move_share"], {"Up": 0.25, "Down": 0.0, "Left": 0.5, "Right": 0.25})

    def test_max_tile_position(self):
        # decision boards: max 4 at idx 0 (corner), 4 at idx 1 (edge), 4 at idx 5 (interior)
        games = [one_step(z(c0=4, c14=2), 1), one_step(z(c1=4, c14=2), 2), one_step(z(c5=4, c14=2), 3)]
        m, _ = self.analyse(games)
        pos = m["max_tile_position"]
        for k in ("corner", "edge", "interior"):
            self.assertAlmostEqual(pos[k], 1 / 3)
        cells = m["max_tile_cell_share"]
        self.assertAlmostEqual(cells[0], 1 / 3)
        self.assertAlmostEqual(cells[1], 1 / 3)
        self.assertAlmostEqual(cells[5], 1 / 3)
        self.assertAlmostEqual(sum(cells), 1.0)

    def test_corner_stickiness(self):
        # game A: max 4 at idx 0, move Right sends it to idx 3 (corner, different cell) -> not sticky
        # game B: max 4 at idx 0, other tile 2 at idx 5; move Down moves the 2 only? 2@5 Down -> 13; 4@0 Down -> 12.
        # Use Left instead: 4@0 stays, 2@5 -> 4: board keeps max 4 at idx 0 (first max) -> sticky
        a = build_game(z(c0=4, c14=2), [(RIGHT, 0, 2)], seed=1)
        b = build_game(z(c0=4, c5=2), [(LEFT, 15, 2)], seed=2)
        m, _ = self.analyse([a, b])
        self.assertEqual(m["corner_stickiness"], 0.5)

    def test_monotonicity(self):
        A = [2, 4, 8, 16, 16, 8, 4, 2, 2, 8, 4, 0, 0, 0, 0, 0]
        B = z(c5=2)
        # A rows: [2,4,8,16] mono, [16,8,4,2] mono, [2,8,4,0] exps 1,3,2,0 no, [0,0,0,0] mono -> 3
        # A cols: c0 [2,16,2,0] no, c1 [4,8,8,0] no, c2 [8,4,4,0] yes, c3 [16,2,0,0] yes -> 2 ; 5/8
        # B: single 2 at idx 5: row1 [0,2,0,0] no, col1 [0,2,0,0] no, other 6 lines mono -> 6/8
        self.assertAlmostEqual(aab.board_monotonicity(A), 5 / 8)
        self.assertAlmostEqual(aab.board_monotonicity(B), 6 / 8)
        m, _ = self.analyse([one_step(A, 1), one_step(B, 2)])
        self.assertAlmostEqual(m["monotonicity"]["overall"], (5 / 8 + 6 / 8) / 2)
        self.assertAlmostEqual(m["monotonicity"]["by_phase"]["<256"], (5 / 8 + 6 / 8) / 2)

    def test_empty_by_phase(self):
        # "<256": boards with 3 tiles (13 empty) and 2 tiles (14 empty) -> 13.5
        # "256": boards with 3 tiles (13 empty) and 5 tiles (11 empty) -> 12
        games = [one_step(z(c0=2, c3=2, c12=2), 1),
                 one_step(z(c0=8, c3=2), 2),
                 one_step(z(c0=256, c3=128, c12=64), 3),
                 one_step(z(c0=256, c3=2, c12=4, c13=8, c14=16), 4)]
        m, _ = self.analyse(games)
        e = m["empty_by_phase"]
        self.assertAlmostEqual(e["<256"], 13.5)
        self.assertAlmostEqual(e["256"], 12.0)

    def test_merges_per_move(self):
        # [2,2,4,4 | 0...] Left: 4 tiles -> 2 tiles = 2 merges ; [2@0, 2@4] Up: 2 tiles -> 1 = 1 merge
        g1 = build_game([2, 2, 4, 4] + [0] * 12, [(LEFT, 15, 2)], seed=1)
        g2 = build_game(z(c0=2, c4=2), [(UP, 15, 2)], seed=2)
        m, _ = self.analyse([g1, g2])
        self.assertAlmostEqual(m["merges_per_move_by_phase"]["<256"], 1.5)

    def test_reach(self):
        # initial 128 pairs; step 0 Left makes two 256 -> first appears after move 1;
        # step 1 Up merges 256+256 -> 512 first appears after move 2. Game 2 never reaches 256.
        small = one_step(z(c0=2, c3=2), 9)
        m, _ = self.analyse([reach_game(), small])
        r = m["reach"]
        self.assertEqual(r["256"]["share"], 0.5)
        self.assertEqual(r["256"]["median_first_move"], 1)
        self.assertEqual(r["512"]["share"], 0.5)
        self.assertEqual(r["512"]["median_first_move"], 2)
        self.assertEqual(r["1024"]["share"], 0.0)
        self.assertIsNone(r["1024"]["median_first_move"])

    def test_score_stats_and_endings(self):
        m, _ = self.analyse([lost_game()])
        self.assertEqual(m["games"], 1)
        self.assertEqual(m["moves"], 25)
        self.assertEqual(m["endings"]["counts"], {"game_over": 1})
        # final board [4,2,8,4 / 8,32,4,16 / 4,2,8,2 / 2,4,2,4]: max 32 at idx 5 (interior); values {2,4,8,16,32}
        self.assertEqual(m["endings"]["game_over_max_tile_in_corner_share"], 0.0)
        self.assertEqual(m["endings"]["game_over_mean_distinct_tiles"], 5.0)
        self.assertIsNone(m["score"]["sd"])

    def test_disagreement(self):
        # decision boards have max 128, 256, 512, 512 -> phases "<256", "256", "512", "512"
        # actions [L, U, D, R] vs teacher [L, D, U, R]; step 2 (D vs U) is explored -> excluded
        # kept: step0 agree (<256), step1 disagree (256), step3 agree (512) -> overall 1/3
        m, _ = self.analyse([disagreement_game()])
        d = m["teacher_disagreement"]
        self.assertEqual(d["n"], 3)
        self.assertAlmostEqual(d["overall"], 1 / 3)
        self.assertEqual(d["by_phase"], {"<256": 0.0, "256": 1.0, "512": 0.0})

    def test_no_teacher_key_when_absent(self):
        m, _ = self.analyse([share_game()])
        self.assertNotIn("teacher_disagreement", m)


class TestFailures(Base):
    def test_last_moves(self):
        g = lost_game()
        self.assertEqual(len(g["steps"]), 25)
        _, out = self.analyse([g], extra=["--last-moves", "20"])
        with open(os.path.join(out, "failures.md")) as f:
            text = f.read()
        rows = [l for l in text.splitlines() if l.startswith("| ") and l.split("|")[1].strip().isdigit()]
        self.assertEqual([int(r.split("|")[1]) for r in rows], list(range(5, 25)))
        self.assertIn("median", text.lower())

    def test_last_moves_short_game(self):
        g = build_game(z(c0=2, c3=2), [(LEFT, 15, 2)], seed=5, ended_by="terminal")
        _, out = self.analyse([g], extra=["--last-moves", "20"])
        with open(os.path.join(out, "failures.md")) as f:
            rows = [l for l in f if l.startswith("| ") and l.split("|")[1].strip().isdigit()]
        self.assertEqual(len(rows), 1)


class TestDeathStructure(Base):
    SNAKE = [65536, 32768, 16384, 8192, 512, 1024, 2048, 4096, 256, 128, 64, 32, 2, 4, 8, 16]

    def test_snake_chain_perfect_snake(self):
        # row-wise from corner 0: row0 L->R, row1 R->L (cells 7,6,5,4), row2 L->R, row3 R->L: all descending
        self.assertEqual(aab.snake_chain(self.SNAKE), 16)

    def test_snake_chain_column_snake(self):
        # column-wise from corner 0: col0 top->bottom 256,128,64,32 then col1 bottom->top 16,8,4,2 (cells 13,9,5,1);
        # next cell (2) is empty -> 8. Row-wise paths are shorter (row0 = 256, 0 -> 1).
        b = z(c0=256, c4=128, c8=64, c12=32, c13=16, c9=8, c5=4, c1=2)
        self.assertEqual(aab.snake_chain(b), 8)

    def test_snake_chain_interior_max_and_equal_tiles(self):
        # every corner cell is empty, so no path gets past its first cell
        self.assertEqual(aab.snake_chain(z(c5=64, c6=32, c9=16)), 1)
        # equal neighbours are allowed (<=): 8,8,8 along row 0 from corner 0, then cell 7 empty -> 3
        self.assertEqual(aab.snake_chain(z(c0=8, c1=8, c2=8)), 3)

    def test_snake_chain_rising_tile_breaks(self):
        # row 0: 2048, 1024, 256, 2 then cell 7 empty -> 4 ; 256 -> 512 increase would break
        self.assertEqual(aab.snake_chain(z(c0=2048, c1=1024, c2=256, c3=2)), 4)
        self.assertEqual(aab.snake_chain(z(c0=256, c1=512, c2=2)), 1)

    def test_ladder_cells(self):
        self.assertEqual(aab.ladder_cells(self.SNAKE), 9)  # 256..65536
        self.assertEqual(aab.ladder_cells(z(c0=2048, c1=1024, c2=256, c3=2)), 3)
        self.assertEqual(aab.ladder_cells(z(c0=128, c1=64)), 0)

    def test_second_ratio(self):
        self.assertEqual(aab.second_ratio(self.SNAKE), 2)
        self.assertEqual(aab.second_ratio(z(c0=2048, c1=1024, c2=256, c3=2)), 2)
        self.assertEqual(aab.second_ratio(z(c0=8, c1=8)), 1)  # duplicates count
        self.assertEqual(aab.second_ratio(z(c0=4096, c1=64, c2=8)), 64)

    def test_ladder_gaps(self):
        # max 2048: k = 8..10 -> 256, 512, 1024; 512 absent -> 1
        self.assertEqual(aab.ladder_gaps(z(c0=2048, c1=1024, c2=256, c3=2)), 1)
        self.assertEqual(aab.ladder_gaps(self.SNAKE), 0)
        self.assertEqual(aab.ladder_gaps(z(c0=2048)), 3)
        self.assertEqual(aab.ladder_gaps(z(c0=256, c1=2)), 0)  # no k in range(8, 8)
        self.assertEqual(aab.ladder_gaps(z(c0=128)), 0)

    def test_full_board_move_share(self):
        full = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]
        steps = [{"after_spawn": full}, {"after_spawn": z(c0=2)}, {"after_spawn": full}, {"after_spawn": z(c1=2)}]
        self.assertEqual(aab.full_board_move_share(steps), 0.5)
        self.assertEqual(aab.full_board_move_share([{"after_spawn": z(c0=2)}]), 0.0)

    def test_behavior_json_block(self):
        # final board of each game = after_spawn of its only step (hand-derived)
        # g1: [2@0,2@3] Left -> [4,0..], spawn 2@15: chain 1, ladder 0, ratio 4/2=2, gaps 0, full share 0
        g1 = build_game(z(c0=2, c3=2), [(LEFT, 15, 2)], seed=1, ended_by="terminal")
        # g2: [8@0,8@1] Left -> [16,0,..], spawn 2@15 -> same shape, ratio 8
        g2 = build_game(z(c0=8, c1=8), [(LEFT, 15, 2)], seed=2, ended_by="terminal")
        g3 = one_step(z(c0=2, c3=2), 3)  # move_limit game: excluded
        m, _ = self.analyse([g1, g2, g3])
        d = m["death_structure"]
        self.assertEqual(d["games"], 2)
        self.assertEqual(d["snake_chain"], {"median": 1, "hist": {"1": 2}})
        self.assertEqual(d["ladder_cells"], {"median": 0})
        self.assertEqual(d["second_ratio"], {"hist": {"2": 1, "8": 1}})
        self.assertEqual(d["ladder_gaps"], {"hist": {"0": 2}})
        self.assertEqual(d["full_board_move_share"], {"median": 0.0})

    def test_behavior_json_no_lost_games(self):
        m, _ = self.analyse([share_game()])
        d = m["death_structure"]
        self.assertEqual(d["games"], 0)
        self.assertIsNone(d["snake_chain"]["median"])
        self.assertEqual(d["snake_chain"]["hist"], {})

    def test_failures_md_has_death_structure(self):
        _, out = self.analyse([lost_game()])
        with open(os.path.join(out, "failures.md")) as f:
            text = f.read()
        self.assertIn("## Death structure", text)
        self.assertIn("| snake_chain median |", text)


class TestFaults(Base):
    def run_bad(self, lines, games=()):
        trace = os.path.join(self.dir, "bad.jsonl")
        write_jsonl(trace, games, extra_lines=lines)
        return run_cli(["--trace", f"a={trace}", "--out-dir", os.path.join(self.dir, "o"), "--no-figures"])

    def test_bad_json(self):  # F1
        p = self.run_bad(["{not json"], games=[share_game()])
        self.assertEqual(p.returncode, 2)
        e = last_json(p.stderr)
        self.assertEqual((e["event"], e["reason"], e["line_no"]), ("analysis_failed", "bad_json", 2))
        self.assertEqual(e["level"], "error")

    def test_missing_game_end(self):  # F3
        g = share_game()
        del g["final_board"]
        p = self.run_bad([], games=[share_game(), g])
        self.assertEqual(p.returncode, 2)
        e = last_json(p.stderr)
        self.assertEqual((e["reason"], e["line_no"]), ("missing_game_end", 2))

    def test_replay_mismatch(self):
        g = share_game()
        g["steps"][1]["after_move"][0] += 2
        p = self.run_bad([], games=[g])
        self.assertEqual(p.returncode, 1)
        self.assertEqual(last_json(p.stderr)["reason"], "replay_mismatch")

    def test_spawn_mismatch(self):
        g = share_game()
        g["steps"][0]["after_spawn"][15] = 4 if g["steps"][0]["after_spawn"][15] != 4 else 2
        p = self.run_bad([], games=[g])
        self.assertEqual(p.returncode, 1)
        self.assertEqual(last_json(p.stderr)["reason"], "replay_mismatch")


class TestOutputs(Base):
    def test_log_analysis_done(self):
        trace = os.path.join(self.dir, "x.jsonl")
        write_jsonl(trace, [share_game(), reach_game()])
        out = os.path.join(self.dir, "out")
        p = run_cli(["--trace", f"x={trace}", "--out-dir", out, "--no-figures"])
        self.assertEqual(p.returncode, 0, p.stderr)
        e = last_json(p.stderr)
        self.assertEqual(e["event"], "analysis_done")
        self.assertEqual(e["level"], "info")
        self.assertIn("ts", e)
        self.assertEqual(e["agents"], ["x"])
        self.assertEqual(e["games"], {"x": 2})
        with open(trace, "rb") as f:
            self.assertEqual(e["traces"], {"x": hashlib.sha256(f.read()).hexdigest()})
        self.assertTrue(any(o.endswith("behavior.json") for o in e["outputs"]))
        self.assertNotIn(os.path.expanduser("~"), p.stderr.replace(self.dir, ""))

    def test_figures_written(self):
        t1, t2 = (os.path.join(self.dir, n) for n in ("p.jsonl", "q.jsonl"))
        write_jsonl(t1, [share_game(), reach_game()])
        write_jsonl(t2, [lost_game()])
        out = os.path.join(self.dir, "out")
        p = run_cli(["--trace", f"p={t1}", "--trace", f"q={t2}", "--out-dir", out, "--best", "q"])
        self.assertEqual(p.returncode, 0, p.stderr)
        for f in ("maxtile_position_p.pdf", "maxtile_position_q.pdf", "empty_by_phase.pdf", "reach_curve.pdf"):
            path = os.path.join(out, "figures", f)
            self.assertTrue(os.path.getsize(path) > 0, f)
        self.assertTrue(os.path.exists(os.path.join(out, "failures.md")))

    def test_fixtures_on_disk_replay(self):
        files = sorted(f for f in os.listdir(FIXDIR) if f.endswith(".jsonl"))
        self.assertTrue(files)
        for f in files:
            p = run_cli(["--trace", f"f={os.path.join(FIXDIR, f)}", "--out-dir",
                         os.path.join(self.dir, f), "--no-figures"])
            self.assertEqual(p.returncode, 0, f"{f}: {p.stderr}")


def write_fixtures():
    os.makedirs(FIXDIR, exist_ok=True)
    write_jsonl(os.path.join(FIXDIR, "move_share.jsonl"), [share_game()])
    write_jsonl(os.path.join(FIXDIR, "reach.jsonl"), [reach_game(), one_step(z(c0=2, c3=2), 9)])
    write_jsonl(os.path.join(FIXDIR, "teacher.jsonl"), [disagreement_game()])
    write_jsonl(os.path.join(FIXDIR, "lost_25.jsonl"), [lost_game()])
    write_jsonl(os.path.join(FIXDIR, "positions.jsonl"),
                [one_step(z(c0=4, c14=2), 1), one_step(z(c1=4, c14=2), 2), one_step(z(c5=4, c14=2), 3)])


if __name__ == "__main__":
    if "--write-fixtures" in sys.argv:
        write_fixtures()
    else:
        unittest.main()
