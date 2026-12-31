"""Makes the zip that people download:

    python tools/pack.py [--build] [--draft] [folder with autumn.exe]

It goes to dist/Autumn-<version>-windows-x64.zip, with its SHA-256 beside it. All
licences have to be in it. With --draft, what is wrong is only reported.

Rust writes the paths of the crates into a program, and with them the name of who
has built it. --build builds one without that name."""
import hashlib, re, subprocess, sys, zipfile
from pathlib import Path
from parts import DLLS, LEGAL, NOTICES

ROOT = Path(__file__).resolve().parent.parent
WHERE = "https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/ThirdPartyNotices.txt"
HELLO = """Autumn, a voice assistant for Windows. https://autumnbot.site
By Rahul Sehjal, https://rahulsehjal.com

1. Unpack the whole folder. The .dll files have to stay next to autumn.exe.
2. Open autumn.exe. She shows you the rest.

Autumn is free, under the MIT License. The folder "legal" has all licences and
the privacy policy.
"""

args = [a for a in sys.argv[1:] if not a.startswith("--")]
draft = "--draft" in sys.argv
if "/OWNER/" in (ROOT / "Cargo.toml").read_text(encoding="utf-8"):
    # Without it, "Report a problem" only opens the page of the maker.
    say = "Cargo.toml does not say yet where the project is. Please put the login of GitHub in place of OWNER, or export it with tools/export.py --login."
    if not draft:
        sys.exit(say)
    print(say)
if "--build" in sys.argv:
    # This is added to the flags in .cargo/config.toml. The variable RUSTFLAGS would replace them.
    flags = f"target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix', '{Path.home()}=~', '--remap-path-prefix', '{ROOT}=autumn']"
    subprocess.run(["cargo", "build", "--release", "--locked", "--config", flags], cwd=ROOT, check=True)
built = Path(args[0]) if args else ROOT / "target" / "release"
version = re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
files = [("autumn.exe", built / "autumn.exe")] + [(d, built / d) for d in DLLS] + [("legal/" + f, ROOT / f) for f in LEGAL]
if missing := [str(p) for _, p in files if not p.is_file()]:
    say = "missing: " + ", ".join(missing) + (f"\nget {NOTICES} from {WHERE}" if ROOT / NOTICES in [p for _, p in files if not p.is_file()] else "")
    if not draft or not (built / "autumn.exe").is_file():
        sys.exit(say)
    print(say)
if other := [d for d, sha in DLLS.items() if (built / d).is_file() and hashlib.sha256((built / d).read_bytes()).hexdigest() != sha]:
    say = "not as sherpa-onnx has published them: " + ", ".join(other)
    if not draft:
        sys.exit(say)
    print(say)
if str(Path.home()).encode() in (built / "autumn.exe").read_bytes():
    say = f"{Path.home()} stands in autumn.exe. Please build it with --build."
    if not draft:
        sys.exit(say)
    print(say)
to = ROOT / "dist" / f"Autumn-{version}-windows-x64.zip"
to.parent.mkdir(exist_ok=True)
with zipfile.ZipFile(to, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    z.writestr("Autumn/READ ME.txt", HELLO.replace("\n", "\r\n"))
    for name, path in files:
        if path.is_file():
            z.write(path, "Autumn/" + name)
sha = hashlib.sha256(to.read_bytes()).hexdigest()
to.with_suffix(".zip.sha256").write_text(f"{sha}  {to.name}\n", newline="\n")
print(f"{to.relative_to(ROOT)}, {to.stat().st_size / 1e6:.1f} MB\nSHA-256 {sha}")
