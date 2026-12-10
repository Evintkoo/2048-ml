#!/usr/bin/env python3
"""Behavioural analyser for 2048 game traces.

Every metric is computed from boards replayed with the independent oracle
(`game_oracle.move`), not from engine-reported fields. The engine's `after_move`
and `after_spawn` are only compared against the replay (mismatch => exit 1).

Usage:
  analyze_agent_behavior.py --trace NAME=PATH [--trace NAME=PATH ...] --out-dir DIR
                            [--best NAME] [--last-moves 20] [--no-figures]

Conventions
  * Board is row-major, cell = row*4 + col. Actions: 0=Up 1=Down 2=Left 3=Right.
  * Board at a decision = the board before a step (initial for step 0, else the
    previous step's after_spawn).
  * Phase of a decision = max tile on its board: "256", "512", ... individually,
    everything below 256 grouped as "<256".
  * Move index of a first appearance = number of moves made when a board first
    contains the tile (0 = already on the initial board, k = after_spawn of step k-1).
  * Max tile position: the first (lowest index) cell holding the max tile.
Exit codes: 0 ok, 1 replay_mismatch, 2 bad_json / missing_game_end.
"""
import argparse
import hashlib
import json
import math
import os
import statistics
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_oracle  # noqa: E402

ACTIONS = ["Up", "Down", "Left", "Right"]
CORNERS = (0, 3, 12, 15)
EDGES = (1, 2, 4, 7, 8, 11, 13, 14)
REACH_TILES = [2 ** k for k in range(8, 17)]  # 256 .. 65536
REQUIRED_END = ("final_score", "final_board", "ended_by")
MAX_FAILURE_GAMES = 30


class AnalysisError(Exception):
    def __init__(self, reason, file, line_no):
        super().__init__(reason)
        self.reason, self.file, self.line_no = reason, file, line_no


def log(level, event, **fields):
    rec = {"ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "level": level, "event": event}
    rec.update(fields)
    print(json.dumps(rec), file=sys.stderr, flush=True)


# ------------------------------------------------------------------ board helpers
def phase_of(max_tile):
    """Phase label for a board whose max tile is `max_tile`."""
    return str(max_tile) if max_tile >= 256 else "<256"


def phase_sort_key(p):
    return 0 if p == "<256" else int(p)


def max_pos(board):
    """Index of the first max tile."""
    return board.index(max(board))


def pos_class(idx):
    return "corner" if idx in CORNERS else "edge" if idx in EDGES else "interior"


def empties(board):
    return sum(1 for v in board if v == 0)


def _exp(v):
    return 0 if v == 0 else int(math.log2(v))


def _monotone(seq):
    return all(a >= b for a, b in zip(seq, seq[1:])) or all(a <= b for a, b in zip(seq, seq[1:]))


def board_monotonicity(board):
    """Mean over the 4 rows and 4 columns of 1 if the log2 sequence (empty = 0) is non-increasing
    or non-decreasing, else 0."""
    e = [_exp(v) for v in board]
    lines = [e[4 * r:4 * r + 4] for r in range(4)] + [[e[4 * r + c] for r in range(4)] for c in range(4)]
    return sum(1 for ln in lines if _monotone(ln)) / 8.0


def merges_in_move(before, after_move):
    """Merges in a move = non-zero tiles before - non-zero tiles after the slide."""
    return sum(1 for v in before if v) - sum(1 for v in after_move if v)


def _snake_paths():
    """The 8 boustrophedon paths: row-wise and column-wise, starting at each corner; alternate lines reverse."""
    paths = []
    for rows_first in (True, False):
        for flip_r in (False, True):
            for flip_c in (False, True):
                path = []
                for a in range(4):
                    seq = list(range(4))[::-1] if a % 2 else list(range(4))
                    for b in seq:
                        r, c = (a, b) if rows_first else (b, a)
                        path.append((3 - r if flip_r else r) * 4 + (3 - c if flip_c else c))
                paths.append(path)
    return paths


SNAKE_PATHS = _snake_paths()


def snake_chain(board):
    """Max over the 8 snake paths of the prefix length where each next cell is non-zero and <= the previous."""
    best = 0
    for p in SNAKE_PATHS:
        n = 1
        for i in range(1, 16):
            if board[p[i]] and board[p[i]] <= board[p[i - 1]]:
                n += 1
            else:
                break
        best = max(best, n)
    return best


def ladder_cells(board):
    """Number of cells holding a tile >= 256."""
    return sum(1 for v in board if v >= 256)


def second_ratio(board):
    """Max tile / second-largest value (duplicates counted: sorted(board)[-2])."""
    s = sorted(board)
    return s[-1] / s[-2]


def ladder_gaps(board):
    """Powers of two 2^k, k = 8 .. log2(max)-1, absent from the board."""
    present = set(board)
    return sum(1 for k in range(8, max(board).bit_length() - 1) if 2 ** k not in present)


def full_board_move_share(steps):
    """Fraction of steps whose after_spawn has no empty cell."""
    return sum(1 for s in steps if empties(s["after_spawn"]) == 0) / len(steps) if steps else None


def _hist(values):
    """{value: count} sorted by value, integral floats shown as ints, keys as strings for JSON."""
    acc = {}
    for v in values:
        v = int(v) if float(v).is_integer() else v
        acc[v] = acc.get(v, 0) + 1
    return {str(k): acc[k] for k in sorted(acc)}


def death_structure(games):
    """Structure of the final board of game_over games: snake_chain (median + histogram), ladder_cells
    (median), second_ratio (histogram), ladder_gaps (histogram), full_board_move_share (per-game median)."""
    over = [g for g in games if g["game"].get("end_reason") == "game_over"]
    fb = [g["game"]["final_board"] for g in over]
    med = lambda xs: statistics.median(xs) if xs else None  # noqa: E731
    chains = [snake_chain(b) for b in fb]
    return {
        "games": len(over),
        "snake_chain": {"median": med(chains), "hist": _hist(chains)},
        "ladder_cells": {"median": med([ladder_cells(b) for b in fb])},
        "second_ratio": {"hist": _hist([second_ratio(b) for b in fb])},
        "ladder_gaps": {"hist": _hist([ladder_gaps(b) for b in fb])},
        "full_board_move_share": {"median": med([full_board_move_share(g["game"]["steps"]) for g in over
                                                 if g["game"]["steps"]])},
    }


# ------------------------------------------------------------------ reading + replay
def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def replay_game(game, path, line_no):
    """Replay with the oracle; return (boards, final_board) where boards[k] is the board before step k.
    Raises AnalysisError(replay_mismatch) if the trace disagrees with the oracle."""
    def bad():
        raise AnalysisError("replay_mismatch", path, line_no)

    board = list(game["initial"])
    if len(board) != 16:
        bad()
    boards = []
    for step in game["steps"]:
        boards.append(board)
        a = step["action"]
        if a not in (0, 1, 2, 3):
            bad()
        after, _, _ = game_oracle.move(board, a)
        if step["after_move"] != after:
            bad()
        expected = list(after)
        si = step.get("spawn_index")
        if si is not None:
            if not (0 <= si < 16) or after[si] != 0 or step.get("spawn_value") not in (2, 4):
                bad()
            expected[si] = step["spawn_value"]
        if step["after_spawn"] != expected:
            bad()
        board = expected
    return boards, board


def read_trace(path):
    """Yield replayed game records (dict with the raw game plus 'boards' and 'last')."""
    games = []
    with open(path, "r") as f:
        for line_no, line in enumerate(f, 1):
            if not line.strip():
                continue
            try:
                game = json.loads(line)
            except ValueError:
                raise AnalysisError("bad_json", path, line_no)
            if not isinstance(game, dict) or any(k not in game for k in REQUIRED_END):
                raise AnalysisError("missing_game_end", path, line_no)
            try:
                boards, last = replay_game(game, path, line_no)
            except (KeyError, TypeError, IndexError):
                raise AnalysisError("replay_mismatch", path, line_no)
            games.append({"game": game, "boards": boards, "last": last})
    return games


# ------------------------------------------------------------------ metrics
def _mean(xs):
    return sum(xs) / len(xs) if xs else None


def _by_phase_mean(pairs):
    acc = {}
    for p, v in pairs:
        acc.setdefault(p, []).append(v)
    return {p: _mean(acc[p]) for p in sorted(acc, key=phase_sort_key)}


def score_stats(scores):
    """Mean, sample sd, median, min, max and 95% t-interval CI of the mean of final scores."""
    n = len(scores)
    out = {"mean": _mean(scores), "sd": None, "median": None, "min": None, "max": None, "ci95": None}
    if n == 0:
        return out
    out.update(median=statistics.median(scores), min=min(scores), max=max(scores))
    if n > 1:
        from scipy import stats
        sd = statistics.stdev(scores)
        out["sd"] = sd
        half = stats.t.ppf(0.975, n - 1) * sd / math.sqrt(n)
        out["ci95"] = [out["mean"] - half, out["mean"] + half]
    return out


def analyse_games(games):
    """All behavioural metrics for one agent. Definitions:
    move_share: fraction of decisions choosing each action.
    max_tile_position: share of decisions whose first max tile is in a corner / edge / interior;
      max_tile_cell_share: 16-vector of shares per cell; corner_stickiness: among decisions with the
      max tile in a corner, share whose next board (after_spawn) has its first max tile in the same cell.
    monotonicity: see board_monotonicity; mean over decisions, overall and by phase.
    empty_by_phase: mean empty cells on decision boards by phase.
    merges_per_move_by_phase: mean merges per move (see merges_in_move) by phase.
    reach: per tile 256..65536 the share of games whose max tile reached it and the median move index
      (moves made) at which it first appears among those games.
    endings: counts of end_reason; for game_over games, share whose final max tile is in a corner and
      mean number of distinct tile values on the final board.
    death_structure: see death_structure() (final_board of game_over games).
    teacher_disagreement: (only if steps carry teacher_action) rate action != teacher_action, overall
      and by phase, excluding explored steps."""
    n_games = len(games)
    decisions = []  # (board, next_board, step)
    for g in games:
        nxt = [s["after_spawn"] for s in g["game"]["steps"]]
        for b, nb, s in zip(g["boards"], nxt, g["game"]["steps"]):
            decisions.append((b, nb, s))
    n = len(decisions)
    out = {"games": n_games, "moves": n,
           "score": score_stats([g["game"]["final_score"] for g in games])}
    counts = [0] * 4
    classes = {"corner": 0, "edge": 0, "interior": 0}
    cells = [0] * 16
    stick_den = stick_num = 0
    mono, empt, merg = [], [], []
    for b, nb, s in decisions:
        counts[s["action"]] += 1
        p = phase_of(max(b))
        i = max_pos(b)
        classes[pos_class(i)] += 1
        cells[i] += 1
        if i in CORNERS:
            stick_den += 1
            stick_num += max_pos(nb) == i and max(nb) == max(b)
        mono.append((p, board_monotonicity(b)))
        empt.append((p, empties(b)))
        merg.append((p, merges_in_move(b, s["after_move"])))
    out["move_share"] = {a: (counts[k] / n if n else None) for k, a in enumerate(ACTIONS)}
    out["max_tile_position"] = {k: (v / n if n else None) for k, v in classes.items()}
    out["max_tile_cell_share"] = [c / n if n else None for c in cells]
    out["corner_stickiness"] = stick_num / stick_den if stick_den else None
    out["monotonicity"] = {"overall": _mean([v for _, v in mono]), "by_phase": _by_phase_mean(mono)}
    out["empty_by_phase"] = _by_phase_mean(empt)
    out["merges_per_move_by_phase"] = _by_phase_mean(merg)
    # reach
    first = []  # per game: dict tile -> first move index
    for g in games:
        seen = {}
        seq = [g["game"]["initial"]] + [s["after_spawn"] for s in g["game"]["steps"]]
        for k, b in enumerate(seq):
            m = max(b)
            for t in REACH_TILES:
                if m >= t and t not in seen:
                    seen[t] = k
        first.append(seen)
    out["reach"] = {}
    for t in REACH_TILES:
        idx = [f[t] for f in first if t in f]
        out["reach"][str(t)] = {"share": len(idx) / n_games if n_games else None,
                                "median_first_move": statistics.median(idx) if idx else None}
    # endings
    reasons = {}
    over = [g for g in games if g["game"].get("end_reason") == "game_over"]
    for g in games:
        r = g["game"].get("end_reason")
        reasons[r] = reasons.get(r, 0) + 1
    out["endings"] = {
        "counts": reasons,
        "game_over_max_tile_in_corner_share": _mean([1.0 if max_pos(g["last"]) in CORNERS else 0.0 for g in over]),
        "game_over_mean_distinct_tiles": _mean([len({v for v in g["last"] if v}) for g in over]),
    }
    out["death_structure"] = death_structure(games)
    # teacher
    td = [(phase_of(max(b)), s["action"] != s["teacher_action"]) for b, _, s in decisions
          if "teacher_action" in s and not s.get("explored")]
    if any("teacher_action" in s for _, _, s in decisions):
        out["teacher_disagreement"] = {
            "overall": _mean([1.0 if d else 0.0 for _, d in td]), "n": len(td),
            "by_phase": _by_phase_mean([(p, 1.0 if d else 0.0) for p, d in td])}
    return out


# ------------------------------------------------------------------ failures.md
def failure_report(name, games, last_moves):
    """Per lost (game_over) game: the last `last_moves` decisions with move index, action, max tile,
    its position class, empty cells, and whether the max tile left its corner within the window.
    Aggregate: share of lost games where it left a corner, median empties at N moves before the end."""
    lost = [g for g in games if g["game"].get("end_reason") == "game_over"]
    lines = [f"# Failure analysis: {name}", "",
             f"Lost games: {len(lost)} of {len(games)}. Window: last {last_moves} moves.", ""]
    left_flags, empties_at = [], []
    for gi, g in enumerate(lost):
        steps = g["game"]["steps"]
        n = len(steps)
        start = max(0, n - last_moves)
        left = False
        rows = []
        for k in range(start, n):
            b = g["boards"][k]
            nb = steps[k]["after_spawn"]
            i = max_pos(b)
            if i in CORNERS and not (max(nb) == max(b) and max_pos(nb) == i):
                left = True
            rows.append((k, ACTIONS[steps[k]["action"]], max(b), pos_class(i), empties(b)))
        left_flags.append(left)
        if rows:
            empties_at.append(rows[0][4])
        if gi < MAX_FAILURE_GAMES:
            lines += [f"## Game seed {g['game'].get('seed')} (game_id {g['game'].get('game_id')}), {n} moves", "",
                      "| move | action | max tile | position | empty cells | left corner in window |",
                      "|---|---|---|---|---|---|"]
            for k, a, mt, pc, em in rows:
                lines.append(f"| {k} | {a} | {mt} | {pc} | {em} | {'yes' if left else 'no'} |")
            lines.append("")
    omitted = max(0, len(lost) - MAX_FAILURE_GAMES)
    if omitted:
        lines += [f"{omitted} further lost games omitted (cap {MAX_FAILURE_GAMES}).", ""]
    lines += ["## Aggregate", ""]
    if lost:
        lines.append(f"- Lost games where the max tile left its corner within the last {last_moves} moves: "
                     f"{sum(left_flags)} of {len(lost)} ({sum(left_flags) / len(lost):.3f})")
        med = statistics.median(empties_at) if empties_at else None
        lines.append(f"- Median empty cells at {last_moves} moves before the end: {med}")
    else:
        lines.append("- No lost games in this trace.")
    ds = death_structure(games)
    fmt = lambda h: ", ".join(f"{k}: {v}" for k, v in h.items()) or "-"  # noqa: E731
    lines += ["", "## Death structure", "", f"Final boards of {ds['games']} lost games.", "",
              "| metric | value |", "|---|---|",
              f"| snake_chain median | {ds['snake_chain']['median']} |",
              f"| snake_chain histogram | {fmt(ds['snake_chain']['hist'])} |",
              f"| ladder_cells median | {ds['ladder_cells']['median']} |",
              f"| second_ratio histogram | {fmt(ds['second_ratio']['hist'])} |",
              f"| ladder_gaps histogram | {fmt(ds['ladder_gaps']['hist'])} |",
              f"| full_board_move_share median | {ds['full_board_move_share']['median']} |"]
    return "\n".join(lines) + "\n"


# ------------------------------------------------------------------ figures
PALETTE = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#56B4E9", "#D55E00", "#F0E442", "#000000"]


def make_figures(results, fig_dir):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    os.makedirs(fig_dir, exist_ok=True)
    paths = []
    for name, m in results.items():
        shares = [v or 0.0 for v in m["max_tile_cell_share"]]
        fig, ax = plt.subplots(figsize=(3.6, 3.2))
        im = ax.imshow([shares[4 * r:4 * r + 4] for r in range(4)], cmap="viridis", vmin=0)
        for r in range(4):
            for c in range(4):
                v = shares[4 * r + c]
                ax.text(c, r, f"{100 * v:.0f}%", ha="center", va="center",
                        color="white" if v < 0.5 * (max(shares) or 1) else "black", fontsize=8)
        ax.set_xticks(range(4))
        ax.set_yticks(range(4))
        ax.set_xlabel("Column")
        ax.set_ylabel("Row")
        fig.colorbar(im, ax=ax, label="Share of moves")
        p = os.path.join(fig_dir, f"maxtile_position_{name}.pdf")
        fig.savefig(p, bbox_inches="tight")
        plt.close(fig)
        paths.append(p)
    fig, ax = plt.subplots(figsize=(5, 3.4))
    phases = sorted({p for m in results.values() for p in m["empty_by_phase"]}, key=phase_sort_key)
    for k, (name, m) in enumerate(results.items()):
        xs = [i for i, p in enumerate(phases) if p in m["empty_by_phase"]]
        ax.plot(xs, [m["empty_by_phase"][phases[i]] for i in xs], marker="o",
                color=PALETTE[k % len(PALETTE)], label=name)
    ax.set_xticks(range(len(phases)))
    ax.set_xticklabels(phases)
    ax.set_xlabel("Phase (max tile on board)")
    ax.set_ylabel("Mean empty cells")
    ax.legend()
    p = os.path.join(fig_dir, "empty_by_phase.pdf")
    fig.savefig(p, bbox_inches="tight")
    plt.close(fig)
    paths.append(p)
    fig, ax = plt.subplots(figsize=(5, 3.4))
    for k, (name, m) in enumerate(results.items()):
        ax.plot(range(len(REACH_TILES)), [m["reach"][str(t)]["share"] or 0.0 for t in REACH_TILES],
                marker="o", color=PALETTE[k % len(PALETTE)], label=name)
    ax.set_xticks(range(len(REACH_TILES)))
    ax.set_xticklabels([str(t) for t in REACH_TILES], rotation=45)
    ax.set_xlabel("Tile")
    ax.set_ylabel("Share of games reaching tile")
    ax.set_ylim(-0.02, 1.02)
    ax.legend()
    p = os.path.join(fig_dir, "reach_curve.pdf")
    fig.savefig(p, bbox_inches="tight")
    plt.close(fig)
    paths.append(p)
    return paths


# ------------------------------------------------------------------ CLI
def parse_args(argv):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--trace", action="append", required=True, metavar="NAME=PATH")
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--best", default=None, help="agent for failures.md (default: first trace)")
    ap.add_argument("--last-moves", type=int, default=20)
    ap.add_argument("--no-figures", action="store_true")
    a = ap.parse_args(argv)
    traces = []
    for t in a.trace:
        if "=" not in t:
            ap.error(f"--trace expects NAME=PATH, got {t!r}")
        name, path = t.split("=", 1)
        traces.append((name, path))
    names = [n for n, _ in traces]
    if len(set(names)) != len(names):
        ap.error("duplicate trace NAME")
    if a.best is None:
        a.best = names[0]
    if a.best not in names:
        ap.error(f"--best {a.best!r} is not one of the trace names")
    if a.last_moves < 1:
        ap.error("--last-moves must be >= 1")
    return a, traces


def main(argv=None):
    args, traces = parse_args(sys.argv[1:] if argv is None else argv)
    results, loaded, hashes = {}, {}, {}
    try:
        for name, path in traces:
            loaded[name] = read_trace(path)
            hashes[name] = sha256_file(path)
            results[name] = analyse_games(loaded[name])
    except AnalysisError as e:
        log("error", "analysis_failed", file=e.file, line_no=e.line_no, reason=e.reason)
        return 1 if e.reason == "replay_mismatch" else 2
    out = args.out_dir
    os.makedirs(out, exist_ok=True)
    outputs = []
    p = os.path.join(out, "behavior.json")
    with open(p, "w") as f:
        json.dump(results, f, indent=2)
    outputs.append(p)
    p = os.path.join(out, "failures.md")
    with open(p, "w") as f:
        f.write(failure_report(args.best, loaded[args.best], args.last_moves))
    outputs.append(p)
    if not args.no_figures:
        outputs += make_figures(results, os.path.join(out, "figures"))
    log("info", "analysis_done", agents=list(results), games={n: r["games"] for n, r in results.items()},
        traces=hashes, outputs=outputs)
    return 0


if __name__ == "__main__":
    sys.exit(main())
