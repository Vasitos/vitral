#!/usr/bin/env python3
"""Draws the “Comet” wallpaper: a horse of light running at night on a racetrack.

Everything is original and comes out of this file. Usage: draw.py [path to vitral]
"""
import math, random, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
VITRAL = sys.argv[1] if len(sys.argv) > 1 else "vitral"
W, H = 1920, 1080
TAU = math.tau


def svg(w, h, body, defs=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs>{defs}</defs>{body}</svg>'


def save(name, w, h, body, defs=""):
    (HERE / name).write_text(svg(w, h, body, defs) + "\n")


def gradient(id, colors, x2=0, y2=1):
    stops = "".join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o, c, a in colors)
    return f'<linearGradient id="{id}" x1="0" y1="0" x2="{x2}" y2="{y2}">{stops}</linearGradient>'


def smooth(pts, closed=True):
    """Curve through all the points."""
    n = len(pts)
    p = lambda i: pts[i % n] if closed else pts[max(0, min(n - 1, i))]
    d = f"M{pts[0][0]:.1f} {pts[0][1]:.1f}"
    for i in range(n if closed else n - 1):
        a, b, c, e = p(i - 1), p(i), p(i + 1), p(i + 2)
        d += "C" + " ".join(f"{v:.1f}" for v in (b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (e[0] - b[0]) / 6, c[1] - (e[1] - b[1]) / 6, *c))
    return d + ("z" if closed else "")


# --- The horse --------------------------------------------------------------

CW, CH, GROUND = 920, 640, 600
BODY = [(470, 183), (400, 199), (330, 190), (270, 186), (226, 210), (208, 255), (226, 306), (285, 322), (360, 312), (440, 330), (500, 326), (545, 284), (548, 232), (520, 190)]
NECK = [(448, 194), (505, 150), (560, 106), (612, 74), (640, 80), (644, 122), (618, 156), (590, 196), (566, 246), (545, 290), (490, 270)]
HEAD = [(616, 74), (648, 78), (684, 106), (722, 140), (737, 160), (732, 177), (714, 181), (692, 170), (668, 160), (640, 156), (618, 128)]
EARS = [[(622, 82), (628, 38), (648, 80)], [(640, 82), (654, 44), (664, 90)]]
BELOW = 98  # from the drawing at rest to the ground of the canvas


def turn(p, ang, c=(380, 250)):
    s, k = math.sin(ang), math.cos(ang)
    x, y = p[0] - c[0], p[1] - c[1]
    return c[0] + x * k - y * s, c[1] + x * s + y * k


def segment(a, b, ra, rb, color):
    ang = math.atan2(b[1] - a[1], b[0] - a[0]) + math.pi / 2
    n = (math.cos(ang), math.sin(ang))
    q = [(a[0] + n[0] * ra, a[1] + n[1] * ra), (b[0] + n[0] * rb, b[1] + n[1] * rb), (b[0] - n[0] * rb, b[1] - n[1] * rb), (a[0] - n[0] * ra, a[1] - n[1] * ra)]
    d = "M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in q) + "z"
    return f'<path fill="{color}" d="{d}"/><circle fill="{color}" cx="{a[0]:.1f}" cy="{a[1]:.1f}" r="{ra}"/><circle fill="{color}" cx="{b[0]:.1f}" cy="{b[1]:.1f}" r="{rb}"/>'


def leg(root, foot, front, air, color, hoof):
    """Two-bone leg that reaches `foot`, and the pastern with the hoof."""
    l1, l2 = (92, 84) if front else (100, 104)
    dx, dy = foot[0] - root[0], foot[1] - root[1]
    d = max(60, min(math.hypot(dx, dy), l1 + l2 - 1))
    base = math.atan2(dy, dx)
    foot = (root[0] + math.cos(base) * d, root[1] + math.sin(base) * d)
    elbow = math.acos(max(-1, min(1, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
    # The knee bends forward; the hock, backward.
    a = base + (-elbow if front else elbow)
    knee = (root[0] + math.cos(a) * l1, root[1] + math.sin(a) * l1)
    down = math.atan2(foot[1] - knee[1], foot[0] - knee[0])
    # On the ground the pastern points forward; in the air it hangs back.
    q = (down * (1 - air) * 0.4 + math.radians(50) * (1 - air) * 0.6) + air * (down + 0.55)
    tip = (foot[0] + math.cos(q) * 24, foot[1] + math.sin(q) * 24)
    end = (tip[0] + math.cos(q) * 13, tip[1] + math.sin(q) * 13)
    thick = (30, 13) if front else (42, 15)
    return segment(root, knee, *thick, color) + segment(knee, foot, thick[1], 9, color) + segment(foot, tip, 9, 8, color) + segment(tip, end, 9, 12, hoof), end


def step(phase, stance, stride, height):
    """Where the hoof is relative to its root: (x, how much it lifts, air from 0 to 1)."""
    phase %= 1
    if phase < stance:
        return stride * (1 - 2 * phase / stance), 0, 0
    s = (phase - stance) / (1 - stance)
    e = s * s * (3 - 2 * s)
    return stride * (2 * e - 1), height * math.sin(math.pi * s ** 0.8), math.sin(math.pi * s)


def ribbon(root, ang, length, width, t, offset, color, wave):
    left, right = [], []
    for i in range(9):
        s = i / 8
        side = wave * s * math.sin(TAU * (s * 1.1 - t) + offset)
        k, n = math.cos(ang), math.sin(ang)
        x, y = root[0] + k * length * s - n * side, root[1] + n * length * s + k * side
        g = width * (1 - s) ** 0.75 * (0.7 + 0.6 * s) + 0.4
        left.append((x - n * g, y + k * g))
        right.append((x + n * g, y - k * g))
    return f'<path fill="{color}" d="{smooth(left + right[::-1])}"/>'


def horse(t, legs, lean, rise, fire=0.0, neck=0.0):
    """`legs`: (x, height, air) of far hind, hind, far front, front."""
    place = lambda p: (lambda q: (q[0] + 120, q[1] + BELOW + 12 - rise))(turn(p, lean))
    head = lambda p: place(turn(p, neck, (500, 240)))
    defs = (
        gradient("coat", [(0, "#5b63d6", 1), (0.45, "#2f2f8f", 1), (1, "#1b1a55", 1)])
        + gradient("face", [(0, "#6d78ea", 1), (1, "#2c2b86", 1)], 0.4)
        + "".join(
            f'<linearGradient id="c{i}" x1="1" y1="0" x2="0" y2="0"><stop offset="0" stop-color="{a}"/><stop offset=".55" stop-color="{b}"/><stop offset="1" stop-color="{c}" stop-opacity="{0.15 + 0.35 * fire:.2f}"/></linearGradient>'
            for i, (a, b, c) in enumerate(
                [("#fff3c4", "#ff9d5c", "#ff4f87"), ("#c9fbff", "#5fc4ff", "#8a5bff"), ("#ffd0ec", "#ff74b8", "#a04dff")]
            )
        )
    )
    out = []
    roots = [((262, 285), False), ((276, 292), False), ((492, 292), True), ((506, 296), True)]
    drawn = []
    for i, ((root, front), (x, height, air)) in enumerate(zip(roots, legs)):
        far = i % 2 == 0
        r = place((root[0] + x * 0.22, root[1]))
        foot = (place(root)[0] + x, GROUND - 31 - height - (rise if height > 200 else 0))
        drawn.append(leg(r, foot, front, air, "#17164a" if far else "#292a80", "#7fe3ff" if not far else "#4a7fc4")[0])
    length = 1 + 0.3 * fire
    tail = place((226, 212))
    for j in range(7):
        out.append(ribbon((tail[0], tail[1] + j * 3), math.pi - 0.18 + j * 0.075, (190 + 26 * (j % 3)) * length, 13, t, j * 0.7, f"url(#c{j % 3})", 26))
    out += [drawn[0], drawn[2]]
    body = smooth([place(p) for p in BODY])
    out += [drawn[1], drawn[3]]
    out.append(f'<path fill="url(#coat)" d="{body}"/>')
    # The roots of the near legs blend into the body.
    out.append(f'<path fill="url(#coat)" d="{smooth([head(p) for p in NECK])}"/>')
    # Moonlight on the back.
    back = [place(p) for p in [(236, 206), (272, 193), (330, 197), (400, 206), (452, 196)]]
    out.append(f'<path fill="none" stroke="#a9b8ff" stroke-width="5" stroke-linecap="round" opacity=".75" d="{smooth(back, False)}"/>')
    # A constellation on the flank.
    points = [place(p) for p in [(262, 236), (306, 262), (352, 240), (398, 268), (446, 246), (492, 270)]]
    out.append(f'<path fill="none" stroke="#bfe9ff" stroke-width="1.6" opacity=".6" d="M{"L".join(f"{x:.1f} {y:.1f}" for x, y in points)}"/>')
    for k, (x, y) in enumerate(points):
        r = 5.5 + 2 * math.sin(TAU * t + k * 1.9)
        out.append(f'<path fill="#fff" d="M{x:.1f} {y - r * 1.6:.1f}L{x + r * .4:.1f} {y - r * .4:.1f}L{x + r * 1.6:.1f} {y:.1f}L{x + r * .4:.1f} {y + r * .4:.1f}L{x:.1f} {y + r * 1.6:.1f}L{x - r * .4:.1f} {y + r * .4:.1f}L{x - r * 1.6:.1f} {y:.1f}L{x - r * .4:.1f} {y - r * .4:.1f}z"/>')
    out.append(f'<path fill="#232372" d="{smooth([head(p) for p in EARS[1]])}"/>')
    out.append(f'<path fill="url(#face)" d="{smooth([head(p) for p in HEAD])}"/>')
    out.append(f'<path fill="#6d78ea" d="{smooth([head(p) for p in EARS[0]])}"/>')
    eye, nose = head((668, 113)), head((722, 158))
    out.append(f'<ellipse cx="{eye[0]:.1f}" cy="{eye[1]:.1f}" rx="8" ry="9.5" fill="#0e0d33"/><ellipse cx="{eye[0] + 1:.1f}" cy="{eye[1]:.1f}" rx="5.4" ry="7" fill="#8ff0ff"/><circle cx="{eye[0] + 3:.1f}" cy="{eye[1] - 3:.1f}" r="2.2" fill="#fff"/>')
    out.append(f'<ellipse cx="{nose[0]:.1f}" cy="{nose[1]:.1f}" rx="4.5" ry="3" fill="#14123f"/>')
    mouth = [head(p) for p in [(731, 171), (716, 169), (704, 163)]]
    out.append(f'<path fill="none" stroke="#14123f" stroke-width="2.4" stroke-linecap="round" d="{smooth(mouth, False)}"/>')
    blaze = [head(p) for p in [(660, 86), (676, 97), (690, 110), (676, 104)]]
    out.append(f'<path fill="#e9f6ff" d="{smooth(blaze)}"/>')
    # The mane grows along the neck; the forelock, between the ears.
    for j in range(11):
        s = j / 10
        root = head((455 + 172 * s, 190 - 116 * s - 14 * math.sin(math.pi * s)))
        out.append(ribbon(root, math.pi - 0.1 + 0.25 * (1 - s), (118 + 24 * (j % 3)) * length, 12, t, j * 0.55, f"url(#c{(j + 1) % 3})", 19))
    f = head((640, 78))
    out.append(ribbon(f, 0.75 + 0.12 * math.sin(TAU * t), 40, 7, t, 0, "#ffd9a0", 5))
    return svg(CW, CH, "".join(out), defs)


def cycle(n, draw):
    return [draw(i / n) for i in range(n)]


def trot(t):
    p = [step(t + f, 0.46, z, 46) for f, z in ((0.5, 62), (0, 62), (0, 58), (0.5, 58))]
    return horse(t, p, 0, 7 * abs(math.sin(TAU * t)), neck=math.radians(-7 + 2 * math.sin(2 * TAU * t)))


def gallop(strength):
    def frame(t):
        z = 112 * strength
        p = [step(t + f, 0.24, zz, a) for f, zz, a in ((0.0, z, 84), (-0.12, z, 84), (-0.42, z, 104), (-0.56, z, 104))]
        return horse(t, p, math.radians(-4.5) * math.sin(TAU * (t - 0.05)), 14 + 14 * math.sin(TAU * (t - 0.55)), strength - 1 and 1.0, math.radians(5 * math.sin(TAU * t + 0.6)))

    return frame


def blend(keys, t):
    for (t0, a), (t1, b) in zip(keys, keys[1:]):
        if t <= t1:
            s = (t - t0) / (t1 - t0)
            s = s * s * (3 - 2 * s)
            return [x + (y - x) * s for x, y in zip(a, b)]
    return keys[-1][1]


def jump(t):
    rise = 128 * max(0, math.sin(math.pi * min(1, max(0, (t - 0.12) / 0.74)))) ** 0.9
    lean = blend([(0, [0]), (0.2, [-15]), (0.5, [-2]), (0.8, [13]), (1, [0])], t)[0]
    #                 x  height air
    hind = blend([(0, [40, 0, 0]), (0.2, [-70, 0, 0]), (0.45, [-125, 130, 0.6]), (0.7, [-60, 190, 1]), (1, [90, 30, 0.4])], t)
    fore = blend([(0, [60, 20, 0.2]), (0.2, [70, 150, 1]), (0.45, [80, 215, 1]), (0.75, [120, 60, 0.2]), (1, [10, 0, 0])], t)
    shift = lambda v, dx: (v[0] + dx, v[1] * 0.98, v[2])
    p = [shift(hind, -16), shift(hind, 10), shift(fore, -22), shift(fore, 8)]
    return horse(t * 2, p, math.radians(lean), rise, 1.0, math.radians(-lean * 0.35))


def animate():
    for name, frames in {"trot": cycle(12, trot), "gallop": cycle(12, gallop(1.0)), "sprint": cycle(12, gallop(1.12)), "jump": [jump(i / 17) for i in range(18)]}.items():
        with tempfile.TemporaryDirectory() as tmp:
            for i, c in enumerate(frames):
                Path(tmp, f"{i:03}.svg").write_text(c)
            subprocess.run([VITRAL, "import", tmp, str(HERE / f"{name}.tpz")], check=True)


# --- The racetrack ----------------------------------------------------------


def repeated(x, r, draw):
    """What crosses one edge is also drawn on the other side, so the repetition does not show."""
    return "".join(draw(x + d) for d in (-W, 0, W) if -r < x + d < W + r)


def sky(rnd):
    defs = gradient("c", [(0, "#070a26", 1), (0.13, "#1d1650", 1), (0.22, "#5a2a7c", 1), (0.29, "#c9557f", 1), (0.35, "#ffb07a", 1), (1, "#ffb07a", 1)])
    defs += '<radialGradient id="h"><stop offset="0" stop-color="#cfe4ff" stop-opacity=".55"/><stop offset="1" stop-color="#cfe4ff" stop-opacity="0"/></radialGradient><radialGradient id="l" cx=".38" cy=".35"><stop offset="0" stop-color="#fffdf0"/><stop offset="1" stop-color="#d9dcff"/></radialGradient>'
    b = f'<rect width="{W}" height="{H}" fill="url(#c)"/>'
    for _ in range(230):
        y = rnd.random() ** 1.6 * 320
        b += f'<circle cx="{rnd.uniform(0, W):.0f}" cy="{y:.0f}" r="{rnd.uniform(.6, 1.9):.1f}" fill="#fff" opacity="{rnd.uniform(.25, .9) * (1 - y / 330):.2f}"/>'
    b += '<circle cx="1500" cy="215" r="250" fill="url(#h)"/><circle cx="1500" cy="215" r="104" fill="url(#l)"/>'
    for x, y, r in ((1462, 190, 17), (1530, 176, 11), (1516, 252, 22), (1456, 254, 9), (1560, 224, 8)):
        b += f'<circle cx="{x}" cy="{y}" r="{r}" fill="#b9bfee" opacity=".5"/>'
    save("sky.svg", W, H, b, defs)
    b = ""
    for _ in range(46):
        x, y, r = rnd.uniform(0, W), rnd.uniform(10, 330), rnd.uniform(5, 13)
        b += f'<path fill="#dfeaff" opacity="{rnd.uniform(.4, 1):.2f}" d="M{x:.0f} {y - r:.0f}Q{x:.0f} {y:.0f} {x + r:.0f} {y:.0f}Q{x:.0f} {y:.0f} {x:.0f} {y + r:.0f}Q{x:.0f} {y:.0f} {x - r:.0f} {y:.0f}Q{x:.0f} {y:.0f} {x:.0f} {y - r:.0f}z"/>'
    save("stars.svg", W, 360, b)


def clouds(rnd):
    b = ""
    for _ in range(9):
        x, y, s = rnd.uniform(0, W), rnd.uniform(90, 290), rnd.uniform(.6, 1.4)
        puffs = [(rnd.uniform(-130, 130) * s, rnd.uniform(-16, 8) * s, rnd.uniform(24, 46) * s) for _ in range(7)]
        op = rnd.uniform(.16, .34)
        b += repeated(x, 260, lambda cx: f'<g opacity="{op:.2f}" fill="#e6a4d6">' + "".join(f'<ellipse cx="{cx + dx:.0f}" cy="{y + dy:.0f}" rx="{r * 1.9:.0f}" ry="{r * .55:.0f}"/>' for dx, dy, r in puffs) + "</g>")
    save("clouds.svg", W, 340, b)


def city(rnd):
    b, x = "", 0
    defs = gradient("e", [(0, "#4a2467", 1), (1, "#a1466f", 1)])
    while x < W:
        w = min(rnd.randint(46, 120), W - x)
        h = rnd.randint(40, 150)
        b += f'<rect x="{x}" y="{260 - h}" width="{w + 1}" height="{h}" fill="url(#e)"/>'
        for wy in range(260 - h + 12, 250, 18):
            for wx in range(x + 9, x + w - 10, 15):
                if rnd.random() < .34:
                    b += f'<rect x="{wx}" y="{wy}" width="6" height="8" fill="#ffd79a" opacity="{rnd.uniform(.35, .9):.2f}"/>'
        x += w
    save("city.svg", W, 260, b, defs)


STANDS = 330


def stands(rnd):
    defs = gradient("t", [(0, "#2a2163", 1), (1, "#15123c", 1)]) + gradient("m", [(0, "#1c184c", 1), (1, "#2c2468", 1)])
    b = f'<rect y="70" width="{W}" height="{STANDS - 70}" fill="url(#m)"/>'
    for i in range(5):
        b += f'<rect y="{112 + i * 38}" width="{W}" height="5" fill="#3a3182"/>'
    for x in range(120, W, 240):
        b += f'<rect x="{x - 6}" y="50" width="12" height="{STANDS - 50}" fill="#120f35"/>'
    b += f'<path fill="url(#t)" d="M0 26H{W}V74H0z"/><rect y="70" width="{W}" height="6" fill="#7a6cff"/>'
    # The light board, off.
    b += f'<rect y="{STANDS - 62}" width="{W}" height="62" fill="#0c0a26"/>'
    save("stands.svg", W, STANDS, b, defs)

    colors = ["#ff7eb6", "#7ee0ff", "#ffd36e", "#a58bff", "#7effc5", "#ff9d6e"]
    for k in range(2):
        b = ""
        for row in range(4):
            y = 40 + row * 38
            for x in range(k * 13 + (row % 2) * 7, W, 26):
                xx = x + rnd.uniform(-4, 4)
                c, s = rnd.choice(colors), rnd.uniform(.85, 1.12)
                arms = rnd.random() < .4
                b += repeated(xx, 16, lambda cx: f'<g transform="translate({cx:.1f} {y}) scale({s:.2f})"><path fill="{c}" opacity=".62" d="M-9 24V8q0-8 9-8t9 8v16z"/>' + (f'<path stroke="{c}" stroke-width="4" stroke-linecap="round" d="M-7 6L-11-13M7 6L11-13"/>' if arms else "") + '<circle cy="-6" r="6.5" fill="#e9c3b4"/><path fill="#1a1440" d="M-7-6a7 7 0 0 1 14 0q-7-5-14 0z"/></g>')
        save(f"crowd{k + 1}.svg", W, 190, b)

    # Bars of the board in three groups: each follows a part of the music.
    for name, rest, color in (("bass", 0, "#ff4f9a"), ("mids", 1, "#ffc24f"), ("treble", 2, "#4fd8ff")):
        b = ""
        for i, x in enumerate(range(0, W, 20)):
            if (i // 4) % 3 == rest:
                for j in range(rnd.randint(2, 5)):
                    b += f'<rect x="{x + 4}" y="{46 - j * 10}" width="13" height="7" rx="2" fill="{color}"/>'
        save(f"board-{name}.svg", W, 62, b)

    # Light towers and their beams.
    b, light = "", ""
    for x in (300, 940, 1580):
        b += f'<path fill="#17133f" d="M{x - 7} 90h14l5 390h-24z"/><rect x="{x - 62}" y="36" width="124" height="58" rx="8" fill="#17133f"/>'
        light += f'<path fill="url(#r)" d="M{x - 60} 66L{x - 330} 480H{x + 330}L{x + 60} 66z"/>'
        for i in range(8):
            cx, cy = x - 45 + (i % 4) * 30, 52 + (i // 4) * 26
            b += f'<circle cx="{cx}" cy="{cy}" r="9.5" fill="#fff4cf"/>'
            light += f'<circle cx="{cx}" cy="{cy}" r="22" fill="url(#f)"/>'
    save("towers.svg", W, 480, b)
    save("beams.svg", W, 480, light, gradient("r", [(0, "#ffe9b8", .5), (1, "#ffe9b8", 0)]) + '<radialGradient id="f"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#ffd98a" stop-opacity="0"/></radialGradient>')


def track(rnd):
    defs = gradient("p", [(0, "#1c5a57", 1), (1, "#2f8a63", 1)])
    b = f'<rect width="{W}" height="130" fill="url(#p)"/>'
    for i in range(6):
        b += f'<path fill="#fff" opacity=".07" d="M{i * 320 + 60} 0h160l-60 130h-160z"/>'
    save("grass.svg", W, 130, b, defs)
    b = ""
    for x in range(0, W, 240):
        b += f'<path fill="#d7dcff" d="M{x + 116} 16h9l-14 62h-9z"/>'
    b += f'<rect y="6" width="{W}" height="13" rx="0" fill="#fff"/><rect y="15" width="{W}" height="4" fill="#a7aee6"/>'
    save("fence.svg", W, 80, b)
    defs = gradient("a", [(0, "#8d4f5e", 1), (.4, "#6d3856", 1), (1, "#2a1738", 1)])
    b = f'<rect width="{W}" height="350" fill="url(#a)"/>'
    for _ in range(150):
        x, y = rnd.uniform(0, W), rnd.uniform(8, 345)
        l, op, c = rnd.uniform(30, 90) * (1 + y / 160), rnd.uniform(.08, .3), rnd.choice(["#ffc7a8", "#1d0f2c"])
        b += repeated(x, 320, lambda cx: f'<rect x="{cx:.0f}" y="{y:.0f}" width="{l:.0f}" height="{1.5 + y / 70:.1f}" rx="2" fill="{c}" opacity="{op:.2f}"/>')
    save("dirt.svg", W, 350, b, defs)
    # Grass very close to the camera, already blurred by the speed.
    b = ""
    for _ in range(90):
        x, l, y = rnd.uniform(0, W), rnd.uniform(160, 420), rnd.uniform(30, 120)
        c, op = rnd.choice(["#0f2f3a", "#154a4a", "#0b1f30"]), rnd.uniform(.35, .8)
        b += repeated(x, 430, lambda cx: f'<path fill="{c}" opacity="{op:.2f}" d="M{cx:.0f} 130Q{cx + l * .3:.0f} {y:.0f} {cx + l:.0f} {y - 8:.0f}Q{cx + l * .6:.0f} {y + 26:.0f} {cx + l * .5:.0f} 130z"/>')
    save("turf.svg", W, 130, b)
    save("shadow.svg", 620, 60, '<ellipse cx="310" cy="30" rx="300" ry="26" fill="url(#s)"/>', '<radialGradient id="s"><stop offset="0" stop-color="#0d0620" stop-opacity=".75"/><stop offset="1" stop-color="#0d0620" stop-opacity="0"/></radialGradient>')


def loose():
    save("blimp.svg", 300, 170,
            '<path fill="#3a2f8f" d="M22 38l-16-26 40 10zM22 88l-16 26 40-10z"/><ellipse cx="156" cy="64" rx="138" ry="56" fill="url(#g)"/><path fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="3" d="M24 52Q156 26 290 52M24 78Q156 104 290 78"/><rect x="116" y="112" width="84" height="26" rx="10" fill="#2a2270"/><path fill="#ffe6a3" d="M126 119h14v11h-14zM151 119h14v11h-14zM176 119h14v11h-14z"/><circle cx="156" cy="64" r="34" fill="#1b1650"/><path fill="#ffe6a3" d="M138 48l22 16-22 16zM165 48h7v32h-7zM177 48h7v32h-7z"/>',
            gradient("g", [(0, "#ff9ac6", 1), (.6, "#b45de0", 1), (1, "#5b3bb5", 1)]))
    shapes = {
        "spark": "M24 2c2 14 8 20 22 22-14 2-20 8-22 22-2-14-8-20-22-22C16 22 22 16 24 2z",
        "paper": "M8 14l26-6 6 24-26 6z",
        "note": "M18 40a8 6 0 1 1-3-9V8l24-5v28a8 6 0 1 1-4-5V13l-17 4z",
    }
    for name, d in shapes.items():
        save(f"{name}.svg", 48, 48, f'<path fill="#fff" d="{d}"/>')
    save("dust.svg", 64, 64, '<circle cx="32" cy="32" r="32" fill="url(#p)"/>', '<radialGradient id="p"><stop offset="0" stop-color="#fff" stop-opacity=".5"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>')
    save("streak.svg", 260, 14, '<path fill="url(#e)" d="M0 7Q200 0 250 1a6 6 0 0 1 0 12Q200 14 0 7z"/>', gradient("e", [(0, "#fff", 0), (1, "#fff", 1)], 1, 0))


if __name__ == "__main__":
    rnd = random.Random(7)
    for part in (sky, clouds, city, stands, track):
        part(rnd)
    loose()
    animate()
