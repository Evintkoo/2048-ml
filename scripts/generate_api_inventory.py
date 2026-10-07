#!/usr/bin/env python3
"""Generate the root-crate API inventory (plans/08-Research-Report/04-Appendix/01-code-reference.md).

Source scan, not `cargo doc`: every `pub` item in src/ (outside `#[cfg(test)]` tails) is listed
with its module, kind, signature, first doc line, and file:line, plus the CLI surface declared
with clap derive in src/main.rs. The output is deterministic (no timestamps) so CI can run

    python3 scripts/generate_api_inventory.py --check

to fail when the committed inventory is stale. Regenerate with no flags.
Limits: a line-based scanner; macro-generated items and items re-exported through globs are not
discovered. The `automl/` submodule is out of scope (see its own documentation).
"""
import argparse
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "reports" / "api_inventory"
ITEM = re.compile(
    r"^(?P<indent>\s*)pub(?:\((?:crate|super|self)\))?\s+(?:async\s+|const\s+(?=fn)|unsafe\s+)*"
    r"(?P<kind>fn|struct|enum|trait|type|const|static|mod|use)\s+(?P<name>[A-Za-z_][A-Za-z0-9_]*|\{|[A-Za-z_:*{},\s]+;)"
)
FIELD = re.compile(r"^\s+pub\s+(?P<name>[a-z_][a-z0-9_]*)\s*:\s*(?P<type>[^,]+),?\s*$")
IMPL = re.compile(r"^(?P<indent>\s*)impl(?:<[^>]*>)?\s+(?:(?P<trait>[A-Za-z_:<>]+)\s+for\s+)?(?P<ty>[A-Za-z_][A-Za-z0-9_:]*)")


def module_name(path):
    rel = path.relative_to(ROOT / "src").with_suffix("")
    parts = list(rel.parts)
    if parts[-1] == "mod":
        parts.pop()
    return "::".join(["crate"] + parts) if parts != ["lib"] else "crate"


def signature(lines, i):
    out = []
    for line in lines[i:i + 8]:
        text = line.strip()
        cut = min([p for p in (text.find("{"), text.find(";")) if p != -1] or [len(text)])
        out.append(text[:cut].strip())
        if cut != len(text):
            break
    return re.sub(r"\s+", " ", " ".join(out)).strip().rstrip(",")


def doc_summary(lines, i):
    j = i - 1
    while j >= 0 and lines[j].strip().startswith("#["):
        j -= 1
    docs = []
    while j >= 0 and lines[j].strip().startswith("///"):
        docs.append(lines[j].strip()[3:].strip())
        j -= 1
    return docs[-1] if docs else ""


def scan(path):
    lines = path.read_text().splitlines()
    end = next((n for n, l in enumerate(lines) if l.startswith("#[cfg(test)]")), len(lines))
    lines = lines[:end]
    module = module_name(path)
    items = []
    impl_stack = []  # (indent, label)
    struct_stack = []  # (indent, name)
    for n, line in enumerate(lines):
        stripped = line.strip()
        indent = len(line) - len(line.lstrip())
        while impl_stack and stripped == "}" and indent == impl_stack[-1][0]:
            impl_stack.pop()
        while struct_stack and stripped.startswith("}") and indent == struct_stack[-1][0]:
            struct_stack.pop()
        m = IMPL.match(line)
        if m and not stripped.startswith("//"):
            label = m.group("ty") + (f" (impl {m.group('trait')})" if m.group("trait") else "")
            if stripped.endswith("{"):
                impl_stack.append((indent, label))
            continue
        item = ITEM.match(line)
        if item and not stripped.startswith("//"):
            kind, name = item.group("kind"), item.group("name")
            owner = impl_stack[-1][1] if impl_stack and kind == "fn" else None
            sig = signature(lines, n)
            items.append({"module": module, "kind": kind, "name": name if kind != "use" else sig,
                          "owner": owner, "signature": sig, "doc": doc_summary(lines, n),
                          "location": f"{path.relative_to(ROOT)}:{n + 1}"})
            if kind in ("struct", "enum") and stripped.endswith("{"):
                struct_stack.append((indent, name))
            continue
        field = FIELD.match(line)
        if field and struct_stack:
            items.append({"module": module, "kind": "field", "name": f"{struct_stack[-1][1]}.{field.group('name')}",
                          "owner": None, "signature": f"{field.group('name')}: {field.group('type').strip()}",
                          "doc": doc_summary(lines, n), "location": f"{path.relative_to(ROOT)}:{n + 1}"})
    return items


def cli_surface():
    """Subcommands and flags declared with clap derive in src/main.rs."""
    lines = (ROOT / "src" / "main.rs").read_text().splitlines()
    commands = []
    enum = variant = None
    doc = ""
    for n, line in enumerate(lines):
        s = line.strip()
        if s.startswith("#[cfg(test)]"):
            break
        m = re.match(r"enum (\w*Command\w*|Commands)\s*\{", s)
        if m:
            enum, variant = m.group(1), None
            continue
        if enum and line.startswith("}"):
            enum = variant = None
            continue
        if not enum:
            continue
        if s.startswith("///"):
            doc = s[3:].strip()
            continue
        v = re.match(r"^    ([A-Z][A-Za-z0-9]*)\s*(\{|,)", line)
        if v:
            variant = {"enum": enum, "variant": v.group(1), "doc": doc, "flags": [], "location": f"src/main.rs:{n + 1}"}
            commands.append(variant)
            doc = ""
            continue
        f = re.match(r"^        (?:pub )?([a-z_][a-z0-9_]*)\s*:\s*(.+?),?\s*$", line)
        if f and variant is not None:
            if f.group(1) == "command":  # nested clap Subcommand enum, listed in its own group
                variant["flags"].append({"name": "subcommands", "type": f.group(2)})
            elif f.group(1) == "inputs":  # declared without #[arg(long)]: positional
                variant["flags"].append({"name": "<inputs>...", "type": f.group(2)})
            else:
                variant["flags"].append({"name": "--" + f.group(1).replace("_", "-"), "type": f.group(2)})
        if not s.startswith("#["):
            doc = ""
    return commands


def build():
    items = []
    for path in sorted((ROOT / "src").rglob("*.rs")):
        items.extend(scan(path))
    return {"scope": "root crate game2048-ml (src/), source scan; automl/ submodule excluded",
            "item_count": len(items), "items": items, "cli": cli_surface()}


def esc(text):
    return text.replace("|", "\\|")


def markdown(data):
    out = ["# Root crate API inventory", "",
           "Generated by `scripts/generate_api_inventory.py` (source scan of `src/`; do not edit by hand).",
           "Regenerate after any `pub` change; CI runs `--check`. Scope: root crate only; the `automl/` submodule",
           "has its own documentation. Line-based scan: macro-generated items and glob re-exports are not discovered.", "",
           f"Total public items and fields: **{data['item_count']}**.", ""]
    by_module = {}
    for item in data["items"]:
        by_module.setdefault(item["module"], []).append(item)
    counts = {m: len([i for i in v if i["kind"] != "field"]) for m, v in by_module.items()}
    out += ["| Module | Public items (excluding fields) |", "|---|---:|"]
    out += [f"| `{m}` | {counts[m]} |" for m in sorted(by_module)] + [""]
    for module in sorted(by_module):
        out += [f"## `{module}`", "", "| Kind | Item | Signature | Doc | Location |", "|---|---|---|---|---|"]
        for i in by_module[module]:
            name = f"{i['owner']}::{i['name']}" if i["owner"] else i["name"]
            sig, doc = esc(i["signature"]), esc(i["doc"])
            out.append(f"| {i['kind']} | `{name}` | `{sig}` | {doc} | {i['location']} |")
        out.append("")
    out += ["## Command-line surface (`src/main.rs`, clap derive)", "",
            "| Group | Command | Flags and positional arguments | Doc | Location |", "|---|---|---|---|---|"]
    for c in data["cli"]:
        flags = ", ".join(f"`{f['name']}`: `{f['type']}`" for f in c["flags"]) or "(none)"
        out.append(f"| {c['enum']} | `{c['variant']}` | {esc(flags)} | {c['doc']} | {c['location']} |")
    out.append("")
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if committed inventory is stale")
    args = parser.parse_args()
    data = build()
    rendered = {"api-inventory.json": json.dumps(data, indent=1) + "\n", "api-inventory.md": markdown(data)}
    if args.check:
        stale = [n for n, text in rendered.items() if not (OUT_DIR / n).exists() or (OUT_DIR / n).read_text() != text]
        if stale:
            print(f"stale API inventory: {stale}; run scripts/generate_api_inventory.py", file=sys.stderr)
            sys.exit(1)
        print(f"API inventory current ({data['item_count']} items)")
        return
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, text in rendered.items():
        (OUT_DIR / name).write_text(text)
    print(f"wrote {data['item_count']} items, {len(data['cli'])} CLI commands to {OUT_DIR}")


if __name__ == "__main__":
    main()
