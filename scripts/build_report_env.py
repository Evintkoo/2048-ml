#!/usr/bin/env python3
"""Write report/generated/environment.tex: engine, package and source versions used for this build."""
import re, subprocess, sys, platform, datetime, shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "report" / "generated" / "environment.tex"
PKGS = ["biblatex", "biblatex-iso690", "iso-numeric", "booktabs", "longtable", "hyperref", "geometry", "microtype", "graphicx",
        "amsmath", "amssymb", "xurl", "caption", "csquotes", "babel", "enumitem", "lmodern", "fontenc", "inputenc", "array", "tabularx"]
FILES = {"biblatex": "biblatex.sty", "biblatex-iso690": "iso.bbx", "iso-numeric": "iso-numeric.bbx", "booktabs": "booktabs.sty",
         "longtable": "longtable.sty", "hyperref": "hyperref.sty", "geometry": "geometry.sty", "microtype": "microtype.sty",
         "graphicx": "graphicx.sty", "amsmath": "amsmath.sty", "amssymb": "amssymb.sty", "xurl": "xurl.sty", "caption": "caption.sty",
         "csquotes": "csquotes.sty", "babel": "babel.sty", "enumitem": "enumitem.sty", "lmodern": "lmodern.sty",
         "fontenc": "fontenc.sty", "inputenc": "inputenc.sty", "array": "array.sty", "tabularx": "tabularx.sty"}

def run(*cmd, cwd=None):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, cwd=cwd, timeout=60)
        return (r.stdout + r.stderr).strip()
    except Exception as e:
        return f"unavailable ({e.__class__.__name__})"

def esc(s):
    s = re.sub(r"([&%#_{}$])", r"\\\1", s).replace("~", r"\textasciitilde{}").replace("^", r"\textasciicircum{}")
    s = re.sub(r"(/|[0-9a-f]{12})", r"\1\\allowbreak{}", s)  # let long paths/hashes wrap
    return s
def first(s): return s.splitlines()[0] if s else "unavailable"

def pkg_version(name):
    f = run("kpsewhich", FILES[name])
    if not f or "unavailable" in f: return "not found"
    txt = Path(f).read_text(errors="ignore")
    if name == "biblatex":
        v, d = (re.search(r"\\def\\abx@%s\{([^}]*)\}" % k, txt) for k in ("version", "date"))
        if v and d: return f"{d.group(1)} v{v.group(1)}"
    m = re.search(r"\\Provides(?:Package|File)\s*\{[^}]*\}\s*%?\s*\[([^\]]*)\]", Path(f).read_text(errors="ignore")[:6000], re.S)
    return " ".join(m.group(1).split()) if m else "version string not found"

rows = [("TeX engine (pdflatex)", first(run("pdflatex", "--version"))), ("latexmk", " ".join(run("latexmk", "--version").split())[:90]),
        ("biber", first(run("biber", "--version"))), ("TeX Live tree", run("kpsewhich", "-var-value=TEXMFDIST")),
        ("Python", platform.python_version()), ("Platform", f"{platform.system()} {platform.release()} {platform.machine()}")]
for mod in ("numpy", "pandas", "matplotlib"):
    v = run(sys.executable, "-c", f"import {mod};print({mod}.__version__)")
    rows.append((mod, v))
rows.append(("root commit", run("git", "-C", str(ROOT), "rev-parse", "HEAD")[:40]))
dirty = run("git", "-C", str(ROOT), "status", "--porcelain", "--", "report", "scripts", "reports", "plans")
rows.append(("working tree (report/scripts/reports/plans)", "clean" if not dirty else f"{len(dirty.splitlines())} modified/untracked paths at build time"))
rows.append(("AutoML submodule commit", run("git", "-C", str(ROOT / "automl"), "rev-parse", "HEAD")[:40]))
rows.append(("build timestamp (UTC)", datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M")))
t1 = "\\begin{tabular}{p{0.28\\linewidth}p{0.58\\linewidth}}\n\\toprule\nComponent & Version / value \\\\ \\midrule\n" + \
     "\n".join(f"{esc(a)} & {esc(b)} \\\\" for a, b in rows) + "\n\\bottomrule\n\\end{tabular}\n"
t2 = "\\begin{tabular}{p{0.18\\linewidth}p{0.68\\linewidth}}\n\\toprule\nPackage & Version string (\\texttt{\\textbackslash Provides} line) \\\\ \\midrule\n" + \
     "\n".join(f"{esc(p)} & {esc(pkg_version(p))} \\\\" for p in PKGS) + "\n\\bottomrule\n\\end{tabular}\n"
OUT.write_text("\\begin{center}\\small\n" + t1 + "\n\\medskip\n\n" + t2 + "\\end{center}\n")
print("wrote", OUT)
