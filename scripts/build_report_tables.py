#!/usr/bin/env python3
"""Generate LaTeX tables, figures and number macros for the manuscript from retained artifacts.

Reads only files under reports/ (read-only) and writes only to report/generated/.
Light CPU: numpy bootstrap over 10,000-game score CSVs, no model fitting, no game simulation.
Run from anywhere:  python3 scripts/build_report_tables.py
"""
import csv, glob, json, re, sys
from pathlib import Path
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

ROOT = Path(__file__).resolve().parents[1]
R = ROOT / "reports"
OUT = ROOT / "report" / "generated"
OUT.mkdir(parents=True, exist_ok=True)
MISSING = []  # artifacts that were expected but absent; surfaced in the build log

UNI = {"≥": r"$\geq$", "≤": r"$\leq$", "×": r"$\times$", "–": "--", "—": "---", "→": r"$\rightarrow$",
       "±": r"$\pm$", "≈": r"$\approx$", "µ": r"$\mu$", "γ": r"$\gamma$", "π": r"$\pi$", "θ": r"$\theta$",
       "∈": r"$\in$", "−": "-", "’": "'", "“": "``", "”": "''", "…": r"\ldots{}", "≠": r"$\neq$"}

def tex(s):
    """Escape plain text for LaTeX; Markdown `code` becomes \\texttt."""
    s = str(s)
    parts = re.split(r"`([^`]*)`", s)
    out = []
    for i, p in enumerate(parts):
        e = []
        for ch in p:
            if ch in UNI: e.append(UNI[ch])
            elif ch == "\\": e.append(r"\textbackslash{}")
            elif ch in "&%#_{}$": e.append("\\" + ch)
            elif ch == "~": e.append(r"\textasciitilde{}")
            elif ch == "^": e.append(r"\textasciicircum{}")
            elif ch in "<>": e.append(r"\textless{}" if ch == "<" else r"\textgreater{}")
            elif ord(ch) > 127 and ch not in "éèáöüñçłńśż": MISSING.append(f"non-ascii {ch!r}"); e.append("?")
            else: e.append(ch)
        p = "".join(e)
        out.append(r"\texttt{" + p.replace(r"\_", r"\_\allowbreak{}").replace("/", r"/\allowbreak{}") + "}" if i % 2 else p)
    return "".join(out)

def sci(x):
    if isinstance(x, str):
        if x.startswith("<"): return r"$<10^{%d}$" % int(float(x[1:].split("e")[1]))
        x = float(x)
    if x == 0: return "0"
    if x >= 1e-3: return f"{x:.3f}"
    m, e = f"{x:.2e}".split("e")
    return rf"${m}\times10^{{{int(e)}}}$"

def num(x, d=2): return f"{x:,.{d}f}".replace(",", r"\,")
def intf(x): return f"{int(x):,}".replace(",", r"\,")

MODEL = {"random_forest": "RandomForest", "extra_trees": "ExtraTrees", "adaboost": "AdaBoost", "knn": "KNN",
         "naive_bayes": "NaiveBayes", "random": "Random", "heuristic": "Heuristic"}
DATASET = {"iris": "Iris", "wine": "Wine", "breast_cancer_wisconsin_diagnostic": "Wisconsin Diagnostic"}
MODELS5 = ["random_forest", "extra_trees", "adaboost", "knn", "naive_bayes"]

def write(name, body):
    (OUT / name).write_text(body)

def table(cols, rows, spec, caption, label, note=None, small=True, longt=False):
    head = " & ".join(cols)
    body = "\n".join(" & ".join(r) + r" \\" for r in rows)
    if longt:
        t = (rf"{{\small\begin{{longtable}}{{{spec}}}" "\n" rf"\caption{{{caption}}}\label{{{label}}}\\" "\n\\toprule\n"
             rf"{head} \\ \midrule\endfirsthead" "\n" rf"\toprule {head} \\ \midrule\endhead" "\n\\bottomrule\\endfoot\n"
             f"{body}\n\\end{{longtable}}}}\n")
        return t
    n = rf"\par\smallskip{{\footnotesize {note}\par}}" if note else ""
    return ("\\begin{table}[tb]\\centering" + (small if isinstance(small, str) else "\\small\\setlength{\\tabcolsep}{4.5pt}" if small else "") + f"\n\\caption{{{caption}}}\\label{{{label}}}\n"
            f"\\begin{{tabular}}{{{spec}}}\n\\toprule\n{head} \\\\ \\midrule\n{body}\n\\bottomrule\n\\end{{tabular}}{n}\n\\end{{table}}\n")

macros = {}
def macro(name, val): macros[name] = val

# ---------------------------------------------------------------- framework validation: UCI fixed split
SEEDS = {42: "pinned-82d8483-run-1", 2026: "pinned-82d8483-seed2026-run-1",
         2027: "pinned-82d8483-seed2027-run-1", 2028: "pinned-82d8483-seed2028-run-1"}
CMP = {42: "pinned-82d8483-comparison.json", 2026: "pinned-82d8483-seed2026-comparison.json",
       2027: "pinned-82d8483-seed2027-comparison.json", 2028: "pinned-82d8483-seed2028-comparison.json"}
FV = R / "framework_validation"
res = {s: {(r["dataset"], r["model"]): r for r in json.load(open(FV / d / "framework-validation-results.json"))}
       for s, d in SEEDS.items()}
rows = []
for ds in DATASET:
    for m in MODELS5:
        accs = [res[s][(ds, m)]["accuracy"] for s in SEEDS]
        rows.append([DATASET[ds], MODEL[m]] + [f"{a:.3f}" for a in accs] + [f"{np.mean(accs):.3f}"])
write("tab_uci_accuracy.tex", table(
    ["Dataset", "Model"] + [f"Seed {s}" for s in SEEDS] + ["Mean"], rows, "llrrrrr",
    "Held-out accuracy of the five AutoML candidates on three UCI datasets at four stratified 80/20 split seeds (first of two process runs; fixed configuration, 32 estimators, depth 8). Descriptive only.",
    "tab:uci-accuracy", note="Each cell is one fit on one split; the means pool over splits of the same cases and are not independent replicates."))
rows = []; same_all = True
for s in SEEDS:
    c = json.load(open(FV / CMP[s]))
    pc = c["prediction_comparisons"]
    same = sum(bool(x["predictions_equal"]) for x in pc)
    sl = sum(bool(x["first_save_load_equivalent"] and x["second_save_load_equivalent"]) for x in pc)
    sp = all(c["split_assignments_equal"].values())
    ok = sum(r["status"] == "success" for r in res[s].values())
    rows.append([str(s), f"{ok}/15", f"{same}/{len(pc)}", f"{sl}/{len(pc)}", "yes" if sp else "no",
                 f"{np.mean([r['accuracy'] for r in res[s].values()]):.4f}"])
    same_all = same_all and same == len(pc) == 15
macro("UciAllSame", "all 15" if same_all else "not all 15 (see the table)")
write("tab_uci_repeat.tex", table(
    ["Split seed", "Cases run", "Identical predictions", "Save/load match", "Same split", "Mean accuracy"], rows, "rrrrrr",
    "Same-split repeatability of the pinned AutoML revision: two independent processes per split seed, 15 dataset/model cases.",
    "tab:uci-repeat", note="Mean accuracy pools heterogeneous cases and is descriptive only."))

# ---------------------------------------------------------------- optimizer vs manual
OM = FV / "optimizer-vs-manual-2026-10-07"
om = json.load(open(OM / "optimizer-manual-summary.json"))
order = {"automl_tpe": 0, "automl_random": 1, "manual_default": 2, "sklearn_randomized": 3, "grid_reference": 4}
ARM = {"automl_tpe": "AutoML TPE", "automl_random": "AutoML random", "manual_default": "Manual default",
       "sklearn_randomized": "sklearn randomized", "grid_reference": "Grid reference"}
rows = []
for k, v in sorted(om["arm_means"].items(), key=lambda kv: (kv[0].split("/")[0] != "pooled", kv[0].split("/")[0], order[kv[0].split("/")[1]])):
    sc, arm = k.split("/")
    rows.append([tex(sc.replace("_", " ")), ARM[arm], str(v["n_cases"]), f"{v['accuracy']:.4f}", f"{v['macro_f1']:.4f}",
                 f"{v['search_wall_seconds']:.3f}", f"{v['mean_trials_used']:.0f}", f"{v['mean_unique_configurations']:.2f}"])
write("tab_optimizer_arms.tex", table(
    ["Scope", "Arm", "Cases", "Accuracy", "Macro-F1", "Selection s", "Trials", "Unique cfg."], rows, "llrrrrrr",
    "Optimizer-versus-manual comparison: mean outer-test metrics per arm over cases (three datasets, split seeds 42, 2026, 2027), six-trial budget over a six-point grid.",
    "tab:opt-arms", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}", note="Descriptive only. Seeds reuse the same data. The grid reference is the exhaustive six-fit grid, not a declared arm."))
rows = []
for d in om["paired_differences"]:
    a, w = d["accuracy"], d["search_wall_seconds"]
    lo, hi = a["bootstrap_95ci"]; wl, wh = w["bootstrap_95ci"]
    cmpn = " - ".join(ARM[x.strip()] for x in d["comparison"].split(" - "))
    rows.append([{"random_forest": "RF", "extra_trees": "ET", "pooled": "pooled"}[d["scope"]], cmpn,
                 f"{a['mean_difference']:+.4f}", f"[{lo:+.4f}, {hi:+.4f}]", f"{a['cases_better']}/{a['cases_equal']}/{a['cases_worse']}",
                 f"{w['mean_difference']:+.3f}", f"[{wl:+.3f}, {wh:+.3f}]"])
write("tab_optimizer_diff.tex", table(
    ["Scope", "A $-$ B", "$\\Delta$ acc.", "95\\% CI", "b/e/w", "$\\Delta$ sel.\\ s", "95\\% CI"],
    rows, "llrrrrr",
    "Paired differences between optimizer-comparison arms on the same cases (percentile bootstrap over case pairs, 10,000 resamples). b/e/w: cases better, equal, worse.",
    "tab:opt-diff", note="$\\Delta$ acc.: accuracy difference; $\\Delta$ sel.\\ s: selection wall-time difference in seconds. Scope: RF RandomForest, ET ExtraTrees. No hypothesis test was applied; most intervals include zero and the case count is small.",
    small="\\footnotesize\\setlength{\\tabcolsep}{2.5pt}"))
ov = json.load(open(OM / "optimizer-manual-verification.json"))
macro("OptCases", str(ov["cases"])); macro("OptVerifierPassed", "passed" if ov["passed"] else "FAILED")
macro("OptTpeEqRandomSeq", str(ov["tpe_equals_random_trial_sequence_cases"]))

# ---------------------------------------------------------------- memory / resources
fm = list(csv.DictReader(open(FV / "model-memory-matrix-2026-09-30" / "fit-memory-summary.csv")))
lm = json.load(open(FV / "model-load-memory-2026-10-07.json"))
mib = lambda b: b / 2**20
rows = []
for m in MODELS5:
    f = [int(r["peak_incremental_fit_rss_bytes"]) for r in fm if r["model"] == m]
    l = [(c["median"], c["file_bytes"]) for c in lm["cases"] if f"__{m}.model" in c["model"]]
    rows.append([MODEL[m], str(len(f)), f"{mib(min(f)):.2f}--{mib(max(f)):.2f}",
                 f"{mib(min(x for x, _ in l)):.2f}--{mib(max(x for x, _ in l)):.2f}" if l else "n/a",
                 f"{min(b for _, b in l)/1e3:.1f}--{max(b for _, b in l)/1e3:.1f}" if l else "n/a"])
write("tab_memory.tex", table(
    ["Model", "Datasets", "Fit-phase incr.\\ RSS (MiB)", "Load incr.\\ RSS median (MiB)", "Model file (kB)"], rows, "lrrrr",
    "Sampled process-memory diagnostics by model: fit-phase incremental resident set size (15 cases, split seed 42) and incremental RSS on model load (median of 5 fresh-process repeats, debug build).",
    "tab:memory", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}", note="Fit-phase values include fit temporaries and allocator retention (5\\,ms sampling) and are not model-object sizes; load values include JSON parsing. One macOS arm64 host."))
macro("FitRssMin", f"{min(int(r['peak_incremental_fit_rss_bytes']) for r in fm):,}".replace(",", r"\,"))
macro("FitRssMax", f"{max(int(r['peak_incremental_fit_rss_bytes']) for r in fm):,}".replace(",", r"\,"))
st = json.load(open(FV / "single-thread-resource-comparison.json"))
rows = [[n, f"{st[k]['wall_seconds']:.2f}", f"{st[k]['maximum_resident_set_bytes']/1e6:.1f}", f"{st[k]['matrix_cases_succeeded']}/15"]
        for n, k in (("AutoML (prebuilt debug binary)", "automl"), ("scikit-learn 1.6.1 (Python)", "sklearn"))]
write("tab_process_resources.tex", table(
    ["Implementation", "Wall (s)", "Max RSS (MB)", "Cases ok"], rows, "lrrr",
    "Whole-matrix process-level resource probe, single worker thread, 15 fixed-configuration cases, same host.",
    "tab:process-resources", note="Process boundaries include different startup costs (e.g.\\ the Python interpreter and imports); these are raw observations, not evidence that either implementation is faster or smaller."))

# ---------------------------------------------------------------- game validation (parsed from README results table)
def md_table(path, header_start):
    lines = Path(path).read_text().splitlines()
    for i, l in enumerate(lines):
        if l.startswith(header_start):
            rows = []
            for r in lines[i + 2:]:
                if not r.startswith("|"): break
                rows.append([c.strip() for c in r.strip().strip("|").split("|")])
            return [c.strip() for c in l.strip().strip("|").split("|")], rows
    MISSING.append(f"table {header_start!r} in {path}"); return [], []
h, rows = md_table(R / "game_validation/2026-10-07/README.md", "| Check |")
write("tab_game_validation.tex", table([tex(c) for c in h], [[tex(c) for c in r] for r in rows], "p{0.43\\linewidth}p{0.25\\linewidth}p{0.22\\linewidth}",
      "Formal game-rule validation results (independent Python oracle versus the Rust engine), as retained in the validation report.",
      "tab:game-validation", note="Independence limit: the oracle was written by the repository author; it would not catch a rule misreading shared by both.") if rows else "")

# ---------------------------------------------------------------- code review findings (parsed)
h, rows = md_table(R / "review/2026-10-07-adversarial-code-review/README.md", "| ID |")
sev = {}; status = {}
fr = []
for r in rows:
    s0 = re.match(r"\w+", r[3]).group(0); sev[r[1]] = sev.get(r[1], 0) + 1; status[s0] = status.get(s0, 0) + 1
    fr.append([r[0], r[1], tex(r[2]), tex(r[3])])
write("tab_review_findings.tex", table(["ID", "Severity", "Finding", "Status"], fr, "llp{0.47\\linewidth}p{0.27\\linewidth}",
      "Findings of the 2026-10-07 AI-agent self-review of the root crate (reproduced from the retained review record; not an independent peer review).",
      "tab:review-findings", longt=True) if fr else "")
macro("ReviewN", str(len(rows)))
macro("ReviewFixed", str(status.get("Fixed", 0))); macro("ReviewOpen", str(status.get("Open", 0)))

# ---------------------------------------------------------------- 2048 score matrices
AG = ["random", "heuristic", "naive_bayes", "knn", "random_forest", "extra_trees", "adaboost"]
MATS = {
 "20-game corpus": dict(key="Tw", dir=R / "action-frequency/disjoint-seeds", pat="{a}_10000.csv", cmp="score-comparison.csv",
                        seeds="94024--104023"),
 "50-game corpus": dict(key="Fi", dir=R / "action-frequency/50-game-disjoint-seeds", pat="{a}_10000.csv", cmp="comparison.csv",
                        seeds="\\textit{see source}"),
 "independent 50-game corpus": dict(key="In", dir=R / "action-frequency/independent-50-game-seeds-2026-09-27", pat="{a}-10000.csv",
                                    cmp="comparison.csv", seeds="114024--124023"),
}
SHORT = {"20-game corpus": "20-game", "50-game corpus": "50-game", "independent 50-game corpus": "indep. 50-game"}
rng = np.random.default_rng(20261007)
stats = {}
for mname, M in MATS.items():
    stats[mname] = {}
    for a in AG:
        f = M["dir"] / M["pat"].format(a=a)
        if not f.exists(): MISSING.append(str(f)); continue
        x = np.array([float(r["score"]) for r in csv.DictReader(open(f))])
        boots = x[rng.integers(0, len(x), (1000, len(x)))].mean(axis=1)
        stats[mname][a] = dict(n=len(x), mean=x.mean(), median=float(np.median(x)), sd=x.std(ddof=1),
                               lo=float(np.percentile(boots, 2.5)), hi=float(np.percentile(boots, 97.5)),
                               seeds=(int(csv.DictReader(open(f)).__next__()["seed"])))
    if "random" in stats[mname]:
        s0 = stats[mname]["random"]["seeds"]; M["seeds"] = f"{s0}--{s0 + stats[mname]['random']['n'] - 1}"
rows = []
for mname, M in MATS.items():
    for a in AG:
        s = stats[mname].get(a)
        if s: rows.append([SHORT[mname] if a == "random" else "", MODEL[a], intf(s["n"]), num(s["mean"]), num(s["median"], 0), num(s["sd"]),
                           f"[{num(s['lo'])}, {num(s['hi'])}]"])
    rows[-1][-1] += r"\\ \addlinespace"
rows[-1][-1] = rows[-1][-1].replace(r"\\ \addlinespace", "")
write("tab_scores.tex", table(
    ["Fit corpus", "Agent", "Games", "Mean", "Median", "SD", "95\\% bootstrap CI (mean)"], rows, "llrrrrr",
    "Exploratory 2048 score matrices: 10,000 games per agent on training-disjoint seeds, seven agents per matrix. Each fitted policy is one fit of one small corpus.",
    "tab:scores", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}", note="Computed by the build script from the retained per-game score CSVs (1,000-resample percentile bootstrap of the mean over games, seed 20261007). Agents share evaluation seeds within a matrix. Not confirmatory; not a model ranking."))
for mname, M in MATS.items():
    k = M["key"]; s = stats[mname]
    if "random" not in s: continue
    fitted = [s[a]["mean"] for a in MODELS5 if a in s]
    macro(f"Rand{k}", num(s["random"]["mean"])); macro(f"Heur{k}", num(s["heuristic"]["mean"]))
    macro(f"FitLo{k}", num(min(fitted))); macro(f"FitHi{k}", num(max(fitted)))
    macro(f"FitBelowRandom{k}", str(sum(f < s["random"]["mean"] for f in fitted)))
    macro(f"Seeds{k}", M["seeds"])
# figure
fig, axs = plt.subplots(1, 3, figsize=(7.2, 2.9), sharey=True)
PAL = {"random": "#7f7f7f", "heuristic": "#0072B2"}
for ax, (mname, M) in zip(axs, MATS.items()):
    s = stats[mname]; ags = [a for a in AG if a in s]
    ys = np.arange(len(ags))[::-1]
    ax.barh(ys, [s[a]["mean"] for a in ags], color=[PAL.get(a, "#D55E00") for a in ags], height=0.62)
    ax.errorbar([s[a]["mean"] for a in ags], ys, xerr=[[s[a]["mean"] - s[a]["lo"] for a in ags], [s[a]["hi"] - s[a]["mean"] for a in ags]],
                fmt="none", ecolor="black", lw=0.8, capsize=1.5)
    ax.set_yticks(ys); ax.set_yticklabels([MODEL[a] for a in ags], fontsize=7)
    ax.set_title(mname.replace("corpus", "").strip() + " fits", fontsize=8); ax.tick_params(axis="x", labelsize=7)
    ax.set_xlabel("mean game score", fontsize=7)
    for sp in ("top", "right"): ax.spines[sp].set_visible(False)
fig.tight_layout(); fig.savefig(OUT / "fig_scores.pdf"); plt.close(fig)

# ---------------------------------------------------------------- fitted vs random with exact sign test
rec = list(csv.DictReader(open(R / "review/2026-10-07-adversarial-code-review/sign-test-recomputation.csv")))
def pname(s): return Path(s).name.replace(".policy.json", "")
rows = []
for mname, M in MATS.items():
    cf = M["dir"] / M["cmp"]
    rel = str(cf.relative_to(ROOT))
    ex = {(r["first"], r["second"]): r for r in rec if r["comparison_file"] == rel}
    for r in csv.DictReader(open(cf)):
        if r["first"] == "random" and pname(r["second"]) in MODELS5:
            e = ex.get((r["first"], r["second"]))
            rows.append([SHORT[mname] if pname(r["second"]) == "random_forest" else "", MODEL[pname(r["second"])],
                         f"{float(r['mean_difference_ci95_low']):.1f}", f"{float(r['mean_difference_ci95_high']):.1f}",
                         f"{float(r['effect_size']):.2f}", r["p_value"],
                         f"{e['wins']}/{e['losses']}" if e else "n/a", sci(e["exact_holm_p"]) if e else "n/a"])
write("tab_fitted_vs_random.tex", table(
    ["Fit corpus", "Candidate", "CI low", "CI high", "$d_z$", "Stored $p$", "W/L", "Exact Holm $p$"], rows, "llrrrrrr",
    "Random minus fitted-candidate paired score differences (positive: random scored higher). CI and $d_z$ from the stored comparison CSVs; stored sign-test $p$ shown beside the exact recomputation.",
    "tab:fitted-vs-random", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}",
    note="Stored $p$ is the underflowed value (see Section~\\ref{sec:erratum}); the exact value is from the retained recomputation CSV. W/L: seeds where random won/lost."))

# ---------------------------------------------------------------- sign-test erratum summary
n = len(rec)
stored0 = sum(float(r["stored_p"]) == 0 for r in rec)
tiny = sum(r["exact_p"].startswith("<") for r in rec)
big = sum((not r["exact_p"].startswith("<")) and float(r["exact_p"]) > 1e-6 for r in rec)
nonsig = [r for r in rec if r["stored_holm_p"] and float(r["stored_holm_p"]) == 0 and not r["exact_holm_p"].startswith("<") and float(r["exact_holm_p"]) >= 0.05]
macro("SignRows", str(n)); macro("SignStoredZero", str(stored0)); macro("SignTiny", str(tiny)); macro("SignBig", str(big))
macro("SignHolmNonsig", str(len(nonsig))); macro("SignFiles", str(len({r["comparison_file"] for r in rec})))
def plabel(s):  # agent name, plus the corpus directory for fitted-policy artifacts
    if not s.endswith(".policy.json"): return MODEL.get(s, tex(s))
    d = [x for x in Path(s).parts[:-1] if x != "models"][-1]
    return MODEL[pname(s)] + " (" + {"2026-09-27": "20-game fit", "2026-09-27-50-game": "50-game fit", "2026-09-27-independent-50-game": "indep. 50-game fit"}.get(d, tex(d)) + ")"
FILELAB = {"disjoint-seeds": "20-game matrix", "50-game-disjoint-seeds": "50-game matrix", "corpus-fit-pairs": "corpus-fit contrast"}
rows = [[FILELAB.get(Path(r["comparison_file"]).parent.name, tex(Path(r["comparison_file"]).parent.name)), plabel(r["first"]),
         plabel(r["second"]), r["wins"], r["losses"], sci(r["exact_p"]), sci(r["exact_holm_p"])] for r in nonsig]
write("tab_signtest_nonsig.tex", table(
    ["Source", "First", "Second", "Wins", "Losses", "Exact $p$", "Holm $p$"], rows, "lp{3.1cm}p{3.1cm}rrrr",
    "Comparison rows whose stored Holm-adjusted sign-test $p$ was 0 but whose exact Holm-adjusted $p$ is at least 0.05.",
    "tab:signtest-nonsig", note="Exact values are the retained integer-arithmetic recomputation; the original report files are unchanged."))

# ---------------------------------------------------------------- action frequency
fig, ax = plt.subplots(figsize=(4.6, 2.4))
AF = {"Random": "random_10000", "Heuristic": "heuristic_10000", "Fitted RandomForest\n(20-game corpus)": "random_forest_pilot_10000"}
rows = []
w = 0.26; cols = ["#7f7f7f", "#0072B2", "#D55E00"]
for j, (lab, stem) in enumerate(AF.items()):
    f = R / "action-frequency" / f"{stem}.independent-frequency.json"
    if not f.exists(): MISSING.append(str(f)); continue
    d = json.load(open(f))["action_frequency"]
    p = [x["proportion"] for x in d]; lo = [x["game_cluster_bootstrap_95_ci"][0] for x in d]; hi = [x["game_cluster_bootstrap_95_ci"][1] for x in d]
    ax.bar(np.arange(4) + (j - 1) * w, p, w, yerr=[np.array(p) - lo, np.array(hi) - np.array(p)], color=cols[j], label=lab.replace("\n", " "),
           error_kw=dict(lw=0.7, capsize=1))
    for x in d: rows.append([lab.replace("\n", " ") if x["direction"] == "up" else "", x["direction"].capitalize(), intf(x["count"]),
                             f"{x['proportion']:.4f}", f"[{x['game_cluster_bootstrap_95_ci'][0]:.4f}, {x['game_cluster_bootstrap_95_ci'][1]:.4f}]"])
ax.set_xticks(range(4)); ax.set_xticklabels(["Up", "Down", "Left", "Right"], fontsize=8)
ax.set_ylabel("share of selected moves", fontsize=8); ax.tick_params(axis="y", labelsize=7); ax.axhline(0.25, color="black", lw=0.5, ls=":")
ax.legend(fontsize=6.5, frameon=False, loc="upper left", ncol=1, bbox_to_anchor=(1.0, 1.0))
for sp in ("top", "right"): ax.spines[sp].set_visible(False)
fig.tight_layout(); fig.savefig(OUT / "fig_action_freq.pdf"); plt.close(fig)
write("tab_action_freq.tex", table(["Agent", "Action", "Count", "Proportion", "95\\% whole-game bootstrap CI"], rows, "llrrr",
      "Selected-action frequencies over 10,000 games per agent (seeds 84024--94023), independently recomputed from retained per-game CSVs.",
      "tab:action-freq", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}", note="Descriptive action profiles, not a quality measure. The fitted-policy run overlaps 20 training-game seeds and is a historical profile only.") if rows else "")

# ---------------------------------------------------------------- confirmatory
import os
CA = Path(os.environ.get("REPORT_CONFIRMATORY_JSON", R / "confirmatory/2026-10-07/analysis.json"))  # override only for layout tests
if not CA.exists():
    write("confirmatory.tex", r"""\paragraph{Status.}
\textbf{The confirmatory study has not yet been run.} The 20,000-game corpus collection is in progress and no
model has been fitted on it under the declared protocol (Section~\ref{sec:confirmatory-protocol}). Consequently
this manuscript contains \emph{no} confirmatory result: no H1, H2 or H3 decision, no candidate ranking and no
winner. The tables and the winner statement below are generated by the build from
\texttt{reports/confirmatory/2026-10-07/analysis.json} and will be populated automatically when that artifact exists.
""")
    macro("ConfirmatoryRun", "0")
else:
    a = json.load(open(CA)); macro("ConfirmatoryRun", "1")
    cn = lambda n: MODEL.get(n.replace("_tuned", "").replace("_fixed", ""), n) + (" (tuned)" if n.endswith("_tuned") else " (fixed)" if n.endswith("_fixed") else "")
    SH = {"random_forest": "RF", "extra_trees": "ET", "adaboost": "AdaB", "knn": "KNN", "naive_bayes": "NB", "heuristic": "Heur."}
    cs = lambda n: SH.get(n.replace("_tuned", "").replace("_fixed", ""), n) + (" tuned" if n.endswith("_tuned") else " fixed" if n.endswith("_fixed") else "")
    def rows_of(L, flag):
        return [[cs(r["a"]), cs(r["b"]), f"{r['diff']:+.1f}", f"[{r['ci95'][0]:.1f}, {r['ci95'][1]:.1f}]",
                 num(r["threshold"], 1), sci(r["p_holm"]), f"{r['cohen_dz']:.2f}", "yes" if r[flag] else "no"] for r in L]
    cols = ["A", "B", "Diff.", "95\\% CI", "Threshold", "Holm $p$", "$d_z$", "Decision"]
    spec = "llrrrrrr"
    s = ""
    for k, flag, cap in (("H1", "supported", "H1: each candidate versus the heuristic baseline (supported if lower CI bound exceeds 10\\% of the heuristic mean and Holm $p<0.05$)."),
                         ("H2", "practical_and_significant", "H2: pairwise candidate comparisons (Holm family of 10; practical threshold 5\\% of the lower mean)."),
                         ("H3", "supported", "H3: tuned versus fixed-default RandomForest/ExtraTrees (Holm family of 2; practical threshold 5\\%).")):
        s += table(cols, rows_of(a[k], flag), spec, "Confirmatory " + cap + f" {a['n_games']:,} paired games.".replace(",", "\\,"), f"tab:conf-{k.lower()}", note="A, B: RF RandomForest, ET ExtraTrees, AdaB AdaBoost, NB NaiveBayes, Heur. heuristic. Diff. is A minus B in game-score points; Threshold is the declared practical threshold in points.")
    rk = [[str(i + 1), cn(c), num(a["means"][c], 1), f"{min(a['fit_mean_ranges'][c]):.1f}--{max(a['fit_mean_ranges'][c]):.1f}"] for i, c in enumerate(a["ranking"])]
    s += table(["Rank", "Candidate", "Mean score", "Range over 5 fits"], rk, "rlrr", "Confirmatory ranking by mean score (candidate score per seed = mean over 5 fits).", "tab:conf-rank")
    s += "\\paragraph{Winner.} " + (f"Under the declared rule the winner is \\textbf{{{cn(a['winner'])}}}." if a["winner"] else
          "Under the declared rule there is \\textbf{no distinguishable winner}: the top-ranked candidate is not both Holm-significant and practically different (at least 5\\% of the runner-up mean) from every other candidate.") + \
          " Rule: " + tex(a["winner_rule"]) + ".\n"
    write("confirmatory.tex", s)

# ---------------------------------------------------------------- high-score study (exploratory, plan 10-High-Score/001)
HS = R / "highscore/2026-12-10"
HSB = HS / "behavior/behavior.json"
if not HSB.exists():
    MISSING.append(str(HSB)); macro("HighScoreRun", "0")
else:
    from scipy.stats import mannwhitneyu
    macro("HighScoreRun", "1")
    beh = json.load(open(HSB))
    SEEDS3 = (42, 43, 44)
    def hs_scores(paths):
        return [(int(g["score"]), int(g["max_tile"])) for p in paths for g in csv.DictReader(open(p))]
    groups = {  # display name -> (score csvs, behaviour keys)
        "Expectimax": ([HS / "eval/expectimax.csv"], ["expectimax"]),
        "Heuristic": ([HS / "eval/heuristic.csv"], ["heuristic"]),
        "Random": ([HS / "eval/random.csv"], ["random"]),
        "BC": ([HS / f"eval-ml/bc-s{s}.csv" for s in SEEDS3], [f"bc-s{s}" for s in SEEDS3]),
        "DAgger 1": ([HS / f"eval-ml/dagger1-s{s}.csv" for s in SEEDS3], [f"dagger1-s{s}" for s in SEEDS3]),
        "DAgger 2": ([HS / f"eval-ml/dagger2-s{s}.csv" for s in SEEDS3], [f"dagger2-s{s}" for s in SEEDS3]),
    }
    S = {k: hs_scores(v[0]) for k, v in groups.items()}
    sc = {k: [a for a, _ in v] for k, v in S.items()}
    share = lambda k, t: np.mean([m >= t for _, m in S[k]])
    rows = []
    for k in groups:
        x = np.array(sc[k])
        rows.append([k, intf(len(x)), intf(round(x.mean())), intf(np.median(x)), intf(x.max()), intf(max(m for _, m in S[k]))]
                    + [num(share(k, t), 2) for t in (2048, 8192, 16384, 32768)])
    write("tab_hs_scores.tex", table(
        ["Agent", "Games", "Mean", "Median", "Best", "Max tile", "$\\geq$2048", "$\\geq$8192", "$\\geq$16384", "$\\geq$32768"], rows, "lrrrrrrrrr",
        "High-score study: uncapped games (no move limit) from evaluation seeds 9\\,200\\,000 onward. Imitation rows pool three model seeds (42, 43, 44) of 100 games each.",
        "tab:hs-scores", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}",
        note="Shares are the fraction of games whose largest tile reached at least the stated value. Every game ended with no legal move; none reached the 65\\,536 representation limit."))
    tests = [("H3", "Expectimax $>$ heuristic", "Expectimax", "Heuristic", 0.01),
             ("H3", "Expectimax $>$ random", "Expectimax", "Random", 0.01),
             ("H4", "BC $>$ heuristic", "BC", "Heuristic", 0.05),
             ("--", "BC $>$ random", "BC", "Random", 0.05),
             ("H5", "DAgger 2 $>$ BC", "DAgger 2", "BC", 0.05),
             ("--", "DAgger 1 $>$ BC", "DAgger 1", "BC", 0.05)]
    trow = []
    for hid, lab, a, b, alpha in tests:
        p = mannwhitneyu(sc[a], sc[b], alternative="greater").pvalue
        macro("HsP" + re.sub(r"[^A-Za-z]", "", (a + b).replace("1", "One").replace("2", "Two")), sci(p))
        trow.append([hid, lab, intf(round(np.mean(sc[a]))), intf(round(np.mean(sc[b]))), sci(p), f"{alpha:g}", ("holds" if p < alpha else "falsified") if hid != "--" else ("sig." if p < alpha else "not sig.")])
    write("tab_hs_tests.tex", table(["Hyp.", "Comparison", "Mean A", "Mean B", "One-sided $p$", "$\\alpha$", "Verdict"], trow, "llrrrrl",
        "High-score study: one-sided Mann--Whitney tests on final game score. H3--H5 are the plan's exploratory hypotheses; rows marked -- are descriptive.",
        "tab:hs-tests", note="H3 also required at least half of the expectimax games to reach 8192 (observed: all 50). The declared H3 comparison with an uncapped rollout teacher was not run; the capped 1{,}000-move rollout teacher averaged 18{,}917 over 20 games."))
    def avg(keys, f): return float(np.mean([f(beh[k]) for k in keys]))
    brow = []
    for k, (_, keys) in groups.items():
        ms = [avg(keys, lambda b, d=d: b["move_share"][d]) for d in ("Up", "Down", "Left", "Right")]
        agree = "--" if "teacher_disagreement" not in beh[keys[0]] or not beh[keys[0]]["teacher_disagreement"] else num(1 - avg(keys, lambda b: b["teacher_disagreement"]["overall"]), 2)
        brow.append([k] + [num(m, 2) for m in ms] + [num(avg(keys, lambda b: b["max_tile_position"]["corner"]), 3),
                     num(avg(keys, lambda b: b["corner_stickiness"]), 3), num(avg(keys, lambda b: b["monotonicity"]["overall"]), 2), agree])
    write("tab_hs_behavior.tex", table(["Agent", "Up", "Down", "Left", "Right", "Max in corner", "Corner kept", "Monotone", "Agrees w/ teacher"], brow, "lrrrrrrrr",
        "High-score study: play-style metrics over every decision. Imitation rows average the three model seeds.",
        "tab:hs-behavior", small="\\footnotesize\\setlength{\\tabcolsep}{3.5pt}",
        note="Max in corner: share of decisions with the largest tile in a corner. Corner kept: share of moves after which a corner-held largest tile is still in the same corner. Monotone: share of rows and columns whose tiles are ordered. Agrees w/ teacher: share of the model's moves equal to the fixed-depth-2 expectimax teacher's move on the same board."))
    drow = []
    for k, (_, keys) in groups.items():
        ds = lambda b: b["death_structure"]
        h = lambda keys, f, key: sum(int(ds(beh[x])[f]["hist"].get(key, 0)) for x in keys) / sum(ds(beh[x])["games"] for x in keys)
        drow.append([k, num(avg(keys, lambda b: ds(b)["snake_chain"]["median"]), 1), num(avg(keys, lambda b: ds(b)["ladder_cells"]["median"]), 1),
                     num(h(keys, "second_ratio", "2"), 2), num(h(keys, "ladder_gaps", "0"), 2),
                     num(avg(keys, lambda b: ds(b)["full_board_move_share"]["median"]), 3),
                     num(avg(keys, lambda b: b["endings"]["game_over_max_tile_in_corner_share"]), 2),
                     num(avg(keys, lambda b: b["endings"]["game_over_mean_distinct_tiles"]), 1)])
    write("tab_hs_death.tex", table(["Agent", "Snake chain", "Cells $\\geq$256", "2nd = max/2", "No gap", "Full-board moves", "Max in corner", "Distinct tiles"], drow, "lrrrrrrr",
        "High-score study: structure of the final board of every lost game.",
        "tab:hs-death", small="\\footnotesize\\setlength{\\tabcolsep}{3pt}",
        note="Snake chain: median length of the longest non-increasing run from a corner along a boustrophedon path. Cells $\\geq$256: median number of such cells. 2nd = max/2: share of games whose second-largest tile is half the largest. No gap: share with every power of two from 256 up to half the largest tile present. Full-board moves: median share of moves after which the board had no empty cell. Imitation rows average the medians of the three model seeds."))
    # reach curve: share of games reaching each tile
    TILES = [256, 512, 1024, 2048, 4096, 8192, 16384, 32768]
    COL = {"Expectimax": "#257de0", "DAgger 2": "#f47230", "BC": "#00b894", "Heuristic": "#f2a600", "Random": "#ee7fac"}
    MK = {"Expectimax": "o", "DAgger 2": "s", "BC": "^", "Heuristic": "D", "Random": "v"}
    fig, ax = plt.subplots(figsize=(6.2, 3.2))
    for k in COL:
        y = [share(k, t) for t in TILES]
        ax.plot(range(len(TILES)), y, color=COL[k], lw=2, marker=MK[k], ms=5, label=k)
    ax.set_xticks(range(len(TILES))); ax.set_xticklabels([str(t) for t in TILES], fontsize=8)
    ax.set_ylabel("Share of games reaching tile"); ax.set_xlabel("Tile"); ax.set_ylim(-0.02, 1.02)
    ax.grid(axis="y", color="#e5e5e5", lw=0.6); ax.spines[["top", "right"]].set_visible(False)
    ax.legend(frameon=False, fontsize=8, loc="center", bbox_to_anchor=(0.6, 0.5))
    fig.tight_layout(); fig.savefig(OUT / "fig_hs_reach.pdf"); plt.close(fig)
    # where the largest tile sits: per-cell share heatmaps
    hm = [("Expectimax", ["expectimax"]), ("DAgger 2", groups["DAgger 2"][1]), ("Heuristic", ["heuristic"]), ("Random", ["random"])]
    fig, axs = plt.subplots(1, 4, figsize=(7.4, 2.2))
    for ax, (k, keys) in zip(axs, hm):
        g = np.mean([beh[x]["max_tile_cell_share"] for x in keys], axis=0).reshape(4, 4)
        ax.imshow(g, cmap="Blues", vmin=0, vmax=0.5)
        for r in range(4):
            for c in range(4):
                ax.text(c, r, f"{g[r, c]:.2f}", ha="center", va="center", fontsize=6.5, color="white" if g[r, c] > 0.25 else "#333333")
        ax.set_title(k, fontsize=9); ax.set_xticks([]); ax.set_yticks([])
    fig.tight_layout(); fig.savefig(OUT / "fig_hs_corner.pdf"); plt.close(fig)
    ex = beh["expectimax"]
    macro("HsExMean", intf(round(np.mean(sc["Expectimax"])))); macro("HsExBest", intf(max(sc["Expectimax"])))
    macro("HsExMedian", intf(np.median(sc["Expectimax"])))
    macro("HsExMoves", intf(ex["moves"])); macro("HsExCorner", num(100 * ex["max_tile_position"]["corner"], 1))
    macro("HsExSticky", num(100 * ex["corner_stickiness"], 1))
    macro("HsExMono", num(ex["monotonicity"]["overall"], 2))
    macro("HsExEmptyEarly", num(ex["empty_by_phase"]["<256"], 1)); macro("HsExEmptyLate", num(ex["empty_by_phase"]["32768"], 1))
    macro("HsExReachThirtyTwo", intf(round(100 * share("Expectimax", 32768))))
    macro("HsExReachSixteen", intf(round(100 * share("Expectimax", 16384))))
    macro("HsExMedFirstThirtyTwo", intf(ex["reach"]["32768"]["median_first_move"]))
    macro("HsExMedFirstSixteen", intf(ex["reach"]["16384"]["median_first_move"]))
    macro("HsHeurMean", intf(round(np.mean(sc["Heuristic"])))); macro("HsRandMean", intf(round(np.mean(sc["Random"]))))
    macro("HsBcMean", intf(round(np.mean(sc["BC"])))); macro("HsDaggerTwoMean", intf(round(np.mean(sc["DAgger 2"]))))
    macro("HsDaggerOneMean", intf(round(np.mean(sc["DAgger 1"]))))
    oracle = json.load(open(HS / "oracle-replay.json"))
    macro("HsOracleMoves", intf(sum(v["summary"]["moves"] for v in oracle.values())))
    macro("HsOracleProblems", intf(sum(v["summary"]["problems"] for v in oracle.values())))
    macro("HsSpawnFour", num(100 * oracle["expectimax.jsonl"]["summary"]["spawn_four_fraction"], 2))

# ---------------------------------------------------------------- macros
write("macros.tex", "\n".join(rf"\newcommand{{\{k}}}{{{v}}}" for k, v in macros.items()) + "\n")
if MISSING: print("WARNING missing/unmapped:", MISSING, file=sys.stderr)
print(f"wrote {len(list(OUT.iterdir()))} files to {OUT}; confirmatory={'present' if CA.exists() else 'absent'}")
