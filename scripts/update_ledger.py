#!/usr/bin/env python3
"""Replace the status and evidence cells of ledger rows: update_ledger.py rows.json  ({"080": ["status", "evidence"]})."""
import json, re, sys
rows = json.load(open(sys.argv[1]))
lines = open("PLAN-TICKET-LEDGER.md").read().split("\n")
for i, line in enumerate(lines):
    m = re.match(r"(\| (\d{3}) \| \[`[^`]*`\]\([^)]*\) \| )", line)
    if m and m.group(2) in rows:
        status, evidence = rows[m.group(2)]
        lines[i] = f"{m.group(1)}{status} | {evidence} |"
open("PLAN-TICKET-LEDGER.md", "w").write("\n".join(lines))
