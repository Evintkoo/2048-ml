#!/usr/bin/env python3
"""Write the first N games of a collected corpus (training CSV + aligned metadata) as a nested prefix."""
import argparse, csv
from pathlib import Path

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("--data", type=Path, required=True)
p.add_argument("--metadata", type=Path, required=True)
p.add_argument("--n-games", type=int, required=True)
p.add_argument("--out-data", type=Path, required=True)
p.add_argument("--out-metadata", type=Path, required=True)
a = p.parse_args()
kept = 0
with open(a.data, newline="") as d, open(a.metadata, newline="") as m, \
        open(a.out_data, "w", newline="") as od, open(a.out_metadata, "w", newline="") as om:
    dr, mr = csv.reader(d), csv.reader(m)
    dw, mw = csv.writer(od, lineterminator="\n"), csv.writer(om, lineterminator="\n")
    dw.writerow(next(dr)); mh = next(mr); mw.writerow(mh)
    gi = mh.index("game_id"); ri = mh.index("row_index")
    first = None
    for drow, mrow in zip(dr, mr):
        gid = int(mrow[gi]); first = gid if first is None else first
        if gid - first >= a.n_games:
            break
        mrow[ri] = str(kept); dw.writerow(drow); mw.writerow(mrow); kept += 1
print(f"wrote {kept} rows for {a.n_games} games")
