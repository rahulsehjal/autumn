"""Makes a clean copy of the last commit for the public, with a history of its own
that has one commit, so that nothing from before is in it:

    python tools/export.py <empty folder> [--login <name on GitHub>] [--repo autumn]
    python tools/export.py --check        only looks for what must not be public

The login takes the place of OWNER in all addresses, and the commit gets the address
that GitHub hides behind it. Nothing is sent anywhere: that is for its owner to do."""
import argparse, io, os, re, subprocess, sys, tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Such files stay at home, whoever has added them.
PRIVATE = re.compile(r"(^|/)(\.claude|\.wingman|target|dist|LaunchVideo[^/]*|notes|briefs|personal|recordings)(/|$)|\.(wav|mp3|m4a|mp4|mov|gguf|onnx|log|raw|pem|key|env)$|(^|/)(CLAUDE\.md|out[^/]*\.txt)$", re.I)
NEEDED = ["Cargo.lock", ".cargo/config.toml", "LICENSE", "THIRD-PARTY.md", "PRIVACY.md", "README.md", "vendor/loqui-g2p/Cargo.toml", "licences/RUST-CRATES.md", ".github/workflows/build.yml"]
FINDS = {
    "a key": rb"sk-(?:proj-|ant-)?(?=[A-Za-z0-9_-]*[A-Za-z][0-9])[A-Za-z0-9_-]{24,}|AIza[A-Za-z0-9_-]{35}|gsk_[A-Za-z0-9]{30,}|xai-[A-Za-z0-9]{30,}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_\w{30,}|hf_[A-Za-z0-9]{30,}|-----BEGIN [A-Z ]*PRIVATE KEY",
    "a path of somebody's PC": rb"[A-Za-z]:[\\/]{1,2}Users[\\/]{1,2}(?!a\b|x\b|me\b|\.\.\.)[\w.-]+|/(?:home|c/Users)/(?!runner)[\w.-]+|AppData[\\/]{1,2}Local[\\/]{1,2}Temp|scratchpad",
    "an email address": rb"[A-Za-z0-9._+-]+@(?!example\.|users\.noreply\.github\.com)[A-Za-z0-9-]+\.(?:com|org|net|in|ca|de|io|dev)\b",
}
# These are made up, or stand in a licence.
FINE = {b"me@gmail.com", b"jean.dupont@gmail.com", b"ana@gmail.com", b"sam@example.com", b"bank.com@other.com", b"bank.com@evil.com", b"noreply@anthropic.com"}


def git(*args, where=ROOT, **more):
    return subprocess.run(["git", *args], cwd=where, check=True, capture_output=True, **more).stdout


def files():
    """What the last commit holds: names and contents."""
    with tarfile.open(fileobj=io.BytesIO(git("archive", "--format=tar", "HEAD"))) as t:
        # The texts and pictures for the Microsoft Store are for its owner.
        return {m.name: t.extractfile(m).read() for m in t.getmembers() if m.isfile() and not m.name.startswith("store/")}


def look(all, words=()):
    bad = [f"{n} is missing" for n in NEEDED if n not in all]
    if "src/claude.rs" in all:
        bad.append("this is the personal edition of its owner")
    me = os.environ.get("USERNAME", "").encode()
    for name, data in all.items():
        if PRIVATE.search(name):
            bad.append(f"{name} is private")
        # What this script looks for stands in it, and those are lists of words.
        if name == "tools/export.py" or name.startswith("vendor/loqui-g2p/data/"):
            continue
        for what, pattern in FINDS.items():
            for m in re.finditer(pattern, data):
                if m[0] not in FINE:
                    bad.append(f"{name}:{data.count(10, 0, m.start()) + 1}: {what}")
        # The name of this user in a path, however it is written.
        if len(me) > 2 and re.search(rb"[\\/]" + re.escape(me) + rb"[\\/]", data, re.I):
            bad.append(f"{name}: the name of this Windows user in a path")
        bad += [f"{name}: {w!r} is on the list of private words" for w in words if w.lower().encode() in data.lower()]
        if len(data) > 50_000_000:
            bad.append(f"{name} is too large for GitHub")
    return bad


p = argparse.ArgumentParser()
p.add_argument("to", nargs="?")
p.add_argument("--login")
p.add_argument("--repo", default="autumn")
p.add_argument("--words", type=Path, help="a file with words that must not be in it, one in each line")
p.add_argument("--check", action="store_true")
a = p.parse_args()
all = files()
if bad := look(all, [w for w in a.words.read_text("utf8").splitlines() if w] if a.words else ()):
    sys.exit("Not for the public yet:\n  " + "\n  ".join(bad))
print(f"{len(all)} files, {sum(map(len, all.values())) / 1e6:.1f} MB, and nothing private found")
if git("status", "--porcelain").strip():
    print("What has not been committed is not in it.")
for name, data in all.items():
    if name.endswith(".md") and not name.startswith("vendor/"):
        # Links that begin with ../../ are for pages of GitHub.
        for link in re.findall(r"""\]\(([^)#\s]+)|src="([^"]+)\"""", data.decode()):
            link = next(filter(None, link))
            if "://" not in link and not link.startswith(("../../", "mailto:")) and os.path.normpath(os.path.join(os.path.dirname(name), link)).replace("\\", "/") not in all:
                print(f"{name} speaks of {link}, which is not there")
if a.check:
    sys.exit()
if not a.to:
    sys.exit("Where to? Please name an empty folder.")
if a.login and not re.fullmatch(r"[A-Za-z0-9](?:-?[A-Za-z0-9]){0,38}", a.login):
    sys.exit("This is not a login of GitHub.")
to = Path(a.to).resolve()
if to.exists() and any(to.iterdir()):
    sys.exit(f"{to} is not empty")
if to == ROOT or ROOT in to.parents:
    sys.exit("Please take a folder outside of this one.")
to.mkdir(parents=True, exist_ok=True)
open_ends = []
for name, data in all.items():
    if a.login and name != "tools/export.py":
        data = data.replace(b"OWNER/autumn", f"{a.login}/{a.repo}".encode()).replace(b"@OWNER", b"@" + a.login.encode())
    if b"OWNER/autumn" in data or b"@OWNER" in data:
        open_ends += [name] if name != "tools/export.py" else []
    f = to / name
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(data)
mail = f"{a.login}@users.noreply.github.com" if a.login else "noreply@localhost"
who = ["-c", "user.name=Rahul Sehjal", "-c", f"user.email={mail}", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false", "-c", "core.excludesFile="]
version = re.search(rb'^version = "(.+?)"', all["Cargo.toml"], re.M)[1].decode()
git("-c", "init.templateDir=", "init", "-b", "main", where=to)
# Some of them are named in .gitignore, or somebody's own list of such files.
git(*who, "add", "-f", ".", where=to)
git(*who, "commit", "-m", f"Autumn {version}", where=to)
here = set(git("ls-tree", "-r", "-z", "--name-only", "HEAD", where=to, encoding="utf-8").split("\0")) - {""}
if here != set(all):
    sys.exit(f"not the same files: {sorted(here ^ set(all))}")
print(f"{to} is ready, with one commit by Rahul Sehjal <{mail}>")
if open_ends:
    print("OWNER still stands for the login in: " + ", ".join(open_ends))
