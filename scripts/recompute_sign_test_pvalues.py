#!/usr/bin/env python3
"""Recompute exact paired sign-test p-values for committed `benchmark compare` CSVs.

Why: before 2026-10-07 `evaluation::paired_sign_test_pvalue` computed 0.5^n with a floating-point
power that underflows to 0 for n > 1074, so every comparison with more than 1,074 non-tied pairs
reported p = 0 (and Holm p = 0). This script recomputes the p-values with exact integer arithmetic
from the per-game score CSVs listed in each comparison row, applies Holm over the file, and reports
the corrected values next to the stored ones. It reads inputs only; it does not rewrite reports.

Usage: scripts/recompute_sign_test_pvalues.py COMPARISON.csv [...]  [--out corrected.csv]
Rows whose test is not paired_exact_sign_test are skipped. Input paths are resolved from the repo root.
"""
import argparse
import csv
import math
import pathlib
import sys
from fractions import Fraction

ROOT = pathlib.Path(__file__).resolve().parent.parent


def scores(path):
    with open(ROOT / path) as handle:
        return {int(r["seed"]): int(r["score"]) for r in csv.DictReader(handle)}


def sign_test(first, second):
    wins = losses = 0
    for seed, a in first.items():
        b = second[seed]
        wins += a > b
        losses += a < b
    n = wins + losses
    if n == 0:
        return Fraction(1), wins, losses
    tail, term = 1, 1  # sum_{k<=m} C(n,k), accumulated with the exact integer recurrence
    for k in range(1, min(wins, losses) + 1):
        term = term * (n - k + 1) // k
        tail += term
    return min(Fraction(1), Fraction(2 * tail, 2 ** n)), wins, losses


def holm(values):
    order = sorted(range(len(values)), key=lambda i: values[i])
    adjusted, running = [Fraction(0)] * len(values), Fraction(0)
    for rank, i in enumerate(order):
        running = max(running, min(Fraction(1), (len(values) - rank) * values[i]))
        adjusted[i] = running
    return adjusted


def fmt(value):
    """Exact fractions below the double range (about 1e-308) print as <1e-300 instead of 0."""
    as_float = float(value)
    return f"{as_float:.6e}" if as_float > 1e-300 or value == 0 else "<1e-300"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("comparisons", nargs="+")
    parser.add_argument("--out")
    args = parser.parse_args()
    out_rows = []
    for name in args.comparisons:
        with open(name) as handle:
            rows = [r for r in csv.DictReader(handle) if r["test"] == "paired_exact_sign_test"]
        results = [sign_test(scores(r["first_input"]), scores(r["second_input"])) for r in rows]
        adjusted = holm([p for p, _, _ in results])
        for r, (p, wins, losses), h in zip(rows, results, adjusted):
            out_rows.append({
                "comparison_file": name, "first": r["first"], "second": r["second"], "wins": wins, "losses": losses,
                "stored_p": r["p_value"], "stored_holm_p": r["holm_p"],
                "exact_p": fmt(p), "exact_holm_p": fmt(h),
            })
    writer = csv.DictWriter(open(args.out, "w") if args.out else sys.stdout, fieldnames=list(out_rows[0]))
    writer.writeheader()
    writer.writerows(out_rows)


if __name__ == "__main__":
    main()
