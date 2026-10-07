#!/usr/bin/env python3
"""Independent reference oracle for 4x4 2048 rules (plans/09-Quality/02-Validation/02-game-validation.md).

This file shares NO code with src/game_engine. It deliberately uses a different
formulation from the engine:

  * boards are 4 lists of 4 ints (rows), not a flat array;
  * a move is expressed as a traversal of "lines" ordered from the wall the
    tiles slide towards (no transpose / row-reversal trick);
  * merging is a stack scan with a "just merged" flag (the engine uses a
    two-pointer compaction);
  * game over is the direct definition (no empty cell and no equal neighbours),
    not "no move changes the board".

Only conventions are shared with the engine because they are part of the task
specification: row-major cell order and action ids 0=Up 1=Down 2=Left 3=Right.

Subcommands
  selftest                    hand-verified fixtures (ticket case matrix) + internal invariants
  generate --out F [--count N --seed S --lines-out F2]
                              write oracle-computed vectors for the Rust differential test
  replay TRACE.jsonl          verify engine-produced seeded game traces against the oracle
"""
import argparse
import json
import random
import sys

UP, DOWN, LEFT, RIGHT = 0, 1, 2, 3


def to_rows(flat):
    assert len(flat) == 16
    return [list(flat[4 * r:4 * r + 4]) for r in range(4)]


def to_flat(rows):
    return [v for row in rows for v in row]


def lines_for(direction):
    """Coordinate lists, each ordered from the wall tiles slide toward."""
    idx = range(4)
    if direction == LEFT:
        return [[(r, c) for c in idx] for r in idx]
    if direction == RIGHT:
        return [[(r, c) for c in reversed(idx)] for r in idx]
    if direction == UP:
        return [[(r, c) for r in idx] for c in idx]
    if direction == DOWN:
        return [[(r, c) for r in reversed(idx)] for c in idx]
    raise ValueError(direction)


def collapse(values):
    """Slide-and-merge one line (wall at index 0). Returns (new_line, gained, merge_values)."""
    stack = []
    just_merged = False
    gained = 0
    merges = []
    for v in values:
        if v == 0:
            continue
        if stack and not just_merged and stack[-1] == v:
            stack[-1] = v * 2
            gained += v * 2
            merges.append(v * 2)
            just_merged = True
        else:
            stack.append(v)
            just_merged = False
    return stack + [0] * (4 - len(stack)), gained, merges


def move(flat, direction):
    """Return (flat_after, score_gained, changed). Spawning is not part of a move."""
    rows = to_rows(flat)
    out = [[0] * 4 for _ in range(4)]
    gained = 0
    for line in lines_for(direction):
        new_line, g, _ = collapse([rows[r][c] for r, c in line])
        gained += g
        for (r, c), v in zip(line, new_line):
            out[r][c] = v
    after = to_flat(out)
    return after, gained, after != list(flat)


def is_terminal(flat):
    """Terminal iff no legal move exists, decided locally: a move exists iff some tile has an
    empty orthogonal neighbour (it can slide) or an equal non-empty orthogonal neighbour (it can merge).
    The all-empty board (unreachable in play) is therefore terminal: there is nothing to move."""
    rows = to_rows(flat)
    for r in range(4):
        for c in range(4):
            for dr, dc in ((0, 1), (1, 0)):
                rr, cc = r + dr, c + dc
                if rr > 3 or cc > 3:
                    continue
                a, b = rows[r][c], rows[rr][cc]
                if (a and not b) or (b and not a) or (a and a == b):
                    return False
    return True


def mask(flat):
    return [move(flat, d)[2] for d in (UP, DOWN, LEFT, RIGHT)]


def vector(flat):
    moves = []
    for d in (UP, DOWN, LEFT, RIGHT):
        after, gained, changed = move(flat, d)
        moves.append({"out": after, "gain": gained, "changed": changed})
    return {"grid": list(flat), "moves": moves, "mask": [m["changed"] for m in moves],
            "game_over": is_terminal(flat)}


# ---------------------------------------------------------------- selftest
def selftest():
    # Ticket plans/09-Quality/01-Testing/03-game-testing.md matrix, expectations derived by hand.
    def row(values, d=LEFT):
        flat = list(values) + [0] * 12
        after, gained, _ = move(flat, d)
        return after[:4], gained

    assert row([2, 0, 4, 0]) == ([2, 4, 0, 0], 0)
    assert row([2, 2, 0, 0]) == ([4, 0, 0, 0], 4)
    assert row([2, 2, 4, 4]) == ([4, 8, 0, 0], 12)
    assert row([2, 2, 2, 0]) == ([4, 2, 0, 0], 4)
    assert row([2, 2, 2, 2]) == ([4, 4, 0, 0], 8)
    assert row([4, 2, 2, 0]) == ([4, 4, 0, 0], 4)  # merged tile must not re-merge with its neighbour
    assert row([0, 0, 0, 2]) == ([2, 0, 0, 0], 0)
    assert row([8, 8, 8, 8], RIGHT) == ([0, 0, 16, 16], 32)
    checker = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]
    assert is_terminal(checker) and mask(checker) == [False] * 4
    one_pair = list(checker)
    one_pair[0] = 4
    assert not is_terminal(one_pair)
    assert mask(one_pair) == [True] * 4  # (14,15) and (11,15) are both equal pairs
    # symmetry invariant: reflecting the board left-right turns LEFT into RIGHT
    rng = random.Random(1)
    for _ in range(2000):
        b = random_board(rng)
        mirrored = to_flat([list(reversed(r)) for r in to_rows(b)])
        a_l, g_l, _ = move(b, LEFT)
        a_r, g_r, _ = move(mirrored, RIGHT)
        assert to_flat([list(reversed(r)) for r in to_rows(a_l)]) == a_r and g_l == g_r
        # conservation: merging never changes the tile sum
        assert sum(a_l) == sum(b)
        # the two oracle formulations of "terminal" (local neighbour test vs. no move changes the board) agree
        assert is_terminal(b) == (not any(mask(b)))
    print("selftest ok")


# ---------------------------------------------------------------- generation
def random_board(rng):
    density = rng.choice([0.1, 0.3, 0.5, 0.7, 0.9, 1.0])
    top = rng.choice([3, 5, 8, 11, 14])  # largest exponent drawn
    flat = []
    for _ in range(16):
        if rng.random() < density:
            flat.append(2 ** rng.randint(1, top))
        else:
            flat.append(0)
    return flat


def handcrafted():
    c = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]
    boards = [
        [0] * 16,
        [2] * 16,
        c,
        [2 ** (i + 1) for i in range(16)],        # 2..65536 all distinct, no merges
        [131072, 131072] + [0] * 14,              # 2^17 pair: engine u32 holds 2^18
        [65536, 65536, 32768, 32768] + [0] * 12,
        [2, 2, 4, 4, 0, 0, 0, 0, 8, 8, 8, 8, 2, 0, 2, 4],
        [0, 0, 0, 2] * 4,
        [2, 0, 0, 2, 0, 4, 4, 0, 0, 0, 0, 0, 2, 2, 2, 2],
    ]
    one_pair = list(c)
    one_pair[15] = 4  # makes (14,15) equal -> only a horizontal pair
    boards.append(one_pair)
    return boards


def generate(args):
    rng = random.Random(args.seed)
    boards = handcrafted() + [random_board(rng) for _ in range(args.count)]
    with open(args.out, "w") as handle:
        for flat in boards:
            handle.write(json.dumps(vector(flat), separators=(",", ":")) + "\n")
    if args.lines_out:
        alphabet = [0, 2, 4, 8, 16, 32]
        with open(args.lines_out, "w") as handle:
            for a in alphabet:
                for b in alphabet:
                    for c in alphabet:
                        for d in alphabet:
                            out, gained, _ = collapse([a, b, c, d])
                            handle.write(json.dumps({"row": [a, b, c, d], "out": out, "gain": gained},
                                                    separators=(",", ":")) + "\n")
    print(f"wrote {len(boards)} boards to {args.out}")


# ---------------------------------------------------------------- trace replay
def replay(path):
    games = steps = spawns = 0
    spawn_four = 0
    max_tile = 0
    problems = []
    expected_hits = [0.0] * 16  # sum of 1/(empty cells) over steps: uniform-placement expectation
    expected_var = [0.0] * 16
    observed_hits = [0] * 16

    def bad(msg):
        problems.append(msg)

    with open(path) as handle:
        for line in handle:
            game = json.loads(line)
            games += 1
            seed = game["seed"]
            board = game["initial"]
            nonzero = [v for v in board if v]
            if len(nonzero) != 2 or any(v not in (2, 4) for v in nonzero):
                bad(f"seed {seed}: initial board is not two tiles from {{2,4}}: {board}")
            score = 0
            for number, step in enumerate(game["steps"], 1):
                steps += 1
                tag = f"seed {seed} move {number}"
                if step["mask_before"] != mask(board):
                    bad(f"{tag}: valid-move mask {step['mask_before']} != oracle {mask(board)}")
                if is_terminal(board):
                    bad(f"{tag}: engine moved on a terminal board")
                after, gained, changed = move(board, step["action"])
                if not changed:
                    bad(f"{tag}: engine accepted a no-op move")
                if step["after_move"] != after:
                    bad(f"{tag}: board after move differs from oracle")
                if step["gain"] != gained:
                    bad(f"{tag}: score gain {step['gain']} != oracle {gained}")
                score += gained
                if step["score"] != score:
                    bad(f"{tag}: cumulative score {step['score']} != oracle {score}")
                at, value = step["spawn_index"], step["spawn_value"]
                spawns += 1
                if at is None:
                    bad(f"{tag}: no spawn although a changed move always frees a cell")
                else:
                    if after[at] != 0:
                        bad(f"{tag}: spawn into occupied cell {at}")
                    if value not in (2, 4):
                        bad(f"{tag}: spawn value {value}")
                    spawn_four += value == 4
                    empties = [i for i, v in enumerate(after) if v == 0]
                    for i in empties:
                        expected_hits[i] += 1.0 / len(empties)
                        expected_var[i] += (1.0 / len(empties)) * (1 - 1.0 / len(empties))
                    observed_hits[at] += 1
                    expected = list(after)
                    expected[at] = value
                    if step["after_spawn"] != expected:
                        bad(f"{tag}: board after spawn differs from move result + spawn")
                    if sum(step["after_spawn"]) != sum(board) + value:
                        bad(f"{tag}: tile-sum conservation violated")
                    # rigorous tile bound used in the report: tile <= sum of tiles = total spawned <= 4 * (moves + 2)
                    if max(step["after_spawn"]) > 4 * (number + 2):
                        bad(f"{tag}: tile exceeds 4*(moves+2) bound")
                board = step["after_spawn"]
                if step["game_over_after"] != is_terminal(board):
                    bad(f"{tag}: game_over flag differs from oracle terminal test")
            max_tile = max(max_tile, max(board))
            if game["final_score"] != score:
                bad(f"seed {seed}: final score {game['final_score']} != oracle {score}")
            if game["final_board"] != board:
                bad(f"seed {seed}: final board differs")
            if game["ended_by"] == "terminal" and not is_terminal(board):
                bad(f"seed {seed}: claims terminal but oracle disagrees")
            if game["ended_by"] == "move_cap" and is_terminal(board):
                pass  # reaching the cap on a terminal board is allowed
    # Statistical (not exact) checks, flagged only beyond 5 sigma: P(4) = 0.1 and uniform choice among empty cells.
    z_four = (spawn_four - 0.1 * spawns) / (0.09 * spawns) ** 0.5 if spawns else 0.0
    z_cells = [(observed_hits[i] - expected_hits[i]) / expected_var[i] ** 0.5 for i in range(16) if expected_var[i] > 0]
    z_cell_max = max((abs(z) for z in z_cells), default=0.0)
    if abs(z_four) > 5 or z_cell_max > 5:
        bad(f"spawn statistics out of range: z_four={z_four:.2f} z_cell_max={z_cell_max:.2f}")
    summary = {"games": games, "moves": steps, "spawns": spawns, "spawn_four": spawn_four,
               "spawn_four_fraction": round(spawn_four / spawns, 5) if spawns else None,
               "spawn_four_z": round(z_four, 2), "spawn_cell_uniformity_max_abs_z": round(z_cell_max, 2),
               "max_tile": max_tile, "problems": len(problems)}
    print(json.dumps(summary))
    for msg in problems[:20]:
        print("MISMATCH:", msg, file=sys.stderr)
    return 1 if problems else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("selftest")
    g = sub.add_parser("generate")
    g.add_argument("--out", required=True)
    g.add_argument("--lines-out")
    g.add_argument("--count", type=int, default=1500)
    g.add_argument("--seed", type=int, default=20261007)
    r = sub.add_parser("replay")
    r.add_argument("trace")
    args = parser.parse_args()
    if args.cmd == "selftest":
        selftest()
    elif args.cmd == "generate":
        generate(args)
    else:
        sys.exit(replay(args.trace))


if __name__ == "__main__":
    main()
