"""Draws the AI Portal background scenes as SVG files.

Run: python ci/make-backgrounds.py  (writes src/classroom_web/art/*.svg)
Every character and scene here is original artwork made for The Tech Academy.
"""
import math
import pathlib
import random

W, H = 1600, 1000
OUT = pathlib.Path(__file__).resolve().parent.parent / "src" / "classroom_web" / "art"


def svg(body, defs=""):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" '
            f'preserveAspectRatio="xMidYMid slice"><defs>{defs}</defs>{body}</svg>\n')


def grad(gid, stops, x2=0, y2=1):
    s = "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in stops)
    return f'<linearGradient id="{gid}" x1="0" y1="0" x2="{x2}" y2="{y2}">{s}</linearGradient>'


def rgrad(gid, stops):
    s = "".join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o, c, a in stops)
    return f'<radialGradient id="{gid}">{s}</radialGradient>'


def pixels(x, y, size, rows, palette):
    out = []
    for r, row in enumerate(rows):
        for c, ch in enumerate(row):
            if ch in palette:
                out.append(f'<rect x="{x + c * size}" y="{y + r * size}" width="{size}" height="{size}" fill="{palette[ch]}"/>')
    return "".join(out)


# ---------------------------------------------------------------- Game
def game():
    rnd = random.Random(7)
    defs = grad("sky", [(0, "#1d1150"), (.55, "#5b2f97"), (1, "#f0875a")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    for _ in range(90):
        s = rnd.choice([4, 4, 6, 8])
        b.append(f'<rect x="{rnd.randrange(W)}" y="{rnd.randrange(520)}" width="{s}" height="{s}" fill="#fff" opacity="{rnd.choice([.4, .7, 1])}"/>')
    # pixel moon
    b.append(pixels(1060, 150, 10, ["..XXXX..", ".XXXXXX.", "XXXXXXOX", "XXOXXXXX", "XXXXXXXX", "XXXXXOXX", ".XXXXXX.", "..XXXX.."], {"X": "#ffe9a8", "O": "#e8c977"}))
    # stepped pixel mountains, two layers
    for colour, base, amp, step, seed in (("#3a1f74", 820, 260, 40, 2), ("#2a1658", 860, 170, 40, 5)):
        r2 = random.Random(seed)
        h = amp / 2
        for x in range(0, W, step):
            h = max(40, min(amp, h + r2.choice([-40, 0, 40, 40, -40, 0])))
            b.append(f'<rect x="{x}" y="{base - h}" width="{step}" height="{H}" fill="{colour}"/>')
    # pixel clouds
    cloud = ["...XXXX.....", ".XXXXXXXX...", "XXXXXXXXXXXX", ".XXXXXXXXXX."]
    for cx, cy in ((140, 170), (620, 110), (980, 230)):
        b.append(pixels(cx, cy, 14, cloud, {"X": "#f6d7f0"}))
    # ground tiles
    for x in range(0, W, 48):
        b.append(f'<rect x="{x}" y="880" width="48" height="120" fill="#7a3f22"/>'
                 f'<rect x="{x}" y="880" width="48" height="16" fill="#46c45c"/>'
                 f'<rect x="{x + 2}" y="898" width="44" height="44" fill="none" stroke="#5e2f17" stroke-width="3"/>'
                 f'<rect x="{x + 2}" y="946" width="44" height="44" fill="none" stroke="#5e2f17" stroke-width="3"/>')
    # floating platforms with star blocks
    def platform(px, py, n, star_at):
        for i in range(n):
            x = px + i * 48
            if i == star_at:
                b.append(f'<rect x="{x}" y="{py}" width="48" height="48" fill="#f4b41a" stroke="#9a5d00" stroke-width="4"/>'
                         f'<path d="M{x+24} {py+9}l5 10 11 2-8 8 2 11-10-5-10 5 2-11-8-8 11-2z" fill="#fff6c8"/>')
            else:
                b.append(f'<rect x="{x}" y="{py}" width="48" height="48" fill="#c0643a" stroke="#6b2f15" stroke-width="4"/>'
                         f'<path d="M{x} {py+24}h48M{x+24} {py}v24" stroke="#6b2f15" stroke-width="3"/>')
    platform(190, 640, 5, 2)
    platform(1110, 560, 4, 1)
    platform(700, 420, 3, -1)
    # coins
    for cx, cy in [(250 + i * 60, 590) for i in range(4)] + [(1150 + i * 60, 505) for i in range(3)] + [(735, 370), (795, 370)]:
        b.append(f'<ellipse cx="{cx}" cy="{cy}" rx="13" ry="18" fill="#ffd23f" stroke="#b07800" stroke-width="4"/>'
                 f'<rect x="{cx-3}" y="{cy-9}" width="6" height="18" fill="#b07800"/>')
    # original hero: "Pixel" in a TTA-yellow cap
    hero = ["...YYYYY....", "..YYYYYYYY..", "..SSHSSS....", ".SSHSSSSS...", ".SSSSSSSS...", "...SSSSS....",
            "..BBTBBTB...", ".BBBTTTTBB..", ".SBBTTTTBS..", "...BBBBBB...", "...BB..BB...", "..KKK..KKK.."]
    b.append(pixels(560, 784, 8, hero, {"Y": "#eee246", "S": "#f2b48a", "H": "#2b1a12", "B": "#2f6fd6", "T": "#e8eef6", "K": "#3b2416"}))
    # original slime buddy
    slime = ["...GGGG...", "..GGGGGG..", ".GGWGGWGG.", ".GGKGGKGG.", "GGGGGGGGGG", "GGGGGGGGGG", ".GLGGGGLG."]
    b.append(pixels(980, 824, 8, slime, {"G": "#5fd16b", "W": "#ffffff", "K": "#1b2a1b", "L": "#3aa047"}))
    # HUD
    heart = [".XX.XX.", "XXXXXXX", "XXXXXXX", ".XXXXX.", "..XXX..", "...X..."]
    for i in range(3):
        b.append(pixels(60 + i * 70, 50, 8, heart, {"X": "#ff4d6d"}))
    b.append('<text x="1540" y="92" text-anchor="end" font-family="Consolas, monospace" font-size="38" font-weight="700" fill="#fff" letter-spacing="4">SCORE 004200</text>'
             '<text x="1540" y="138" text-anchor="end" font-family="Consolas, monospace" font-size="26" fill="#ffd23f" letter-spacing="4">WORLD TTA-1</text>')
    # controller doodle
    b.append('<g transform="translate(1330 700) rotate(-12)" opacity=".9"><rect x="0" y="0" width="190" height="96" rx="48" fill="#2a1658" stroke="#ffd23f" stroke-width="5"/>'
             '<path d="M40 48h36M58 30v36" stroke="#ffd23f" stroke-width="10" stroke-linecap="round"/>'
             '<circle cx="138" cy="36" r="10" fill="#ff4d6d"/><circle cx="160" cy="58" r="10" fill="#46c45c"/></g>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Movies
def movies():
    rnd = random.Random(3)
    defs = (rgrad("glow", [(0, "#5a1a2a", 1), (1, "#140608", 1)])
            + grad("curtain", [(0, "#4a0910"), (.5, "#a3202c"), (1, "#4a0910")], x2=1, y2=0)
            + '<linearGradient id="beam" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff6d8" stop-opacity=".55"/><stop offset="1" stop-color="#fff6d8" stop-opacity="0"/></linearGradient>')
    b = [f'<rect width="{W}" height="{H}" fill="url(#glow)"/>']
    b.append('<path d="M520 0 L330 1000 L760 1000 Z" fill="url(#beam)"/><path d="M1080 0 L860 1000 L1290 1000 Z" fill="url(#beam)"/>')
    for _ in range(40):
        x, y, r = rnd.randrange(260, 1340), rnd.randrange(60, 700), rnd.choice([2, 3, 4])
        b.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#ffe8a3" opacity=".8"/>')
    # curtains with folds
    for side in (0, 1):
        for i in range(6):
            x = i * 42 if side == 0 else W - 252 + i * 42
            b.append(f'<rect x="{x}" y="0" width="44" height="{H}" fill="url(#curtain)"/>')
    valance = "".join(f'<path d="M{x} 0h160v70q-80 60-160 0z" fill="#8e1822"/>' for x in range(0, W, 160))
    b.append(valance + f'<rect width="{W}" height="18" fill="#c9a227"/>')
    for x in range(30, W, 60):
        b.append(f'<circle cx="{x}" cy="9" r="5" fill="#fff3b0"/>')
    # film strip
    frames = ["#ff7a59", "#4fb3c9", "#eee246", "#a78bfa", "#5ee0a4", "#ff4d6d", "#ffd23f", "#4fb3c9"]
    strip = ['<g transform="translate(-60 690) rotate(-7)"><rect x="0" y="0" width="1760" height="150" fill="#101010"/>']
    for x in range(10, 1760, 44):
        strip.append(f'<rect x="{x}" y="12" width="22" height="16" rx="3" fill="#e9e2d0"/><rect x="{x}" y="122" width="22" height="16" rx="3" fill="#e9e2d0"/>')
    for i, x in enumerate(range(30, 1760, 220)):
        strip.append(f'<rect x="{x}" y="40" width="190" height="70" rx="6" fill="{frames[i % len(frames)]}" opacity=".85"/>')
    strip.append('</g>')
    b.append("".join(strip))
    # popcorn bucket
    pop = ['<g transform="translate(300 760)">']
    for i in range(6):
        colour = "#e23b3b" if i % 2 == 0 else "#fff"
        pop.append(f'<path d="M{i*30} 0 L{i*30+30} 0 L{i*25+30} 200 L{i*25+5} 200 Z" fill="{colour}"/>')
    for cx, cy in [(10, -10), (40, -25), (75, -15), (110, -30), (150, -12), (175, -2), (60, -45), (125, -50), (95, -5), (30, 5), (160, -38)]:
        pop.append(f'<circle cx="{cx}" cy="{cy}" r="22" fill="#fff4cf" stroke="#e9c46a" stroke-width="3"/>')
    pop.append('</g>')
    b.append("".join(pop))
    # clapperboard
    b.append('<g transform="translate(1180 740) rotate(6)"><rect x="0" y="50" width="240" height="160" rx="10" fill="#1b1b1b"/>'
             '<path d="M20 110h200M20 150h200" stroke="#555" stroke-width="3"/>'
             '<text x="24" y="96" font-family="Bahnschrift, sans-serif" font-size="30" fill="#fff" font-weight="700">TTA STUDIOS</text>'
             '<g transform="rotate(-14 0 50)"><rect x="0" y="0" width="240" height="46" fill="#fff"/>'
             + "".join(f'<path d="M{x} 0h30l-24 46h-30z" fill="#1b1b1b"/>' for x in range(20, 240, 60)) +
             '</g></g>')
    # film reel
    reel = ['<g transform="translate(1300 230)"><circle r="110" fill="#2a2a2a" stroke="#c9a227" stroke-width="8"/><circle r="18" fill="#c9a227"/>']
    for k in range(6):
        a = k * math.pi / 3
        reel.append(f'<circle cx="{62*math.cos(a):.1f}" cy="{62*math.sin(a):.1f}" r="26" fill="#140608"/>')
    reel.append('</g>')
    b.append("".join(reel))
    # ticket
    b.append('<g transform="translate(250 220) rotate(-12)"><path d="M0 0h260v40a20 20 0 0 0 0 40v40h-260v-40a20 20 0 0 0 0-40z" fill="#ffd23f"/>'
             '<path d="M200 6v108" stroke="#b07800" stroke-width="4" stroke-dasharray="8 8"/>'
             '<text x="22" y="72" font-family="Bahnschrift, sans-serif" font-size="34" font-weight="700" fill="#7a1c1c">ADMIT ONE</text></g>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Cartoon
def cartoon():
    defs = grad("sky", [(0, "#7fcbff"), (1, "#e4f6ff")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    # rainbow
    for i, c in enumerate(["#ff5e5b", "#ffa83f", "#ffe74c", "#6bd66b", "#4fb3ff", "#9b72ff"]):
        b.append(f'<path d="M{80+i*26} 760 A{420-i*26} {420-i*26} 0 0 1 {920-i*26} 760" fill="none" stroke="{c}" stroke-width="26" opacity=".85"/>')
    # smiling sun
    rays = "".join(f'<path d="M0 -150 L14 -112 L-14 -112 Z" fill="#ffc93c" transform="rotate({k*30})"/>' for k in range(12))
    b.append(f'<g transform="translate(1360 200)">{rays}<circle r="100" fill="#ffd93d"/>'
             '<circle cx="-34" cy="-18" r="11" fill="#3a2a10"/><circle cx="34" cy="-18" r="11" fill="#3a2a10"/>'
             '<circle cx="-56" cy="18" r="14" fill="#ff9f7a" opacity=".7"/><circle cx="56" cy="18" r="14" fill="#ff9f7a" opacity=".7"/>'
             '<path d="M-38 22 Q0 62 38 22" fill="none" stroke="#3a2a10" stroke-width="8" stroke-linecap="round"/></g>')
    # clouds (one with a face)
    def cloud(x, y, s, face=False):
        out = (f'<g transform="translate({x} {y}) scale({s})" fill="#fff"><circle cx="0" cy="0" r="50"/><circle cx="55" cy="-25" r="62"/>'
               f'<circle cx="115" cy="0" r="50"/><rect x="0" y="0" width="115" height="50"/></g>')
        if face:
            out += (f'<g transform="translate({x} {y}) scale({s})"><circle cx="38" cy="-4" r="7" fill="#33415c"/><circle cx="78" cy="-4" r="7" fill="#33415c"/>'
                    f'<path d="M46 16 Q58 28 70 16" fill="none" stroke="#33415c" stroke-width="5" stroke-linecap="round"/></g>')
        return out
    b.append(cloud(220, 160, 1.1, True) + cloud(780, 110, .8) + cloud(1050, 330, .9, True) + cloud(420, 380, .6))
    # hills
    b.append('<ellipse cx="300" cy="1060" rx="760" ry="330" fill="#86dc5a"/><ellipse cx="1350" cy="1080" rx="720" ry="350" fill="#6ccb45"/>'
             '<ellipse cx="800" cy="1150" rx="900" ry="300" fill="#52b336"/>')
    rnd = random.Random(11)
    for _ in range(26):
        x, y = rnd.randrange(30, 1570), rnd.randrange(820, 980)
        c = rnd.choice(["#ff6b9a", "#fff", "#ffd93d", "#b48cff"])
        b.append(f'<g transform="translate({x} {y})"><circle cx="-7" r="7" fill="{c}"/><circle cx="7" r="7" fill="{c}"/><circle cy="-7" r="7" fill="{c}"/><circle cy="7" r="7" fill="{c}"/><circle r="5" fill="#ffb703"/></g>')
    # original character: "Bit" the robot
    b.append('<g transform="translate(140 600)">'
             '<path d="M70 -10 V-48" stroke="#4a5568" stroke-width="6"/><circle cx="70" cy="-54" r="12" fill="#ff5e5b"/>'
             '<rect x="0" y="-10" width="140" height="110" rx="34" fill="#4fc3c9" stroke="#1d6f75" stroke-width="6"/>'
             '<rect x="20" y="14" width="100" height="58" rx="22" fill="#e9fbff"/>'
             '<circle cx="50" cy="42" r="12" fill="#1d2b3a"/><circle cx="90" cy="42" r="12" fill="#1d2b3a"/><circle cx="54" cy="38" r="4" fill="#fff"/><circle cx="94" cy="38" r="4" fill="#fff"/>'
             '<path d="M58 62 Q70 72 82 62" fill="none" stroke="#1d2b3a" stroke-width="5" stroke-linecap="round"/>'
             '<rect x="18" y="104" width="104" height="110" rx="26" fill="#4fc3c9" stroke="#1d6f75" stroke-width="6"/>'
             '<rect x="48" y="126" width="44" height="34" rx="8" fill="#ffd93d"/>'
             '<path d="M122 130 Q180 110 196 60" fill="none" stroke="#1d6f75" stroke-width="14" stroke-linecap="round"/><circle cx="198" cy="52" r="18" fill="#4fc3c9" stroke="#1d6f75" stroke-width="6"/>'
             '<path d="M18 140 Q-10 170 0 200" fill="none" stroke="#1d6f75" stroke-width="14" stroke-linecap="round"/>'
             '<rect x="34" y="210" width="28" height="44" rx="10" fill="#1d6f75"/><rect x="78" y="210" width="28" height="44" rx="10" fill="#1d6f75"/></g>')
    # original character: "Mimi" the round cat
    b.append('<g transform="translate(1250 650)">'
             '<path d="M30 40 L50 -30 L95 20 Z" fill="#ff9f43" stroke="#a85a12" stroke-width="6" stroke-linejoin="round"/>'
             '<path d="M150 20 L195 -30 L215 40 Z" fill="#ff9f43" stroke="#a85a12" stroke-width="6" stroke-linejoin="round"/>'
             '<ellipse cx="122" cy="130" rx="120" ry="115" fill="#ff9f43" stroke="#a85a12" stroke-width="6"/>'
             '<ellipse cx="122" cy="170" rx="70" ry="55" fill="#ffe1bd"/>'
             '<ellipse cx="82" cy="100" rx="14" ry="20" fill="#2b1d12"/><ellipse cx="162" cy="100" rx="14" ry="20" fill="#2b1d12"/>'
             '<circle cx="86" cy="93" r="5" fill="#fff"/><circle cx="166" cy="93" r="5" fill="#fff"/>'
             '<path d="M114 134 h16 l-8 9 z" fill="#ff6b9a"/><path d="M122 143 q-12 16 -24 6 M122 143 q12 16 24 6" fill="none" stroke="#2b1d12" stroke-width="4" stroke-linecap="round"/>'
             '<path d="M40 130 h-40 M40 146 h-36 M204 130 h40 M204 146 h36" stroke="#a85a12" stroke-width="4" stroke-linecap="round"/>'
             '<path d="M236 190 q60 -20 40 -90" fill="none" stroke="#a85a12" stroke-width="18" stroke-linecap="round"/></g>')
    # balloons
    for x, y, c in ((1000, 520, "#ff5e5b"), (1060, 470, "#9b72ff"), (1110, 540, "#ffd93d")):
        b.append(f'<path d="M{x} {y+62} q-10 60 20 120" fill="none" stroke="#5b6b7a" stroke-width="3"/><ellipse cx="{x}" cy="{y}" rx="44" ry="56" fill="{c}"/><ellipse cx="{x-14}" cy="{y-20}" rx="10" ry="16" fill="#fff" opacity=".5"/>')
    # little bird
    b.append('<g transform="translate(640 250)"><ellipse rx="34" ry="26" fill="#4fb3ff"/><circle cx="22" cy="-10" r="6" fill="#1d2b3a"/><path d="M32 -2 l20 6 -20 6z" fill="#ffb703"/><path d="M-10 -6 q-20 -30 -40 -6" fill="#3a8fd6"/></g>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Sci-fi
def scifi():
    rnd = random.Random(42)
    defs = (grad("space", [(0, "#03050f"), (.55, "#160b38"), (1, "#3c0d4d")])
            + rgrad("planet", [(0, "#ffb3e6", 1), (.6, "#a24bd6", 1), (1, "#3d1470", 1)])
            + rgrad("neb1", [(0, "#7a3cff", .55), (1, "#7a3cff", 0)])
            + rgrad("neb2", [(0, "#00d1ff", .4), (1, "#00d1ff", 0)])
            + grad("sun", [(0, "#ffe66d"), (1, "#ff3fa4")]))
    b = [f'<rect width="{W}" height="{H}" fill="url(#space)"/>',
         '<ellipse cx="420" cy="260" rx="520" ry="260" fill="url(#neb1)"/><ellipse cx="1180" cy="420" rx="460" ry="220" fill="url(#neb2)"/>']
    for _ in range(240):
        r = rnd.choice([1, 1, 1.5, 2, 2.5])
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(720)}" r="{r}" fill="#fff" opacity="{rnd.choice([.35, .6, .9])}"/>')
    for x, y in ((260, 140), (1460, 520), (880, 90)):
        b.append(f'<path d="M{x} {y-16}L{x+4} {y-4}L{x+16} {y}L{x+4} {y+4}L{x} {y+16}L{x-4} {y+4}L{x-16} {y}L{x-4} {y-4}Z" fill="#fff"/>')
    # ringed planet and moon
    b.append('<g transform="translate(1300 230)"><ellipse rx="230" ry="46" fill="none" stroke="#f9c0ff" stroke-width="10" opacity=".55" transform="rotate(-18)"/>'
             '<circle r="120" fill="url(#planet)"/><path d="M-230 0 A230 46 0 0 0 230 0" fill="none" stroke="#f9c0ff" stroke-width="10" opacity=".9" transform="rotate(-18)"/></g>'
             '<circle cx="1030" cy="130" r="34" fill="#9fb4d8"/><circle cx="1020" cy="122" r="8" fill="#7f93b8"/><circle cx="1044" cy="142" r="5" fill="#7f93b8"/>')
    # striped neon sun on the horizon
    sun = ['<g><clipPath id="sunclip"><circle cx="800" cy="700" r="210"/></clipPath><g clip-path="url(#sunclip)"><rect x="590" y="490" width="420" height="210" fill="url(#sun)"/>']
    for i, y in enumerate(range(600, 700, 22)):
        sun.append(f'<rect x="590" y="{y}" width="420" height="{4 + i * 2}" fill="#160b38"/>')
    sun.append('</g></g>')
    b.append("".join(sun))
    # skyline
    x = 0
    while x < W:
        w = rnd.randrange(40, 110)
        h = rnd.randrange(60, 230) if abs(x + w / 2 - 800) > 260 else rnd.randrange(30, 80)
        b.append(f'<rect x="{x}" y="{700-h}" width="{w}" height="{h}" fill="#0d0722"/>')
        for wy in range(700 - h + 14, 690, 22):
            for wx in range(x + 8, x + w - 10, 16):
                if rnd.random() < .35:
                    b.append(f'<rect x="{wx}" y="{wy}" width="6" height="8" fill="{rnd.choice(["#00e5ff", "#ffd23f", "#ff5fd2"])}" opacity=".85"/>')
        if rnd.random() < .25:
            b.append(f'<path d="M{x + w/2} {700-h} v-40" stroke="#ff5fd2" stroke-width="3"/><circle cx="{x + w/2}" cy="{700-h-42}" r="5" fill="#ff5fd2"/>')
        x += w + rnd.randrange(0, 12)
    # neon perspective grid
    b.append(f'<rect x="0" y="700" width="{W}" height="300" fill="#12052a"/>')
    grid = []
    for k in range(-14, 15):
        grid.append(f'<path d="M800 700 L{800 + k * 140} 1000"/>')
    y, gap = 704, 6
    while y < 1000:
        grid.append(f'<path d="M0 {y:.0f} H{W}"/>')
        gap *= 1.35
        y += gap
    b.append(f'<g stroke="#ff3fd8" stroke-width="2" opacity=".75" fill="none">{"".join(grid)}</g>'
             f'<path d="M0 700 H{W}" stroke="#00e5ff" stroke-width="3"/>')
    # spaceship
    b.append('<g transform="translate(300 400) rotate(-14)">'
             '<path d="M-150 0 L-90 -10 L-90 10 Z" fill="#00e5ff" opacity=".7"/><path d="M-230 0 L-90 -4 L-90 4 Z" fill="#00e5ff" opacity=".35"/>'
             '<path d="M-90 -26 L60 -20 Q130 0 60 20 L-90 26 Z" fill="#d8e1f0" stroke="#5c6b8a" stroke-width="4"/>'
             '<path d="M10 -18 Q60 -14 80 0 Q60 14 10 18 Z" fill="#33d6ff" opacity=".9"/>'
             '<path d="M-60 -24 L-20 -70 L10 -22 Z" fill="#ff3fa4"/><path d="M-60 24 L-20 70 L10 22 Z" fill="#ff3fa4"/></g>')
    # shooting stars
    b.append('<path d="M620 120 l170 70" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".7"/>'
             '<path d="M1180 600 l120 50" stroke="#fff" stroke-width="2" stroke-linecap="round" opacity=".5"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Bangladesh
def bangladesh():
    rnd = random.Random(52)
    defs = (grad("sky", [(0, "#f7d9a6"), (.6, "#f9a66c"), (1, "#f57c5b")])
            + grad("river", [(0, "#f28a6b"), (.4, "#5f9ea0"), (1, "#1f5c63")]))
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    # red sun (flag red) with Shaheed Minar in front of it
    b.append('<circle cx="960" cy="520" r="170" fill="#f42a41"/>')
    b.append("".join(f'<path d="M{x} {y} q14 -12 28 0 q14 -12 28 0" fill="none" stroke="#5a3020" stroke-width="4" stroke-linecap="round"/>'
                     for x, y in ((420, 220), (500, 180), (560, 250), (1240, 200), (1300, 240))))
    # far tree line (flag green)
    trees = []
    for x in range(-40, W + 40, 46):
        r = rnd.randrange(30, 56)
        trees.append(f'<circle cx="{x}" cy="{640 - r/2}" r="{r}"/>')
    b.append(f'<g fill="#0b5a3f">{"".join(trees)}</g><rect x="0" y="600" width="{W}" height="60" fill="#0b5a3f"/>')
    # Shaheed Minar silhouette
    m = ['<g transform="translate(960 640)" fill="none" stroke="#f6ead8" stroke-linecap="square">',
         '<rect x="-230" y="-8" width="460" height="16" fill="#f6ead8" stroke="none"/>']
    def frame(x, h, w, lean=0):
        top = -h
        m.append(f'<path d="M{x} -8 V{top} M{x+w} -8 V{top}" stroke-width="8"/>')
        m.append(f'<path d="M{x} {top} H{x+w}" stroke-width="6"/>')
        for bx in range(x + 14, x + w - 6, 14):
            m.append(f'<path d="M{bx} -8 V{top}" stroke-width="3"/>')
        if lean:
            m.append(f'<path d="M{x} {top} l{lean} -60 M{x+w} {top} l{lean} -60 M{x+lean} {top-60} H{x+w+lean}" stroke-width="8"/>')
    frame(-56, 250, 112, lean=24)
    frame(-150, 170, 60)
    frame(90, 170, 60)
    frame(-215, 120, 46)
    frame(169, 120, 46)
    m.append('</g>')
    b.append("".join(m))
    # river
    b.append(f'<rect x="0" y="660" width="{W}" height="340" fill="url(#river)"/>')
    for _ in range(40):
        x, y, w = rnd.randrange(0, W), rnd.randrange(690, 960), rnd.randrange(40, 140)
        b.append(f'<path d="M{x} {y} h{w}" stroke="#ffd7b5" stroke-width="3" opacity=".45" stroke-linecap="round"/>')
    # sun reflection
    for i, y in enumerate(range(680, 800, 18)):
        b.append(f'<path d="M{960-120+i*12} {y} H{960+120-i*12}" stroke="#ff6a5c" stroke-width="7" opacity=".75" stroke-linecap="round"/>')
    # nouka boats
    def boat(x, y, s, sail):
        out = [f'<g transform="translate({x} {y}) scale({s})">',
               '<path d="M-160 -10 Q0 70 160 -10 Q150 20 120 36 L-120 36 Q-150 20 -160 -10 Z" fill="#5b3216"/>',
               '<path d="M-150 -6 Q0 52 150 -6" fill="none" stroke="#c9852f" stroke-width="5"/>',
               '<path d="M-70 4 Q0 -70 70 4 Z" fill="#8a5a2b" stroke="#3f2310" stroke-width="4"/>',
               '<path d="M-60 -4 Q0 -58 60 -4" fill="none" stroke="#c9a26a" stroke-width="3" stroke-dasharray="10 8"/>']
        if sail:
            out.append('<path d="M100 10 V-230" stroke="#3f2310" stroke-width="6"/><path d="M104 -220 Q190 -120 104 -20 Z" fill="#f3e2c1" stroke="#a88552" stroke-width="3"/>'
                       '<path d="M104 -170 Q160 -120 104 -70" fill="none" stroke="#e0567a" stroke-width="5"/>')
        out.append('<g stroke="#2b1a10" stroke-width="7" stroke-linecap="round"><circle cx="-120" cy="-62" r="12" fill="#2b1a10"/>'
                   '<path d="M-120 -50 V-10 M-120 -38 L-90 -60 M-90 -60 L-40 60"/></g></g>')
        return "".join(out)
    b.append(boat(420, 800, 1.0, True) + boat(1320, 740, .7, False))
    # coconut palms
    def palm(x, y, s, flip=1):
        out = [f'<g transform="translate({x} {y}) scale({s*flip} {s})"><path d="M0 0 Q30 -180 90 -340" fill="none" stroke="#5a3a1e" stroke-width="22" stroke-linecap="round"/>']
        for ang in (-150, -110, -70, -30, 10, 40):
            a = math.radians(ang)
            ex, ey = 90 + 170 * math.cos(a), -340 + 120 * math.sin(a) + 60
            out.append(f'<path d="M90 -340 Q{90 + 120*math.cos(a):.0f} {-400 + 40*math.sin(a):.0f} {ex:.0f} {ey:.0f}" fill="none" stroke="#1d7a46" stroke-width="22" stroke-linecap="round"/>')
        out.append('<circle cx="82" cy="-322" r="14" fill="#6b4a1f"/><circle cx="102" cy="-318" r="14" fill="#6b4a1f"/></g>')
        return "".join(out)
    b.append(f'<path d="M-20 1000 Q120 700 360 660 L0 660 Z" fill="#17643f"/>'
             f'<path d="M{W+20} 1000 Q{W-150} 720 {W-380} 660 L{W} 660 Z" fill="#17643f"/>')
    b.append(palm(60, 900, 1.05) + palm(1540, 900, 1.0, -1) + palm(1440, 820, .7, -1))
    # shapla (water lily) and pads in the foreground
    def lily(x, y, s):
        out = [f'<g transform="translate({x} {y}) scale({s})"><ellipse cx="0" cy="18" rx="90" ry="26" fill="#2f8f4e"/><path d="M0 18 L70 4 L72 20 Z" fill="#1f5c63"/>']
        for ang in (-70, -40, -12, 12, 40, 70):
            out.append(f'<ellipse cx="0" cy="-34" rx="14" ry="40" fill="#f7a8c4" stroke="#d6608f" stroke-width="3" transform="rotate({ang} 0 6)"/>')
        for ang in (-25, 0, 25):
            out.append(f'<ellipse cx="0" cy="-30" rx="12" ry="34" fill="#ffd1e1" stroke="#d6608f" stroke-width="3" transform="rotate({ang} 0 6)"/>')
        out.append('<circle cx="0" cy="-6" r="10" fill="#ffd23f"/></g>')
        return "".join(out)
    b.append(lily(700, 920, 1) + lily(840, 960, .7) + lily(1110, 900, .85) + lily(250, 960, .6))
    # rickshaw-art border
    border = [f'<rect x="0" y="972" width="{W}" height="28" fill="#1b2a6b"/>']
    colours = ["#f42a41", "#ffd23f", "#2ec27e", "#ff7bc1", "#3fa9f5"]
    for i, x in enumerate(range(20, W, 40)):
        c = colours[i % len(colours)]
        border.append(f'<circle cx="{x}" cy="986" r="9" fill="{c}"/><circle cx="{x}" cy="986" r="3.5" fill="#fff"/>')
    b.append("".join(border))
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Ocean
def ocean():
    rnd = random.Random(9)
    defs = (grad("sea", [(0, "#2fb4d6"), (.5, "#0d6b9a"), (1, "#06304f")])
            + '<linearGradient id="ray" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>')
    b = [f'<rect width="{W}" height="{H}" fill="url(#sea)"/>']
    for x in (200, 520, 900, 1250):
        b.append(f'<path d="M{x} 0 L{x+90} 0 L{x+260} 760 L{x+60} 760 Z" fill="url(#ray)"/>')
    # sand
    b.append(f'<path d="M0 880 Q400 820 800 870 T1600 850 V1000 H0 Z" fill="#e9cf9a"/>')
    # seaweed
    for x in range(40, W, 120):
        h = rnd.randrange(160, 320)
        b.append(f'<path d="M{x} 900 q-30 -{h/4:.0f} 0 -{h/2:.0f} q30 -{h/4:.0f} 0 -{h/2:.0f}" fill="none" stroke="#2fae6b" stroke-width="14" stroke-linecap="round" opacity=".9"/>')
    # coral
    def coral(x, colour):
        return (f'<g transform="translate({x} 900)" stroke="{colour}" stroke-width="16" stroke-linecap="round" fill="none">'
                '<path d="M0 0 V-120 M0 -60 L-50 -110 M-50 -110 V-150 M0 -80 L45 -130 M45 -130 L70 -170 M0 -120 L-20 -170"/></g>')
    b.append(coral(330, "#ff6f91") + coral(980, "#ffa26b") + coral(1420, "#c77dff"))
    # starfish and shells
    b.append('<path d="M640 930 l12 -30 12 30 32 2 -24 20 8 32 -28 -18 -28 18 8 -32 -24 -20z" fill="#ff7b54"/>'
             '<path d="M1180 950 q30 -50 60 0 z" fill="#ffd6e0" stroke="#e58fa6" stroke-width="3"/>')
    # fish
    def fish(x, y, s, body, fin, flip=1, stripes=False):
        out = [f'<g transform="translate({x} {y}) scale({s*flip} {s})">',
               f'<path d="M-70 0 L-110 -36 L-110 36 Z" fill="{fin}"/>',
               f'<ellipse cx="0" cy="0" rx="80" ry="46" fill="{body}"/>',
               f'<path d="M-10 -40 Q10 -80 40 -38" fill="{fin}"/>']
        if stripes:
            out.append('<path d="M-30 -42 Q-40 0 -30 42 M20 -44 Q10 0 20 44" stroke="#fff" stroke-width="12" fill="none"/>')
        out.append('<circle cx="44" cy="-10" r="12" fill="#fff"/><circle cx="48" cy="-10" r="6" fill="#102030"/>'
                   '<path d="M64 14 q8 6 14 0" stroke="#102030" stroke-width="4" fill="none" stroke-linecap="round"/></g>')
        return "".join(out)
    b.append(fish(300, 300, .9, "#ff8c42", "#e8590c", 1, True) + fish(1200, 420, 1.1, "#ffd23f", "#f4a100", -1)
             + fish(820, 560, .6, "#7bdff2", "#3aa6c4") + fish(1400, 180, .55, "#ff6f91", "#d6336c", -1) + fish(520, 700, .5, "#b28dff", "#7b5cff"))
    # sea turtle
    b.append('<g transform="translate(1050 760) rotate(-8)"><ellipse cx="-70" cy="-30" rx="28" ry="12" fill="#7bc47f" transform="rotate(-30 -70 -30)"/><ellipse cx="-70" cy="30" rx="28" ry="12" fill="#7bc47f" transform="rotate(30 -70 30)"/>'
             '<ellipse cx="40" cy="-38" rx="34" ry="14" fill="#7bc47f" transform="rotate(-35 40 -38)"/><ellipse cx="40" cy="38" rx="34" ry="14" fill="#7bc47f" transform="rotate(35 40 38)"/>'
             '<circle cx="92" cy="0" r="24" fill="#7bc47f"/><circle cx="102" cy="-8" r="5" fill="#102030"/>'
             '<ellipse cx="0" cy="0" rx="78" ry="58" fill="#5a8f3c"/><path d="M-40 -30 L0 -44 L40 -30 L40 30 L0 44 L-40 30 Z M0 -44 V44 M-40 0 H40" fill="none" stroke="#3f6a28" stroke-width="5"/></g>')
    # jellyfish
    b.append('<g transform="translate(160 520)" opacity=".9"><path d="M-60 0 Q0 -90 60 0 Z" fill="#f1a7ff"/>'
             + "".join(f'<path d="M{x} 0 q-12 40 0 80 q12 40 0 80" fill="none" stroke="#f1a7ff" stroke-width="5"/>' for x in (-40, -14, 14, 40)) +
             '<circle cx="-18" cy="-22" r="5" fill="#5b2a6b"/><circle cx="18" cy="-22" r="5" fill="#5b2a6b"/></g>')
    # bubbles
    for _ in range(45):
        r = rnd.choice([5, 8, 12, 16])
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(40, 820)}" r="{r}" fill="none" stroke="#e8fbff" stroke-width="2.5" opacity=".6"/>')
    return svg("".join(b), defs)



def ridge(rnd, base, amp, step, smooth=True):
    """A closed mountain or hill path across the full width."""
    pts, y = [], base
    for x in range(-50, W + 100, step):
        y = base - amp * (0.5 + 0.5 * math.sin(x / (step * 2.3) + rnd.random() * 1.4)) * rnd.uniform(.6, 1)
        pts.append((x, y))
    if smooth:
        d = f"M{pts[0][0]} {pts[0][1]:.0f}"
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            d += f" Q{x0} {y0:.0f} {(x0 + x1) / 2:.0f} {(y0 + y1) / 2:.0f}"
    else:
        d = "M" + " L".join(f"{x} {y:.0f}" for x, y in pts)
    return d + f" L{W + 100} {H} L-50 {H} Z"


# ---------------------------------------------------------------- Classic: Aurora
def aurora():
    rnd = random.Random(21)
    defs = (grad("sky", [(0, "#020814"), (.6, "#06223a"), (1, "#0d3b4f")])
            + '<filter id="soft" x="-20%" y="-50%" width="140%" height="200%"><feGaussianBlur stdDeviation="18"/></filter>'
            + '<linearGradient id="a1" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#2cf0b0" stop-opacity="0"/><stop offset=".3" stop-color="#2cf0b0"/><stop offset=".7" stop-color="#4fd1ff"/><stop offset="1" stop-color="#8a6dff" stop-opacity="0"/></linearGradient>'
            + '<linearGradient id="a2" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#8a6dff" stop-opacity="0"/><stop offset=".4" stop-color="#b16dff"/><stop offset="1" stop-color="#2cf0b0" stop-opacity="0"/></linearGradient>')
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    for _ in range(220):
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(620)}" r="{rnd.choice([.8, 1, 1.4, 2])}" fill="#fff" opacity="{rnd.choice([.3, .6, .9])}"/>')
    b.append('<g filter="url(#soft)" opacity=".85">'
             '<path d="M-100 300 C300 120 600 420 900 230 S1400 120 1700 260" fill="none" stroke="url(#a1)" stroke-width="90"/>'
             '<path d="M-100 420 C250 300 700 520 1000 360 S1450 300 1700 420" fill="none" stroke="url(#a2)" stroke-width="60"/>'
             '<path d="M200 200 C500 60 800 300 1200 150" fill="none" stroke="url(#a1)" stroke-width="40" opacity=".7"/></g>')
    for colour, base, amp, step in (("#0a2233", 700, 260, 120), ("#06141f", 760, 180, 90)):
        b.append(f'<path d="{ridge(rnd, base, amp, step, False)}" fill="{colour}"/>')
    b.append(f'<rect x="0" y="790" width="{W}" height="210" fill="#041019"/>')
    b.append('<g filter="url(#soft)" opacity=".35"><path d="M-100 860 C300 820 600 900 900 850 S1400 830 1700 870" fill="none" stroke="url(#a1)" stroke-width="50"/></g>')
    for x in range(0, W, 26):
        h = rnd.randrange(30, 80)
        b.append(f'<path d="M{x} 795 l10 -{h} l10 {h} z" fill="#020a10"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Classic: Waves
def waves():
    defs = grad("bg", [(0, "#0f3443"), (1, "#0b2230")])
    layers = [("#1b5468", 380, 70), ("#21677e", 480, 80), ("#2b7f93", 580, 70), ("#eee246", 655, 12), ("#4fb3c9", 690, 60), ("#9fd6df", 800, 50), ("#f5f3ec", 900, 40)]
    b = [f'<rect width="{W}" height="{H}" fill="url(#bg)"/>',
         '<circle cx="1250" cy="230" r="120" fill="#eee246" opacity=".9"/><circle cx="1250" cy="230" r="180" fill="#eee246" opacity=".08"/>']
    for i, (colour, y, amp) in enumerate(layers):
        d = f"M0 {y}"
        for k in range(0, 9):
            x0, x1 = k * 200, (k + 1) * 200
            d += f" Q{x0 + 100} {y + (amp if (k + i) % 2 else -amp)} {x1} {y}"
        b.append(f'<path d="{d} V{H} H0 Z" fill="{colour}" opacity="{1 if colour != "#eee246" else .9}"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Classic: Mountains
def mountains():
    rnd = random.Random(4)
    defs = grad("sky", [(0, "#4b5d8f"), (.5, "#c6a2c2"), (1, "#f8c9a0")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>', '<circle cx="1080" cy="470" r="90" fill="#fff1d6" opacity=".95"/>']
    for colour, base, amp, step in (("#a98bb0", 620, 300, 150), ("#8a6f9e", 700, 260, 130), ("#665585", 780, 220, 110), ("#45406b", 870, 170, 100), ("#2b2a4a", 960, 120, 90)):
        b.append(f'<path d="{ridge(rnd, base, amp, step)}" fill="{colour}"/>')
    for x, y in ((380, 300), (430, 270), (470, 310)):
        b.append(f'<path d="M{x} {y} q12 -10 24 0 q12 -10 24 0" fill="none" stroke="#3a3157" stroke-width="3" stroke-linecap="round"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Classic: Dhaka nights
def dhaka():
    rnd = random.Random(88)
    defs = (grad("sky", [(0, "#060b1e"), (.7, "#1d2453"), (1, "#3d2f62")])
            + grad("water", [(0, "#1a1d40"), (1, "#070a18")]))
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>', '<circle cx="260" cy="170" r="54" fill="#fff4d0"/><circle cx="282" cy="160" r="54" fill="#0b1230"/>']
    for _ in range(120):
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(420)}" r="{rnd.choice([.8, 1.2])}" fill="#fff" opacity=".6"/>')
    sky = []
    x = 0
    while x < W:
        w, h = rnd.randrange(50, 120), rnd.randrange(120, 420)
        sky.append(f'<rect x="{x}" y="{700 - h}" width="{w}" height="{h}" fill="#0d1230"/>')
        for wy in range(700 - h + 16, 690, 20):
            for wx in range(x + 8, x + w - 8, 14):
                if rnd.random() < .3:
                    sky.append(f'<rect x="{wx}" y="{wy}" width="6" height="9" fill="{rnd.choice(["#ffd58a", "#ffe9b8", "#9fd6ff"])}" opacity=".85"/>')
        x += w + rnd.randrange(2, 14)
    b.append("".join(sky))
    # mosque domes and minarets
    b.append('<g fill="#0a0e26"><path d="M620 700 V610 Q620 540 690 520 Q760 540 760 610 V700 Z"/><rect x="580" y="470" width="18" height="230"/><path d="M580 470 l9 -40 9 40 z"/>'
             '<rect x="782" y="470" width="18" height="230"/><path d="M782 470 l9 -40 9 40 z"/><rect x="687" y="490" width="6" height="34"/></g>')
    b.append(f'<rect x="0" y="700" width="{W}" height="300" fill="url(#water)"/>')
    for _ in range(90):
        x, y = rnd.randrange(W), rnd.randrange(712, 990)
        b.append(f'<path d="M{x} {y} h{rnd.randrange(10, 60)}" stroke="{rnd.choice(["#ffd58a", "#9fd6ff", "#ff7ac8"])}" stroke-width="3" opacity=".35" stroke-linecap="round"/>')
    # arched lake bridge with lights
    b.append('<path d="M-20 820 Q400 700 800 790 T1620 780" fill="none" stroke="#2a2f62" stroke-width="16"/>')
    for k in range(0, 34):
        t = k / 33
        x = -20 + 1640 * t
        y = 820 - 120 * math.sin(math.pi * min(1, t * 2)) * (1 if t < .5 else 0) + (0 if t < .5 else -10 - 30 * math.sin(math.pi * (t - .5) * 2))
        b.append(f'<circle cx="{x:.0f}" cy="{y - 14:.0f}" r="5" fill="{["#ff7ac8", "#7ad7ff", "#ffd23f"][k % 3]}"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Classic: Tea garden
def teagarden():
    rnd = random.Random(15)
    defs = grad("sky", [(0, "#cfe8f2"), (1, "#f6f0d8")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>', '<circle cx="1300" cy="170" r="70" fill="#fff6c8"/>']
    b.append(f'<path d="{ridge(rnd, 470, 160, 160)}" fill="#9cc7a4" opacity=".8"/>')
    for i, (base, colour, row) in enumerate(((560, "#6aa86f", "#4f8f58"), (680, "#4f9a5a", "#3a7c45"), (820, "#3d8a4b", "#2b6b37"))):
        b.append(f'<path d="{ridge(rnd, base, 120, 180)}" fill="{colour}"/>')
        for y in range(base + 10, H, 26 + i * 6):
            d = f"M-20 {y}"
            for x in range(0, W + 60, 60):
                d += f" q15 -{10 + i * 3} 30 0 q15 -{10 + i * 3} 30 0"
            b.append(f'<path d="{d}" fill="none" stroke="{row}" stroke-width="{7 + i * 2}" stroke-linecap="round" opacity=".9"/>')
    for x, y, s in ((300, 610, 1), (1150, 560, .8), (820, 700, 1.2)):
        b.append(f'<g transform="translate({x} {y}) scale({s})"><path d="M0 0 V-120" stroke="#5a4632" stroke-width="10"/>'
                 '<ellipse cx="0" cy="-140" rx="110" ry="34" fill="#2f6e3a"/><ellipse cx="0" cy="-170" rx="70" ry="24" fill="#3b8146"/></g>')
    b.append('<rect width="1600" height="1000" fill="#ffffff" opacity=".12"/>')
    return svg("".join(b), defs)


CODE_LINES = ["def build(project):", "for student in class:", "if tests.pass(): deploy()", "const ai = new Tutor()",
              "print(&quot;Hello, TTA&quot;)", "git commit -m &quot;ship it&quot;"]


# ---------------------------------------------------------------- Classic: Circuit
def circuit():
    rnd = random.Random(31)
    defs = (grad("bg", [(0, "#07131f"), (1, "#0d2233")])
            + '<filter id="glow"><feGaussianBlur stdDeviation="3"/></filter>')
    b = [f'<rect width="{W}" height="{H}" fill="url(#bg)"/>']
    traces, nodes = [], []
    for _ in range(70):
        x, y = rnd.randrange(0, W, 40), rnd.randrange(0, H, 40)
        d = f"M{x} {y}"
        for _ in range(rnd.randrange(2, 6)):
            if rnd.random() < .5:
                x += rnd.choice([-1, 1]) * rnd.randrange(40, 240, 40)
            else:
                y += rnd.choice([-1, 1]) * rnd.randrange(40, 200, 40)
            d += f" L{x} {y}"
        traces.append(d)
        nodes.append((x, y))
    paths = ["<path d='" + d + "'/>" for d in traces]
    b.append('<g fill="none" stroke="#1f5c74" stroke-width="3">' + "".join(paths) + '</g>')
    b.append('<g fill="none" stroke="#4fd1ff" stroke-width="3" filter="url(#glow)" opacity=".7">' + "".join(paths[::6]) + '</g>')
    for x, y in nodes:
        b.append(f'<circle cx="{x}" cy="{y}" r="6" fill="#0d2233" stroke="{rnd.choice(["#4fd1ff", "#eee246", "#2cf0b0"])}" stroke-width="3"/>')
    for i in range(14):
        y = 80 + i * 64
        b.append(f'<text x="{rnd.randrange(40, 1300)}" y="{y}" font-family="Consolas, monospace" font-size="18" fill="#4fd1ff" opacity=".18">'
                 + rnd.choice(CODE_LINES) + '</text>')
    b.append('<g transform="translate(1240 640)" opacity=".9"><rect x="-90" y="-90" width="180" height="180" rx="16" fill="#0f2a3d" stroke="#4fd1ff" stroke-width="4"/>'
             + "".join(f'<path d="M{-70 + k * 28} -90 v-30 M{-70 + k * 28} 90 v30 M-90 {-70 + k * 28} h-30 M90 {-70 + k * 28} h30" stroke="#4fd1ff" stroke-width="4"/>' for k in range(6)) +
             '<text x="0" y="14" text-anchor="middle" font-family="Bahnschrift, sans-serif" font-size="44" font-weight="700" fill="#eee246">TTA</text></g>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Playful: Dinosaurs
def dinosaurs():
    rnd = random.Random(65)
    defs = grad("sky", [(0, "#ffd9a0"), (1, "#ffefd2")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    b.append('<path d="M1100 620 L1260 300 L1330 300 L1490 620 Z" fill="#8c5a44"/><path d="M1260 300 L1330 300 L1310 340 L1280 340 Z" fill="#ff7a3d"/>'
             '<circle cx="1295" cy="250" r="40" fill="#bfb3ab"/><circle cx="1340" cy="200" r="55" fill="#cfc4bd"/><circle cx="1290" cy="150" r="40" fill="#ddd4ce"/>'
             '<path d="M1275 340 q-20 80 -50 140 M1315 340 q20 70 40 120" stroke="#ff7a3d" stroke-width="16" fill="none" stroke-linecap="round"/>')
    b.append(f'<path d="{ridge(rnd, 700, 120, 200)}" fill="#9bd36a"/><path d="{ridge(rnd, 820, 90, 220)}" fill="#7cc04f"/>')
    # ferns
    for x in (80, 620, 1500):
        b.append(f'<g transform="translate({x} 860)">' + "".join(
            f'<path d="M0 0 Q{-60 + k * 30} -120 {-110 + k * 55} -170" fill="none" stroke="#3f9a3a" stroke-width="14" stroke-linecap="round"/>' for k in range(5)) + '</g>')
    # long-neck dino (original "Lulu")
    b.append(
             '<g transform="translate(260 560)"><ellipse cx="160" cy="210" rx="150" ry="95" fill="#5ec2a0" stroke="#2c7a62" stroke-width="6"/>'
             '<path d="M60 170 Q20 40 60 -100" fill="none" stroke="#2c7a62" stroke-width="56" stroke-linecap="round"/><path d="M60 170 Q20 40 60 -100" fill="none" stroke="#5ec2a0" stroke-width="44" stroke-linecap="round"/>'
             '<ellipse cx="85" cy="-118" rx="58" ry="40" fill="#5ec2a0" stroke="#2c7a62" stroke-width="6"/><circle cx="100" cy="-128" r="9" fill="#1d2b2a"/><circle cx="103" cy="-131" r="3" fill="#fff"/>'
             '<path d="M110 -100 q14 8 26 -2" fill="none" stroke="#1d2b2a" stroke-width="4" stroke-linecap="round"/><circle cx="120" cy="-110" r="8" fill="#ff9fb0" opacity=".7"/>'
             '<path d="M300 220 Q380 230 420 180" fill="none" stroke="#2c7a62" stroke-width="30" stroke-linecap="round"/><path d="M300 220 Q380 230 420 180" fill="none" stroke="#5ec2a0" stroke-width="20" stroke-linecap="round"/>'
             + "".join(f'<rect x="{x}" y="270" width="36" height="70" rx="14" fill="#4aa888" stroke="#2c7a62" stroke-width="5"/>' for x in (60, 120, 210, 260))
             + "".join(f'<circle cx="{110 + k * 50}" cy="{140 + (k % 2) * 10}" r="14" fill="#f6d365"/>' for k in range(4)) + '</g>')
    # little orange dino (original "Rexi")
    b.append('<g transform="translate(1080 700)"><ellipse cx="80" cy="110" rx="80" ry="70" fill="#ff9f43" stroke="#b5651d" stroke-width="6"/>'
             '<ellipse cx="140" cy="20" rx="70" ry="55" fill="#ff9f43" stroke="#b5651d" stroke-width="6"/><circle cx="160" cy="5" r="10" fill="#2b1d12"/><circle cx="163" cy="2" r="3" fill="#fff"/>'
             '<path d="M150 45 q25 15 50 0" fill="none" stroke="#2b1d12" stroke-width="5" stroke-linecap="round"/><path d="M160 45 l6 10 6 -10 M180 45 l6 10 6 -10" fill="#fff"/>'
             '<path d="M10 120 Q-60 130 -80 90" fill="none" stroke="#b5651d" stroke-width="26" stroke-linecap="round"/><path d="M10 120 Q-60 130 -80 90" fill="none" stroke="#ff9f43" stroke-width="16" stroke-linecap="round"/>'
             '<path d="M130 100 l26 10" stroke="#b5651d" stroke-width="10" stroke-linecap="round"/><rect x="40" y="160" width="34" height="50" rx="12" fill="#e8892f"/><rect x="96" y="160" width="34" height="50" rx="12" fill="#e8892f"/>'
             + "".join(f'<path d="M{20 + k * 26} {48 - k * 3} l12 -26 12 26 z" fill="#ffd23f"/>' for k in range(4)) + '</g>')
    # pterodactyl
    b.append('<g transform="translate(700 220)"><path d="M0 0 Q-90 -60 -170 -10 Q-90 -20 -30 20 Z M0 0 Q90 -60 170 -10 Q90 -20 30 20 Z" fill="#b48cff" stroke="#6b4fb8" stroke-width="5"/>'
             '<ellipse cx="0" cy="10" rx="28" ry="20" fill="#b48cff" stroke="#6b4fb8" stroke-width="5"/><path d="M20 0 l50 -6 -44 18 z" fill="#ffb703"/><circle cx="12" cy="2" r="5" fill="#2b1d12"/></g>')
    # eggs
    for x, c in ((820, "#fff3d6"), (870, "#e6f7ff"), (845, "#ffe3ec")):
        b.append(f'<ellipse cx="{x}" cy="900" rx="28" ry="36" fill="{c}" stroke="#c9a46a" stroke-width="4"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Playful: Sundarbans
def jungle():
    rnd = random.Random(77)
    defs = (grad("sky", [(0, "#bfe9d6"), (1, "#f3f8e1")])
            + grad("water", [(0, "#5fa8a0"), (1, "#2d6e6b")]))
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>', '<circle cx="1350" cy="150" r="70" fill="#fff3b0"/>']
    # mangrove canopy line
    canopy = "".join(f'<circle cx="{x}" cy="{rnd.randrange(240, 330)}" r="{rnd.randrange(70, 120)}"/>' for x in range(-40, W + 80, 90))
    b.append(f'<g fill="#3c8f5a">{canopy}</g><g fill="#2f7a4b">' + "".join(f'<circle cx="{x}" cy="{rnd.randrange(330, 420)}" r="{rnd.randrange(60, 100)}"/>' for x in range(0, W + 80, 110)) + '</g>')
    b.append(f'<rect x="0" y="400" width="{W}" height="200" fill="#2f7a4b"/>')
    b.append(f'<rect x="0" y="600" width="{W}" height="400" fill="url(#water)"/>')
    # mangrove trunks with stilt roots
    for x in range(60, W, 170):
        b.append(f'<g stroke="#6b4a2b" fill="none" stroke-linecap="round"><path d="M{x} 420 V620" stroke-width="22"/>'
                 + "".join(f'<path d="M{x} {560 + k * 8} Q{x + d * 40} {600 + k * 4} {x + d * 70} 660" stroke-width="8"/>' for k, d in enumerate((-1, 1, -0.5, 0.6))) + '</g>')
    for _ in range(40):
        x, y = rnd.randrange(W), rnd.randrange(640, 990)
        b.append(f'<path d="M{x} {y} h{rnd.randrange(30, 90)}" stroke="#d8f3ec" stroke-width="3" opacity=".45" stroke-linecap="round"/>')
    # mud bank
    b.append('<path d="M300 760 Q600 700 960 750 Q1100 770 1150 820 L250 840 Z" fill="#a37a52"/>')
    # original cartoon Bengal tiger cub ("Bagha")
    stripes = "".join(f'<path d="M{x} -40 q10 30 0 60" stroke="#2b1d12" stroke-width="9" fill="none" stroke-linecap="round"/>' for x in (-60, -30, 0, 30, 60))
    b.append('<g transform="translate(700 600)">'
             '<path d="M150 150 Q260 130 250 40" fill="none" stroke="#2b1d12" stroke-width="30" stroke-linecap="round"/><path d="M150 150 Q260 130 250 40" fill="none" stroke="#f28c28" stroke-width="20" stroke-linecap="round"/>'
             f'<g transform="translate(60 150)"><ellipse rx="120" ry="80" fill="#f28c28" stroke="#2b1d12" stroke-width="6"/>{stripes}<ellipse cy="40" rx="70" ry="34" fill="#fff4e0"/></g>'
             '<g transform="translate(-40 40)">'
             '<circle cx="-62" cy="-70" r="28" fill="#f28c28" stroke="#2b1d12" stroke-width="6"/><circle cx="62" cy="-70" r="28" fill="#f28c28" stroke="#2b1d12" stroke-width="6"/>'
             '<circle cx="-62" cy="-70" r="12" fill="#ffd0b0"/><circle cx="62" cy="-70" r="12" fill="#ffd0b0"/>'
             '<circle r="92" fill="#f28c28" stroke="#2b1d12" stroke-width="6"/>'
             '<path d="M-30 -88 q6 20 0 34 M0 -92 v30 M30 -88 q-6 20 0 34" stroke="#2b1d12" stroke-width="8" fill="none" stroke-linecap="round"/>'
             '<path d="M-92 -6 h26 M-90 14 h22 M92 -6 h-26 M90 14 h-22" stroke="#2b1d12" stroke-width="8" stroke-linecap="round"/>'
             '<ellipse cy="36" rx="54" ry="40" fill="#fff4e0"/>'
             '<ellipse cx="-34" cy="-10" rx="12" ry="16" fill="#2b1d12"/><ellipse cx="34" cy="-10" rx="12" ry="16" fill="#2b1d12"/><circle cx="-30" cy="-15" r="4" fill="#fff"/><circle cx="38" cy="-15" r="4" fill="#fff"/>'
             '<path d="M-12 18 h24 l-12 12 z" fill="#e05a7a"/><path d="M0 30 q-14 18 -28 6 M0 30 q14 18 28 6" stroke="#2b1d12" stroke-width="5" fill="none" stroke-linecap="round"/>'
             '</g></g>')
    # spotted deer
    b.append('<g transform="translate(360 640)"><ellipse cx="0" cy="40" rx="70" ry="40" fill="#c98a4b"/>'
             + "".join(f'<circle cx="{x}" cy="{y}" r="6" fill="#fff4e0"/>' for x, y in ((-30, 30), (0, 22), (25, 35), (-10, 50), (40, 50)))
             + '<path d="M50 20 L80 -40" stroke="#c98a4b" stroke-width="24" stroke-linecap="round"/><ellipse cx="90" cy="-52" rx="26" ry="20" fill="#c98a4b"/><circle cx="96" cy="-56" r="5" fill="#2b1d12"/>'
             '<path d="M84 -70 l-10 -30 m10 30 l6 -34 M74 -100 l-10 -6 M90 -104 l10 -8" stroke="#6b4a2b" stroke-width="5" stroke-linecap="round"/>'
             + "".join(f'<path d="M{x} 70 v56" stroke="#a96f37" stroke-width="10" stroke-linecap="round"/>' for x in (-40, -20, 25, 45)) + '</g>')
    # kingfisher
    b.append('<g transform="translate(1260 470)"><path d="M-80 30 H80" stroke="#6b4a2b" stroke-width="10" stroke-linecap="round"/><ellipse cx="0" cy="0" rx="34" ry="26" fill="#1f8fd6"/>'
             '<circle cx="24" cy="-18" r="20" fill="#1f8fd6"/><ellipse cx="6" cy="10" rx="22" ry="14" fill="#f28c28"/><path d="M40 -20 l40 4 -40 8 z" fill="#e0452c"/><circle cx="30" cy="-22" r="5" fill="#fff"/><circle cx="31" cy="-22" r="2.5" fill="#102030"/></g>')
    for _ in range(18):
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(420, 620)}" r="4" fill="#fff6a0" opacity=".9"/>')
    return svg("".join(b), defs)


# ---------------------------------------------------------------- Playful: Candy land
def candy():
    rnd = random.Random(12)
    defs = grad("sky", [(0, "#ffd1ec"), (1, "#d9f1ff")])
    b = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    # donut sun
    b.append('<g transform="translate(1320 190)"><circle r="96" fill="#f5c48a"/><circle r="84" fill="#ff7eb6"/>'
             + "".join(f'<rect x="{rnd.randrange(-60, 60)}" y="{rnd.randrange(-60, 60)}" width="16" height="5" rx="2" fill="{rnd.choice(["#fff", "#ffe066", "#6ee7ff", "#a78bfa"])}" transform="rotate({rnd.randrange(180)})"/>' for _ in range(22))
             + '<circle r="30" fill="#ffd1ec"/></g>')
    for x, y, s in ((240, 170, 1), (760, 120, .8), (1000, 280, .7)):
        b.append(f'<g transform="translate({x} {y}) scale({s})" fill="#fff0fa"><circle r="50"/><circle cx="55" cy="-25" r="62"/><circle cx="115" r="50"/><rect width="115" height="50"/></g>')
    # ice-cream mountain
    b.append('<path d="M520 700 L760 330 L1000 700 Z" fill="#c98a5a"/><path d="M640 520 Q700 470 760 330 Q820 470 880 520 Q850 560 820 530 Q790 570 760 530 Q730 570 700 530 Q670 560 640 520 Z" fill="#fff6e8"/>'
             '<circle cx="760" cy="330" r="22" fill="#e0234e"/>')
    # gumdrop hills
    b.append(f'<path d="{ridge(rnd, 760, 140, 190)}" fill="#ffb3d9"/><path d="{ridge(rnd, 850, 100, 210)}" fill="#b9f0c8"/>')
    for x in range(40, W, 140):
        c = rnd.choice(["#ff5e8a", "#ffd23f", "#6ee7ff", "#a78bfa", "#5ee0a4"])
        b.append(f'<path d="M{x - 30} {960} Q{x} {880} {x + 30} {960} Z" fill="{c}"/><circle cx="{x - 8}" cy="930" r="5" fill="#fff" opacity=".7"/>')
    # lollipop trees
    for x, y, c in ((160, 620, "#ff5e8a"), (1150, 600, "#6ee7ff"), (1460, 660, "#ffd23f")):
        b.append(f'<path d="M{x} {y} V{y + 220}" stroke="#fff" stroke-width="14"/><circle cx="{x}" cy="{y}" r="70" fill="{c}"/>'
                 f'<path d="M{x} {y} m-50 0 a50 50 0 1 1 50 50 a35 35 0 1 1 -35 -35 a20 20 0 1 1 20 20" fill="none" stroke="#fff" stroke-width="10" opacity=".8"/>')
    # candy canes
    for x in (380, 1320):
        b.append(f'<path d="M{x} 960 V760 a40 40 0 0 1 80 0" fill="none" stroke="#fff" stroke-width="24" stroke-linecap="round"/>'
                 f'<path d="M{x} 960 V760 a40 40 0 0 1 80 0" fill="none" stroke="#e0234e" stroke-width="24" stroke-dasharray="18 18" stroke-linecap="butt"/>')
    for _ in range(40):
        b.append(f'<circle cx="{rnd.randrange(W)}" cy="{rnd.randrange(80, 600)}" r="{rnd.choice([3, 4, 6])}" fill="{rnd.choice(["#fff", "#ffe066", "#ff7eb6"])}" opacity=".8"/>')
    return svg("".join(b), defs)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, make in (("game", game), ("movies", movies), ("cartoon", cartoon), ("scifi", scifi), ("bangladesh", bangladesh), ("ocean", ocean),
                       ("aurora", aurora), ("waves", waves), ("mountains", mountains), ("dhaka", dhaka), ("teagarden", teagarden),
                       ("circuit", circuit), ("dinosaurs", dinosaurs), ("jungle", jungle), ("candy", candy)):
        (OUT / f"{name}.svg").write_text(make(), encoding="utf-8", newline="\n")
        print(name, (OUT / f"{name}.svg").stat().st_size, "bytes")
