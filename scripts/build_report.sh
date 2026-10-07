#!/usr/bin/env bash
# Build the manuscript: artifacts -> generated tables/figures -> environment record -> latexmk -> report/report.pdf
# Light CPU only (no cargo, no model fitting). Usage: scripts/build_report.sh
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PATH:/opt/homebrew/bin"
python3 scripts/build_report_tables.py
python3 scripts/build_report_env.py
cd report
latexmk -pdf -interaction=nonstopmode -halt-on-error -file-line-error -outdir=build report.tex
cp build/report.pdf report.pdf
echo "built report/report.pdf ($(pdfinfo report.pdf 2>/dev/null | awk '/^Pages/{print $2}') pages)"
