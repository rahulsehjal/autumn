"""Collects the licences of the Rust crates that end up in autumn.exe, without the
internet, from the crates that cargo has already downloaded:

    python tools/licences.py            writes licences/RUST-CRATES.md
    python tools/licences.py --check    only says whether that file is up to date

Where a crate can be had under several licences, the first of WANTED is taken."""
import json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TO = ROOT / "licences" / "RUST-CRATES.md"
FOR = "x86_64-pc-windows-msvc"
WANTED = ["MIT", "BSD-3-Clause", "BSD-2-Clause", "Apache-2.0", "Zlib"]
# How the file with this licence is called.
FILES = {"MIT": r"licen[sc]e[-_.]mit", "BSD-3-Clause": r"licen[sc]e[-_.]bsd", "BSD-2-Clause": r"licen[sc]e[-_.]bsd", "Apache-2.0": r"licen[sc]e[-_.]apache", "Zlib": r"licen[sc]e[-_.]zlib"}


def cargo(*args):
    return subprocess.run(["cargo", *args, "--offline", "--locked"], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def linked():
    """The name and the version of all that is linked: nothing that only builds or tests."""
    out = cargo("tree", "-e", "normal,no-proc-macro", "--target", FOR, "--prefix", "none", "-f", "{p}")
    all = {tuple(l.split()[:2]) for l in out.splitlines() if l.strip()}
    return {(n, v.lstrip("v")) for n, v in all if n != "wingman"}


def texts(folder, licence):
    """The licence that is taken, and the files with it and with all notices."""
    options = [o for o in WANTED if re.search(rf"\b{re.escape(o)}\b", licence)]
    if not options or " AND " in licence:
        sys.exit(f"{folder.name}: please look at the licence {licence!r} yourself")
    all = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(licen[sc]e|copying|notice|copyright)", f.name, re.I))
    notices = [f for f in all if re.match(r"(notice|copyright)", f.name, re.I)]
    for o in options:
        if found := [f for f in all if re.match(FILES[o], f.name, re.I)]:
            return o, found[:1] + notices
    # A single file, without a name for its licence, belongs to the first one.
    if plain := [f for f in all if re.fullmatch(r"(licen[sc]e|copying)(\.(md|txt))?", f.name, re.I)]:
        return options[0], plain[:1] + notices
    return options[0], notices


def main():
    known = {(p["name"], p["version"]): p for p in json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", FOR))["packages"]}
    table, by_text, bare = [], {}, []
    for name, version in sorted(linked()):
        p = known[name, version]
        # An old way to write "or".
        licence = (p["license"] or "").replace("/", " OR ")
        taken, files = texts(Path(p["manifest_path"]).parent, licence)
        where = p["repository"] or "in this repository, vendor/" + name
        table.append(f"| {name} {version} | {licence} | {taken} | {where} |")
        if not files:
            bare.append(f"{name} {version} ({taken})")
        for f in files:
            text = "\n".join(l.rstrip() for l in f.read_text(encoding="utf-8", errors="replace").strip().splitlines())
            by_text.setdefault(text, []).append(f"{name} {version}")
    out = ["# The Rust crates in autumn.exe", "", "Written by `tools/licences.py`. Please do not change it by hand.", "",
           "| Crate | Offered under | Taken under | Source |", "|---|---|---|---|", *table, ""]
    if bare:
        out += ["No licence file comes with these crates. Their Cargo.toml names the licence, whose words are below: " + ", ".join(bare) + ".", ""]
    for text, crates in sorted(by_text.items(), key=lambda t: t[1]):
        out += ["## " + ", ".join(crates), "", "```text", text.replace("```", "'''"), "```", ""]
    new = "\n".join(out)
    if "--check" in sys.argv:
        if not TO.is_file() or TO.read_text(encoding="utf-8") != new:
            sys.exit("licences/RUST-CRATES.md is out of date: python tools/licences.py")
        return print("licences/RUST-CRATES.md is up to date")
    TO.parent.mkdir(exist_ok=True)
    TO.write_text(new, encoding="utf-8", newline="\n")
    print(f"{len(table)} crates, {len(by_text)} texts, without a file: {', '.join(bare) or 'none'}")


main()
