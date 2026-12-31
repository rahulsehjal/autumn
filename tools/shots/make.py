"""The pictures for GitHub and the Microsoft Store, made with one command:

    python -I -X utf8 tools/shots/make.py [--no-build] [only these, such as 03 07]

1. examples/shots.rs paints the real parts of Autumn, with nothing behind them.
2. pictures.py puts them into pages, one for each picture.
3. Chrome takes a photo of each page, without a window and with a new, empty profile.
4. Everything is made smaller, checked, and written to docs/screenshots (for GitHub),
   store/screenshots and store/logos (for the Store).

It needs Python with Pillow, and Chrome or Edge. CARGO says how to build, if it is not
just "cargo", and WORK is a folder for what is only needed meanwhile.
"""
import html, json, os, shlex, shutil, struct, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WORK = Path(os.environ.get("WORK") or ROOT / "target" / "shots").resolve()
FONT = ROOT / "assets" / "PlusJakartaSans.ttf"
LOGO = ROOT / "assets" / "logo"
BROWSERS = [r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"]
# As in shots.rs: the screen in the picture, and its taskbar.
SCREEN, TASKBAR = (2202, 858), 63


# ---- The parts ----

def icons():
    """Reicon, as the app has it: name -> the inside of an SVG in a box of 24."""
    out = {}
    for part in (ROOT / "assets/reicon.txt").read_text("utf8").split("\n= ")[1:]:
        head, *lines = part.strip().splitlines()
        name, _, *moved = head.split()
        size, x, y = [float(v) for v in moved] if moved else (1, 0, 0)
        paths = ""
        for line in lines:
            rule, d = line.split(" ", 1)
            look = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"' if rule == "line" else f'fill="currentColor" fill-rule="{rule}"'
            paths += f'<path {look} d="{d}"/>'
        out[name] = f'<g transform="translate({x} {y}) scale({size})">{paths}</g>'
    return out


ICONS = icons()


def icon(name, size, colour="currentColor", more=""):
    return f'<svg width="{size}" height="{size}" viewBox="0 0 24 24" style="color:{colour};{more}">{ICONS[name]}</svg>'


def font(size, weight):
    f = ImageFont.truetype(str(FONT), 100)
    f.set_variation_by_axes([weight])
    return lambda text: f.getlength(text) * size / 100


def read_pieces():
    """From the raw points of shots.rs to PNG, whose colours are not multiplied."""
    all = json.loads((WORK / "pieces/pieces.json").read_text("utf8"))
    for name, p in all.items():
        if isinstance(p, dict):
            raw = (WORK / f"pieces/{name}.raw").read_bytes()
            Image.frombuffer("RGBa", tuple(p["size"]), raw, "raw", "BGRa", 0, 1).convert("RGBA").save(WORK / f"pieces/{name}.png", compress_level=1)
    return all


# ---- One picture ----

class Part:
    """A piece of Autumn in its place on the screen."""

    def __init__(self, x, y, facts):
        self.x, self.y, self.facts = x, y, facts
        s = facts["sheet"]
        self.left, self.top, self.wide, self.high = x + s[0], y + s[1], s[2], s[3]
        self.right, self.bottom = self.left + self.wide, self.top + self.high

    def spot(self, name, across=0.5, down=0.5):
        """A place on something with this name. Several names: the first that is there."""
        all = self.facts["spots"]
        for n in name if isinstance(name, tuple) else (name,):
            # "*" stands for any beginning.
            n = next((k for k in all if k.endswith(n[1:])), n) if n[0] == "*" else n
            if n in all:
                a = all[n]
                return self.x + a[0] + a[2] * across, self.y + a[1] + a[3] * down
        raise SystemExit(f"nothing is called {name}. There is: {', '.join(self.facts['spots'])}")

    def edge(self, across=0.5, down=0.5):
        return self.left + self.wide * across, self.top + self.high * down


class Picture:
    def __init__(self, pieces, name, badge, icon, first, second, under, top, low, room, floor, accent, colour, mid=None):
        self.pieces, self.name, self.badge, self.icon, self.first, self.second, self.under = pieces, name, badge, icon, first, second, under
        self.look = {"top": top, "mid": mid or top, "low": low, "room": room, "floor": floor, "accent": accent, "badge": colour}
        self.body, self.over, self.dark, self.wires, self.outside = [], [], [], [], []
        self.framed, self.shift = True, 0

    icon_of = staticmethod(icon)

    def html(self, text):
        self.body.append(text)

    def piece(self, name, x=None, y=None, right=None, bottom=None, middle=None, spot=None, opacity=1, dark=True):
        """Puts a piece there without making it larger or smaller, so that it stays
        sharp. The numbers are about its sheet, without the shadow, or about a spot."""
        f = self.pieces[name]
        s = f["sheet"]
        if spot:
            a = f["spots"][spot]
            x, y = x - a[0], y - a[1]
        else:
            x = x if x is not None else middle - s[2] / 2 if middle is not None else right - s[2]
            y = (y if y is not None else bottom - s[3]) - s[1]
            x -= s[0]
        x, y = round(x), round(y)
        if name.startswith("page-"):
            # The shadow of a window ends in a line that one would see here, so it gets
            # one that is as soft as all others.
            a = [round(v) for v in s]
            self.html(f'<div class="sheet" style="left:{x + a[0]}px;top:{y + a[1]}px;width:{a[2]}px;height:{a[3]}px;border-radius:{f["round"]}px"><img src="pieces/{name}.png" style="margin:-{a[1]}px 0 0 -{a[0]}px"></div>')
        else:
            self.html(f'<img class="piece" src="pieces/{name}.png" style="left:{x}px;top:{y}px;opacity:{opacity}">')
        p = Part(x, y, f)
        if dark:
            self.dark.append((p.left, p.top, p.wide, p.high))
        return p

    def window(self, x, y, w, h, inside, more=""):
        self.html(f'<div class="window" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;{more}">{inside}</div>')

    def card_size(self, title, line, big=True):
        n, a, b, high = (50, 31, 24, 128) if big else (42, 26, 20.5, 98)
        wide = max(font(a, 750)(title) * 0.98, font(b, 500)(line)) + n + (22 + 20 + 32 if big else 17 + 16 + 27)
        return round(wide), high

    def card(self, n, title, line, x=None, y=0, middle=None, right=None, big=True, wide=None):
        """A white card. Says where it is: left, top, width and height."""
        w, h = self.card_size(title, line, big)
        w = wide or w
        x = round(x if x is not None else middle - w / 2 if middle is not None else right - w)
        num, a, b, pad, gap, r = (50, 31, 24, 22, 20, 15) if big else (42, 26, 20.5, 17, 16, 13)
        self.over.append(f'<div class="card" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;padding-left:{pad}px"><i style="width:{num}px;height:{num}px;border-radius:{r}px;font-size:{num * .46:.1f}px;margin-right:{gap}px">{n}</i><div><b style="font-size:{a}px;line-height:{a * 1.3:.1f}px">{html.escape(title)}</b><s style="font-size:{b}px;line-height:{b * 1.5:.1f}px">{html.escape(line)}</s></div></div>')
        return x, y, w, h

    def wire(self, n, a, b, start="v", end="v", pull=0.5):
        """A dotted curve from a numbered dot at `a` to `b`. It leaves and arrives
        upright (v) or level (h)."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        one = (a[0], a[1] + dy * pull) if start == "v" else (a[0] + dx * pull, a[1])
        two = (b[0], b[1] - dy * pull) if end == "v" else (b[0] - dx * pull, b[1])
        self.wires.append(f"M{a[0]:.1f} {a[1]:.1f}C{one[0]:.1f} {one[1]:.1f} {two[0]:.1f} {two[1]:.1f} {b[0]:.1f} {b[1]:.1f}")
        self.over.append(f'<div class="dot" style="left:{a[0]:.0f}px;top:{a[1]:.0f}px">{n}</div>')

    def page(self):
        style = (HERE / "style.css").read_text("utf8").replace("FONT", FONT.as_uri())
        look = ";".join(f"--{k}:{v}" for k, v in self.look.items())
        inside = "".join(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{min(h / 2, 26)}"/>' for x, y, w, h in self.dark)
        lines = lambda colour: "".join(f'<path stroke="{colour}" d="{d}"/>' for d in self.wires)
        wires = f'<svg class="wires"><defs><clipPath id="dark">{inside}</clipPath></defs><g>{lines("#4a4744")}</g><g clip-path="url(#dark)">{lines("#111110")}{lines("#ffffff")}</g></svg>'
        mark = (LOGO / "autumn-icon-256.png").as_uri()
        bar = '<div class="taskbar">' + '<b style="background:#4a80d6"></b><b></b><b style="background:#e8bd5c"></b>' + f'<img src="{mark}">' + "<b></b>" * 3 + "</div>"
        body = "".join(self.body)
        framed = f'<div class="frame"></div><div class="screen">{bar}{body}{wires}{"".join(self.over)}</div>' if self.framed else ""
        return f'''<!DOCTYPE html><html lang="en"><meta charset="utf-8"><title>{self.name}</title><style>{style}</style><body style="{look};--shift:{self.shift}px">
<div class="ground"></div>{"".join(self.outside)}
<div class="head badge"><div><i>{icon(self.icon, 24, "#fff")}</i>{self.badge}</div></div>
<h1 class="head">{self.first} <em>{self.second}</em></h1><div class="head under">{self.under}</div>
{framed}
<div class="footer"><img src="{mark}"><strong>Autumn</strong></div><div class="footer right">{icon("Globe", 27, "#6d6a64")}<span>autumnbot.site</span></div></body></html>'''


# ---- From pages to files ----

def browser():
    for b in [os.environ.get("BROWSER", ""), *BROWSERS]:
        if b and Path(b).exists():
            return b
    raise SystemExit("Chrome or Edge is needed. BROWSER can say where it is.")


def photo(page, wide=2560, high=1440):
    """A new profile for each, so that several can run and none is that of the user."""
    to, profile = page.with_suffix(".png"), WORK / "profile" / page.stem
    to.unlink(missing_ok=True)
    # The window is higher than the page, because some versions keep room for bars.
    subprocess.run([browser(), "--headless=new", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--mute-audio", "--hide-scrollbars",
        "--force-device-scale-factor=1", "--force-color-profile=srgb", "--allow-file-access-from-files", "--default-background-color=00000000", f"--window-size={wide},{high + 200}", "--virtual-time-budget=4000", f"--screenshot={to}", page.as_uri()],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=120)
    if not to.exists():
        raise SystemExit(f"{page.name}: the browser took no picture")
    shot = Image.open(to)
    if shot.width != wide or shot.height < high:
        raise SystemExit(f"{page.name}: {shot.size} instead of {wide} x {high}")
    return shot.crop((0, 0, wide, high))


def keep(shot, to, size=None):
    to.parent.mkdir(parents=True, exist_ok=True)
    if size:
        shot = shot.resize(size, Image.LANCZOS)
    shot.save(to, optimize=True)
    if shot.width > 1000:
        print(f"{to.relative_to(ROOT)}: {shot.width} x {shot.height}, {to.stat().st_size / 1e6:.2f} MB")
    if to.stat().st_size > 3e6:
        raise SystemExit("That is more than 3 MB.")


def build():
    run = shlex.split(os.environ.get("CARGO", "cargo")) + ["build", "--example", "shots", "--message-format=json"]
    done = subprocess.run(run, cwd=ROOT, stdout=subprocess.PIPE, text=True, encoding="utf8")
    made = [m for m in map(json.loads, filter(lambda l: l.startswith("{"), done.stdout.splitlines())) if m.get("executable") and m["target"]["name"] == "shots"]
    if done.returncode or not made:
        raise SystemExit("shots.rs could not be built")
    exe = Path(made[-1]["executable"])
    shutil.copy2(exe, WORK / "shots.exe")
    # Its libraries lie one folder higher up.
    return {**os.environ, "PATH": f"{exe.parent.parent};{os.environ['PATH']}"}


def main():
    sys.stdout.reconfigure(encoding="utf8")
    args = sys.argv[1:]
    (WORK / "pieces").mkdir(parents=True, exist_ok=True)
    if "--no-build" not in args:
        subprocess.run([WORK / "shots.exe", WORK / "pieces"], check=True, env=build())
    only = [a for a in args if not a.startswith("--")]
    sys.dont_write_bytecode = True  # no folder with a cache between the sources
    sys.path.insert(0, str(HERE))
    import pictures
    pieces = read_pieces()
    jobs = []
    for i, p in enumerate(pictures.all(lambda *a, **k: Picture(pieces, *a, **k)), 1):
        if not only or f"{i:02}" in only:
            page = WORK / f"{i:02}-{p.name}.html"
            page.write_text(p.page(), "utf8")
            jobs.append((i, p.name, page))
    with ThreadPoolExecutor(4) as pool:
        shots = list(pool.map(lambda j: photo(j[2]), jobs))
    for (i, name, _), shot in zip(jobs, shots):
        shot = shot.convert("RGB")
        keep(shot, ROOT / f"store/screenshots/{i:02}-{name}.png")
        keep(shot, ROOT / f"docs/screenshots/{name}.png", (1600, 900))
    if not only:
        style = (HERE / "style.css").read_text("utf8").replace("FONT", FONT.as_uri())
        for make, size, to in [(pictures.social, (1280, 640), "docs/social-preview.png"), (pictures.art, (1920, 1080), "store/hero-art-1920x1080.png"),
                (pictures.cover(1440, 2160, 860, 800, 1450, "Talk to your PC.<br>It just does it."), (1440, 2160), "store/poster-1440x2160.png"),
                (pictures.cover(2160, 2160, 940, 800, 1480, "Talk to your PC. It just does it."), (2160, 2160), "store/box-2160x2160.png")]:
            page = WORK / f"{make.__name__}.html"
            page.write_text(make(pieces, style, LOGO.as_uri(), icon), "utf8")
            keep(photo(page, *size).convert("RGB"), ROOT / to)
        pictures.logos(LOGO, ROOT / "store/logos", keep)


if __name__ == "__main__":
    main()
