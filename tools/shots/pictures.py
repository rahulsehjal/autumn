"""What is in each picture. All places are about the screen in it, which is 2202 wide
and 795 high without its taskbar. make.py has the tools."""
from PIL import Image

WIDE, HIGH = 2202, 795


# ---- Windows that belong to nobody ----

def text(x, y, size, words, weight=500, colour="#1c1c1e", more=""):
    return f'<div class="t" style="left:{x}px;top:{y}px;font-size:{size}px;line-height:{size * 1.3:.0f}px;font-weight:{weight};color:{colour};letter-spacing:-.012em;{more}">{words}</div>'


def box(x, y, w, h, colour, r=0, more=""):
    return f'<div style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;background:{colour};border-radius:{r}px;{more}"></div>'


def bar(w, title, high=58):
    """The upper edge of a window, with its name and the three buttons."""
    y = high / 2
    buttons = f'<svg style="left:{w - 176}px;top:0" width="176" height="{high}" fill="none" stroke="#77736d" stroke-width="2"><path d="M22 {y}h16M81 {y - 7}h14v14h-14zM140 {y - 8}l16 16m0-16l-16 16"/></svg>'
    return f'<div class="bar" style="height:{high}px"></div>' + (text(28, y - 15, 23, title, 600, "#4a4744") if title else "") + buttons


def scene(kind, x, y, w, h, r=14):
    """A small landscape instead of a photo."""
    art = {
        "sunset": '<defs><linearGradient id="s1" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#5a3b8c"/><stop offset=".55" stop-color="#e7688a"/><stop offset="1" stop-color="#f7a36b"/></linearGradient></defs><rect width="400" height="225" fill="url(#s1)"/><circle cx="215" cy="122" r="38" fill="#fcd98a"/><path d="M0 150Q70 122 150 146T300 142T400 128V225H0z" fill="#8a3a78"/><path d="M0 184Q90 150 190 180T400 168V225H0z" fill="#4e2560"/>',
        "lake": '<defs><linearGradient id="s2" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#8fc3e6"/><stop offset="1" stop-color="#e8f1ef"/></linearGradient></defs><rect width="400" height="225" fill="url(#s2)"/><path d="M-20 160L90 48L170 130L235 70L330 160z" fill="#6f8fb0"/><path d="M90 48L62 77L82 88L96 76L112 88L118 76zM235 70L210 93L228 101L240 92L254 100L258 91z" fill="#fff"/><path d="M200 160L330 62L430 160z" fill="#557595"/><path d="M330 62L300 85L322 98L338 86L352 94L358 88z" fill="#fff"/><rect y="156" width="400" height="69" fill="#3f86ad"/><path d="M40 178h90M170 190h120M250 172h80M90 206h110" stroke="#9fd0e4" stroke-width="4" stroke-linecap="round"/><path d="M0 160V122L14 98L26 124L38 92L52 126L62 108L76 160z" fill="#24584a"/>',
        "city": '<defs><linearGradient id="s3" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#101b3f"/><stop offset="1" stop-color="#5b4b8f"/></linearGradient></defs><rect width="400" height="225" fill="url(#s3)"/><circle cx="312" cy="52" r="22" fill="#f4ecd2"/><path d="M0 225V130h44V92h50v44h30V70h46v60h34v-30h52v46h34V96h48v50h30v-22h32V225z" fill="#141a34"/><path d="M56 106h8M74 106h8M56 124h8M74 142h8M136 86h8M152 86h8M136 106h8M152 124h8M220 114h8M238 114h8M220 134h8M302 112h8M320 112h8M302 132h8M14 146h8M184 146h8M350 160h8M372 142h8M120 160h8M256 164h8" stroke="#f6c667" stroke-width="7"/>',
        "dish": '<defs><linearGradient id="s4" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#f2c9a0"/><stop offset="1" stop-color="#d98b62"/></linearGradient></defs><rect width="400" height="225" fill="url(#s4)"/><ellipse cx="200" cy="124" rx="122" ry="84" fill="#a75f3e" opacity=".35"/><circle cx="200" cy="112" r="88" fill="#fffaf2"/><circle cx="200" cy="112" r="66" fill="#f1e5d3"/><path d="M160 122q14-46 50-44q42 4 34 40q-10 30-44 28q-34-2-40-24z" fill="#e2694a"/><path d="M168 118q34-10 66-32M174 128q36-8 66-28M190 136q26-6 48-22" stroke="#f6a98a" stroke-width="4" fill="none"/><path d="M150 92q18-22 34-6q-16 14-34 6zM232 140q22-8 26 12q-20 8-26-12z" fill="#5c9a5a"/><circle cx="232" cy="84" r="10" fill="#f6d04f"/><path d="M62 52v120M52 52v34q10 12 20 0V52M338 52q-14 36 0 62v58" stroke="#fffaf2" stroke-width="7" fill="none" stroke-linecap="round"/>',
    }[kind]
    return f'<svg style="left:{x}px;top:{y}px;border-radius:{r}px" width="{w}" height="{h}" viewBox="0 0 400 225" preserveAspectRatio="xMidYMid slice">{art}</svg>'


def mouse(x, y, high=58):
    """The pointer that everybody has. Its tip is there."""
    return f'<svg style="left:{x - 3}px;top:{y - 3}px;filter:drop-shadow(0 3px 4px rgba(0,0,0,.3))" width="{high * .8:.0f}" height="{high + 8}" viewBox="-1 -1 16 23"><path d="M0 0V17.2L4 13.4L6.6 19.4L9.4 18.2L6.8 12.3H12.2z" fill="#fff" stroke="#111" stroke-width="1.3" stroke-linejoin="round"/></svg>'


# ---- The pictures ----

def all(new):
    out = []

    # 1 ---- What she is: say it, and it happens.
    p = new("hero", "AUTUMN FOR WINDOWS", "Mic", "Talk to your PC.", "It just does it.", "Say what you want in your own words. She finds it on the screen and does it for you.",
        "#e9dccd", "#dcbd9d", "#f6eee5", "#ecdccb", "#b4683a", "#c4703c")
    x, y, w, h = 401, 28, 1400, 424
    inside = bar(w, "", 62) + box(24, 12, 310, 51, "#fff", 0, "border-radius:13px 13px 0 0") + scene("lake", 42, 25, 36, 25, 6) + text(90, 23, 21, "Videos", 600) + text(364, 23, 21, "New tab", 500, "#77736d")
    inside += box(300, 76, 760, 46, "#f3f2f0", 23) + text(328, 85, 20, "travel", 500, "#55524e") + box(1076, 76, 46, 46, "#f3f2f0", 23) + '<svg style="left:1088px;top:88px" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="#55524e" stroke-width="2.4" stroke-linecap="round"><circle cx="9.5" cy="9.5" r="6.5"/><path d="M14.5 14.5L20 20"/></svg>'
    thumb = lambda i: 40 + i * 453
    for i, (kind, name, long) in enumerate([("sunset", "Evening in the desert", "12:04"), ("lake", "Three days at the lake", "18:30"), ("city", "City at night", "9:47")]):
        inside += scene(kind, thumb(i), 140, 414, 228) + box(thumb(i) + 336, 330, 66, 28, "rgba(0,0,0,.72)", 8) + text(thumb(i) + 336, 332, 17.5, long, 600, "#fff", "width:66px;text-align:center") + text(thumb(i) + 4, 378, 23, name, 650)
    p.window(x, y, w, h, inside)
    p.dark.append((x + thumb(2), y + 140, 414, 228))
    video = lambda i, u, v: (x + thumb(i) + 414 * u, y + 140 + 228 * v)
    say = p.piece("say-video", x=262, y=496)
    tip = video(1, .47, .30)
    p.piece("pointer-click", *tip, spot="tip", dark=False)
    a = p.card(1, "Just say it", "In your own words", middle=560, y=676, big=False)
    b = p.card(2, "She finds it", "By its name or its place", middle=1175, y=676, big=False)
    c = p.card(3, "She clicks it", "With a pointer of her own", middle=1790, y=676, big=False)
    p.wire(1, (560, say.edge(.42, 1)[1]), (560, a[1]))
    p.wire(2, video(1, .68, 1), (1175, b[1]))
    p.wire(3, (tip[0] + 84, tip[1] + 66), (1790, c[1]), "h", "v", .62)
    out.append(p)

    # 2 ---- She does not wait for the end of the sentence.
    p = new("early", "NO WAITING", "Clock", "You\u2019re still talking.", "She\u2019s already on it.", "She opens and searches as soon as it is clear what you mean, while you go on with your sentence.",
        "#dde3cd", "#c6cfa9", "#f2f5e9", "#dfe6cd", "#6d862c", "#7c9a2a")
    say = p.piece("say-early", middle=WIDE / 2, y=40)
    w, h, y = 880, 372, 226
    for x, full in [(130, False), (WIDE - 130 - w, True)]:
        inside = bar(w, "", 58) + box(20, 12, 236, 47, "#fff", 0, "border-radius:13px 13px 0 0") + text(44, 22, 20, "Videos" if full else "New tab", 600)
        inside += box(150, 78, 580, 46, "#f3f2f0", 23) + text(180, 87, 20, "travel videos" if full else "", 500, "#55524e")
        for i, kind in enumerate(["lake", "sunset", "city"]):
            inside += scene(kind, 36 + i * 274, 152, 260, 146, 12) + box(36 + i * 274, 314, 200, 13, "#e9e7e3", 7) + box(36 + i * 274, 338, 130, 13, "#efedea", 7) if full else ""
        if not full:
            inside += '<svg style="left:404px;top:196px" width="72" height="72" viewBox="0 0 72 72" fill="none" stroke-width="7" stroke-linecap="round"><circle cx="36" cy="36" r="29" stroke="#eceae6"/><path d="M36 7a29 29 0 0 1 29 29" stroke="#6d862c"/></svg>'
        p.window(x, y, w, h, inside)
    a = p.card(1, "\u201cOpen the browser\u201d", "It opens while you go on talking", middle=130 + w / 2, y=644)
    b = p.card(2, "\u201c\u2026and find travel videos\u201d", "There they are, as you stop", middle=WIDE - 130 - w / 2, y=644)
    p.wire(1, say.edge(.27, 1), (130 + w / 2, y), "v", "v")
    p.wire(2, say.edge(.72, 1), (WIDE - 130 - w / 2, y), "v", "v")
    out.append(p)

    # 3 ---- Her pointer, and yours.
    p = new("pointer", "HER OWN POINTER", "Hand", "Her own pointer.", "Yours stays yours.", "The A leaves its capsule, clicks and types for you, and flies home when the work is done.",
        "#c9d6e4", "#c3ccd9", "#eaf0f5", "#d3dde8", "#4f7fb3", "#2f7fe0")
    x, y, w, h = 281, 32, 1640, 528
    inside = bar(w, "Little Harbour") + scene("dish", 40, 96, 620, 396, 18)
    inside += text(716, 92, 42, "Book a table", 750, more="letter-spacing:-.035em") + text(716, 162, 22, "Guests", 600, "#77736d") + text(1130, 162, 22, "Day", 600, "#77736d")
    for a, wide, words in [(716, 380, "2 people"), (1130, 470, "Friday, 8 January")]:
        inside += box(a, 196, wide, 62, "#f5f4f2", 14) + text(a + 22, 211, 24, words, 600)
    inside += text(716, 280, 22, "Time", 600, "#77736d")
    times = ["18:00", "18:30", "19:00", "19:30"]
    for i, t in enumerate(times):
        on = t == "19:00"
        inside += box(716 + i * 225, 314, 209, 62, "#e3edf8" if on else "#f5f4f2", 14, "box-shadow:inset 0 0 0 2.5px #4f7fb3" if on else "") + text(716 + i * 225, 329, 24, t, 650, more="width:209px;text-align:center")
    inside += box(716, 430, 164, 62, "#e4e2de", 14) + text(716, 445, 24, "Continue", 650, "#8b8781", "width:164px;text-align:center")
    p.window(x, y, w, h, inside)
    p.html(mouse(x + 420, y + 256))
    step = p.piece("step-table", middle=WIDE / 2, y=632)
    seat, tip = step.spot("seat"), (x + 716 + 2 * 225 + 203, y + 314 + 54)
    # Her way there.
    for t, seen in [(.42, .24), (.58, .42), (.75, .64)]:
        p.piece("pointer-fly", seat[0] + (tip[0] - seat[0]) * t, seat[1] + (tip[1] - seat[1]) * t, spot="tip", opacity=seen, dark=False)
    p.piece("pointer-click", *tip, spot="tip", dark=False)
    a = p.card(1, "Your mouse", "Stays where you left it", middle=400, y=621)
    b = p.card(2, "Her pointer", "Clicks, types and draws", middle=WIDE - 400, y=621)
    p.wire(1, (x + 420 + 6, y + 256 + 84), (400, a[1]))
    p.wire(2, (tip[0] + 88, tip[1] + 58), (WIDE - 400, b[1]))
    out.append(p)

    # 4 ---- Who thinks.
    p = new("any-ai", "ANY AI", "Chip", "Any AI you like.", "Even your own.", "ChatGPT, Claude, Gemini, Grok and more. Or a free model that runs on this PC.",
        "#dcd3e6", "#cbbfd8", "#f1ecf5", "#dfd5e8", "#8a63b5", "#8c4fd0")
    page = p.piece("page-model", x=165, y=18)
    for n, title, line, at, y in [
        (1, "Your ChatGPT plan", "Sign in, no key needed", page.spot("Using ChatGPT plan", 1, .5), 96),
        (2, "Or a key", "Claude, Gemini, Grok and more", page.spot("Online", 1, .5), 330),
        (3, "Or your own PC", "Free, and works offline", page.spot("Your own PC or server", 1, .5), 564)]:
        c = p.card(n, title, line, x=1567, y=y, wide=470)
        p.wire(n, beside(at, 34), (c[0], c[1] + c[3] / 2), "h", "h")
    out.append(p)

    # 5 ---- Voices and humour.
    p = new("voices", "VOICE AND HUMOUR", "Voice", "Two voices.", "Six kinds of humour.", "Pick them in the settings, or just say \u201cbe sarcastic\u201d.",
        "#ecd6cd", "#dfb9ab", "#f8ece7", "#efd6cc", "#c0604f", "#dc4b3e")
    page = p.piece("page-voice", x=135, y=18)
    a = p.card(1, "Hers or his", "Hers is warm, his is calm and British", x=1558, y=54, wide=508)
    b = p.card(2, "Change the mood", "Bad news always stays serious", x=1558, y=222, wide=508)
    p.wire(1, beside(page.spot("Henry", 1, .5)), (a[0], a[1] + a[3] / 2), "h", "h")
    p.wire(2, beside(page.spot("Butler", 1, .5)), (b[0], b[1] + b[3] / 2), "h", "h")
    for i, name in enumerate(["butler", "sarcastic", "hype"]):
        p.piece(f"mood-{name}", x=1558, y=440 + i * 110)
    out.append(p)

    # 6 ---- Languages.
    p = new("languages", "FIVE LANGUAGES", "Globe", "Speak your language.", "She answers in it.", "English, Hindi, Punjabi, Spanish and French. She hears them all on this PC.",
        "#cfdfd4", "#b9cdbf", "#eaf2ec", "#d2e1d7", "#4c9466", "#189a58")
    rows = [("english", "English", "What\u2019s the weather in Berlin?"), ("hindi", "हिन्दी", "Set a timer for five minutes"), ("punjabi", "ਪੰਜਾਬੀ", "Open the calculator"), ("spanish", "Español", "Open Notepad"), ("french", "Français", "Draw a house with a tree")]
    for i, (name, own, means) in enumerate(rows):
        y, left = 36 + i * 148, i % 2 == 0
        say = p.piece(f"say-{name}", middle=WIDE / 2 + (110 if left else -110), y=y)
        wide = 500
        c = p.card(i + 1, own, means, x=130 if left else WIDE - 130 - wide, y=y - 9, wide=wide)
        start = beside(say.edge(0, .5), -10) if left else beside(say.edge(1, .5), 10)
        end = (c[0] + c[2], y + say.high / 2) if left else (c[0], y + say.high / 2)
        p.wire(i + 1, start, end, "h", "h")
    out.append(p)

    # 7 ---- Drawing.
    p = new("drawing", "DRAWING", "Heart", "Say it.", "She draws it.", "Over a hundred drawings by heart, line by line in Paint. The AI draws the rest.",
        "#ecdfc0", "#e0cb98", "#f8f2e2", "#efe3c6", "#b3802a", "#d99a1e")
    x, y, w, h = 110, 28, 1060, 640
    colours = ["#000", "#7f7f7f", "#880015", "#ed1c24", "#ff7f27", "#fff200", "#22b14c", "#00a2e8", "#3f48cc", "#a349a4"]
    inside = bar(w, "Untitled") + box(0, 58, w, 72, "#faf9f7", 0, "border-bottom:1px solid #e6e4e0")
    tools = '<svg style="left:34px;top:78px" width="260" height="32" fill="none" stroke="#55524e" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M4 28l3-9L22 4l6 6L13 25z"/><path d="M68 4h20v24H68zM128 16a12 12 0 1 0 24 0a12 12 0 1 0-24 0M192 28L206 4l14 24z"/></svg>'
    inside += tools + "".join(box(520 + i * 50, 77, 34, 34, c, 17, "box-shadow:inset 0 0 0 1.5px rgba(0,0,0,.14)") for i, c in enumerate(colours))
    inside += box(0, 131, w, h - 131, "#e9e7e3") + '<img src="pieces/drawing.png" style="left:100px;top:142px;width:860px">'
    p.window(x, y, w, h, inside)
    p.piece("pointer", x + 100 + 860 * .335, y + 142 + 481 * .59, spot="tip", dark=False)
    p.piece("say-draw", middle=x + w / 2, y=y + h + 16)
    for i, what in enumerate(["cat", "rocket", "castle", "dragon", "car", "horse"]):
        a, b = 1262 + i % 2 * 424, 28 + i // 2 * 180
        p.html(f'<div class="card" style="left:{a}px;top:{b}px;width:404px;height:162px;overflow:hidden;background:#fff;justify-content:center"><img src="pieces/small-{what}.png" width="268"></div>')
    a = p.card(1, "In colour", "\u201cMake the roof red\u201d", x=1262, y=638, wide=404)
    b = p.card(2, "By heart", "No AI needed", x=1686, y=638, wide=404)
    p.wire(1, (x + 100 + 860 * .925, y + 142 + 481 * .86), (a[0], a[1] + a[3] / 2), "h", "h")
    p.wire(2, (1888, 28 + 2 * 180 + 162), (1888, b[1]))
    out.append(p)

    # 8 ---- On the screen.
    p = new("screen", "ON YOUR SCREEN", "Letters", "She writes", "on your screen.", "Ask where a button is, or for a checklist. \u201cClear the screen\u201d takes it all away.",
        "#c8dedf", "#b2cdce", "#e8f2f2", "#cfe2e2", "#358389", "#14929a")
    m = p.pieces["marked"]
    x, y, w, h = 62, 40, 1208, 560
    inside = bar(w, "Our trip") + box(0, 58, w, 118, "#faf9f7", 0, "border-bottom:1px solid #e6e4e0")
    at = (m[0] - x, m[1] - y)
    for a, wide, words in [(36, 108, "Text"), (156, 118, "Photo"), (286, 118, "Table"), (416, 118, "Share")]:
        inside += box(a, at[1], wide, m[3], "#eeece8", 13) + text(a, at[1] + 15, 22, words, 600, "#4a4744", f"width:{wide}px;text-align:center")
    inside += box(at[0], at[1], m[2], m[3], "#dcebec", 13) + text(at[0], at[1] + 15, 22, "Export", 650, "#1d5d62", f"width:{m[2]}px;text-align:center")
    inside += scene("lake", 660, 236, 470, 280, 16) + text(60, 232, 44, "Three days at the lake", 750, more="letter-spacing:-.035em")
    for i, wide in enumerate([520, 548, 470, 536, 300]):
        inside += box(60, 318 + i * 40, wide, 14, "#e9e7e3", 7)
    p.window(x, y, w, h, inside)
    mark, items = put(p, "note-mark"), put(p, "note-list")
    p.piece("note-close", items.x + items.facts["spots"]["close"][0] - 42, items.y + items.facts["spots"]["close"][1] - 42, dark=False)
    say = p.piece("say-list", middle=WIDE / 2, y=664)
    a = p.card(1, "Where is it?", "She draws a line around it", x=1316, y=336)
    b = p.card(2, "Things to do", "Say it, and it is ticked off", right=WIDE - 60, y=640)
    p.wire(1, beside(mark.edge(1, .5), 10), (a[0] + a[2] / 2, a[1]), "h", "v")
    p.wire(2, items.edge(.5, 1), (items.edge(.5)[0], b[1]))
    out.append(p)

    # 9 ---- Safe.
    p = new("safe", "SAFETY", "Shield", "Delete, send, buy?", "She asks first.", "She shows you what it is and waits for your click. And she keeps out of password boxes.",
        "#cfd5e6", "#bcc3d8", "#ebeef6", "#d5dbea", "#5569a8", "#4a63c8")
    x, y, w, h = 251, 28, 1700, 400
    line = lambda y: box(44, y, w - 88, 1, "#e6e4e0")
    inside = bar(w, "New message") + text(44, 90, 24, "To", 600, "#77736d") + text(160, 90, 24, "Andrew", 600) + line(142) + text(44, 162, 24, "Subject", 600, "#77736d") + text(160, 162, 24, "Dinner on Friday", 600) + line(214) + text(44, 240, 24, "Hi Andrew,", 500) + text(44, 280, 24, "dinner at seven?", 500)
    inside += box(w - 44 - 190, 78, 190, 52, "#4a63c8", 13) + text(w - 44 - 190, 89, 23, "Send", 650, "#fff", "width:190px;text-align:center")
    p.window(x, y, w, h, inside)
    p.piece("pointer", x + w - 44 - 34, y + 78 + 34, spot="tip", dark=False)
    ask = p.piece("ask-send", middle=WIDE / 2, y=262)
    a = p.card(1, "No surprises", "You see what comes next", middle=300, y=640)
    b = p.card(2, "Only a click counts", "A spoken yes is not enough", middle=WIDE - 290, y=640)
    p.wire(1, beside(ask.edge(0, .42), -8), (300, a[1]), "h", "v")
    p.wire(2, beside(ask.spot("button 0", 1, .5), 26), (WIDE - 290, b[1]), "h", "v")
    out.append(p)

    # 10 ---- She remembers.
    p = new("memory", "MEMORY AND TIMERS", "Clock", "She remembers.", "And reminds you.", "Your notes and your history are kept on this PC, and you can delete them.",
        "#e8d3de", "#d9bccb", "#f7ebf1", "#ecd6e1", "#b0608a", "#cf4d8c")
    page = p.piece("page-memory", x=135, y=18)
    wide = round(p.pieces["remind"]["sheet"][2])
    left = WIDE - 135 - wide
    a = p.card(1, "Your notes", "\u201cRemember that Sam is my brother\u201d", x=left, y=46, wide=wide)
    b = p.card(2, "Everything she did", "Step by step, to read again", x=left, y=214, wide=wide)
    ring = p.piece("remind", x=left, y=438)
    c = p.card(3, "Timers and reminders", "She rings again if you miss it", x=left, y=620, wide=wide)
    p.wire(1, beside(page.spot(("*Sam is your brother.",), 1, .5), 28), (a[0], a[1] + a[3] / 2), "h", "h")
    p.wire(2, beside(page.spot("History", 1, .5)), (b[0], b[1] + b[3] / 2), "h", "h")
    p.wire(3, ring.edge(.5, 1), (ring.edge(.5)[0], c[1]))
    out.append(p)

    # 11 ---- All of it.
    p = new("free", "EVERYTHING INCLUDED", "Check", "Every feature.", '<span class="price">$0.</span>', "Bring your ChatGPT plan, a key, or a free model on your own PC.",
        "#c9d2d9", "#d8c8b4", "#fff", "#fff", "#189a58", "#189a58", mid="#d6d6cf")
    p.framed, p.shift = False, 166
    f = p.pieces["ear"]
    p.outside.append(f'<img class="piece" src="pieces/ear.png" style="left:{1280 - f["sheet"][0] - f["sheet"][2] / 2:.0f}px;top:{62 - f["sheet"][1]:.0f}px">')
    all = ["Talk or type", "Any AI, or your own", "Her own pointer", "Two voices", "Six kinds of humour", "Five languages", "Drawings in Paint", "Notes on your screen", "Pages read to you", "Timers and reminders", "Memory and history", "Asks before big steps"]
    rows = "".join(f'<div class="have" style="left:{280 + i % 3 * 673}px;top:{630 + i // 3 * 110}px"><i>{p.icon_of("Check", 26)}</i>{t}</div>' for i, t in enumerate(all))
    chips = "".join(f"<div>{p.icon_of('Check', 25)}{t}</div>" for t in ["No Pro tier", "No trial", "No ads", "Open source"])
    p.outside.append(f'{rows}<div class="chips">{chips}</div>')
    out.append(p)
    return out


def beside(at, by=12):
    """A little to the right, so that a dot hides nothing."""
    return at[0] + by, at[1]


def put(p, name):
    """What she writes has its place on the screen already."""
    f = p.pieces[name]
    x, y = f["spots"]["corner"][:2]
    return p.piece(name, x + f["sheet"][0], y + f["sheet"][1], dark=False)


def social(pieces, style, logo, icon):
    """What GitHub shows when somebody sends the address: 1280 x 640."""
    f = pieces["say-social"]
    left, top = 640 - f["sheet"][0] - f["sheet"][2] / 2, 442 - f["sheet"][1]
    look = "--top:#e9dccd;--mid:#e9dccd;--low:#d9b795;--accent:#b4683a"
    return f'''<!DOCTYPE html><meta charset="utf-8"><style>{style}
html, body {{ width: 1280px; height: 640px; }}
.ground {{ background: radial-gradient(760px 400px at 50% 26%, rgba(255,255,255,.7), rgba(255,255,255,0) 72%), linear-gradient(180deg, var(--top), var(--low)); }}
.name {{ left: 0; right: 0; top: 82px; display: flex; justify-content: center; align-items: center; gap: 16px; font-size: 40px; font-weight: 750; letter-spacing: -.035em; }}
.name img {{ width: 62px; height: 62px; }}
h1 {{ top: 178px; font-size: 82px; line-height: 104px; }}
.under {{ top: 296px; font-size: 27px; line-height: 40px; }}</style><body style="{look}">
<div class="ground"></div><div class="name"><img src="{logo}/autumn-icon-256.png">Autumn</div>
<h1>Talk to your PC. <em>It just does it.</em></h1><div class="under">A free voice assistant for Windows. It works with any AI, even one on your own PC.</div>
<img class="piece" src="pieces/say-social.png" style="left:{left:.0f}px;top:{top:.0f}px"></body>'''


def art(pieces, style, logo, icon):
    """The wide picture that the Store may show at the top of the page: 1920 x 1080. It
    has to do without words and without anything of the program."""
    rings = "".join(f'<div style="left:{960 - r}px;top:{470 - r}px;width:{2 * r}px;height:{2 * r}px;border-radius:50%;border:2px solid rgba(255,255,255,{a})"></div>' for r, a in [(330, .75), (470, .55), (630, .38), (810, .24)])
    return f'''<!DOCTYPE html><meta charset="utf-8"><style>{style}
html, body {{ width: 1920px; height: 1080px; }}
.ground {{ background: radial-gradient(900px 640px at 50% 43%, rgba(255,255,255,.8), rgba(255,255,255,0) 74%), linear-gradient(180deg, #ecd9c3, #cd9566); }}</style><body>
<div class="ground"></div>{rings}<img src="{logo}/autumn-mark-ink.svg" style="left:680px;top:182px;width:560px;height:560px"></body>'''


def cover(wide, high, mark, middle, name, line):
    """The poster and the box for the lists of the Store: the sign, the name, one line."""
    def make(pieces, style, logo, icon):
        rings = "".join(f'<div style="left:{wide / 2 - r}px;top:{middle - r}px;width:{2 * r}px;height:{2 * r}px;border-radius:50%;border:2px solid rgba(255,255,255,{a})"></div>' for r, a in [(mark * .59, .75), (mark * .84, .55), (mark * 1.13, .38), (mark * 1.45, .24)])
        return f'''<!DOCTYPE html><meta charset="utf-8"><style>{style}
html, body {{ width: {wide}px; height: {high}px; }}
.ground {{ background: radial-gradient({mark * 1.6}px {mark * 1.2}px at 50% {middle / high * 100}%, rgba(255,255,255,.8), rgba(255,255,255,0) 74%), linear-gradient(180deg, #ecd9c3, #cd9566); }}
h1 {{ top: {name}px; font-size: 210px; line-height: 230px; }}
.under {{ top: {name + 250}px; font-size: 62px; line-height: 80px; color: #2a2521; }}</style><body>
<div class="ground"></div>{rings}<img src="{logo}/autumn-mark-ink.svg" style="left:{(wide - mark) / 2}px;top:{middle - mark * .514}px;width:{mark}px;height:{mark}px">
<h1>Autumn</h1><div class="under">{line}</div></body>'''
    make.__name__ = f"cover-{wide}x{high}"
    return make


# What a package needs: its name in the manifest, how wide and high it is, and how much
# of its height is filled. The edge around the sign in a tile is for the name below it.
TILES = [("Square44x44Logo", 44, 44, 1), ("StoreLogo", 50, 50, 1), ("Square71x71Logo", 71, 71, .68), ("Square150x150Logo", 150, 150, .52), ("Wide310x150Logo", 310, 150, .52), ("Square310x310Logo", 310, 310, .52)]
SCALES = [100, 125, 150, 200, 400]
# In lists and on the taskbar, Windows takes one of these as it is.
TARGETS = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]


def logos(logo, to, keep):
    """The logos for the package, as Microsoft calls them:
    https://learn.microsoft.com/en-us/windows/apps/design/iconography/app-icon-construction"""
    ico = Image.open(logo / "autumn.ico").ico

    def mark(n):
        # The small ones are painted for their size, so take exactly that one if it is there.
        if (n, n) in ico.sizes():
            return ico.getimage((n, n)).convert("RGBA")
        big = next((v for v in (256, 512, 1024) if v >= 2 * n), 1024)
        return Image.open(logo / f"autumn-icon-{big}.png").convert("RGBA").resize((n, n), Image.LANCZOS)

    def tile(wide, high, part):
        # Half a point must be rounded up, as the documents do it.
        n = int(high * part + .5)
        n -= (high - n) % 2
        out = Image.new("RGBA", (wide, high))
        out.paste(mark(n), ((wide - n) // 2, (high - n) // 2))
        return out

    for name, wide, high, part in TILES:
        for s in SCALES:
            keep(tile(int(wide * s / 100 + .5), int(high * s / 100 + .5), part), to / f"{name}.scale-{s}.png")
    for n in TARGETS:
        # The icon brings its own dark plate along, which can be seen on every ground.
        for kind in ("", "_altform-unplated", "_altform-lightunplated"):
            keep(mark(n), to / f"Square44x44Logo.targetsize-{n}{kind}.png")
    keep(tile(300, 300, 1), to.parent / "store-logo-300x300.png")
