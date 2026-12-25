#!/usr/bin/env python3
"""Dibuja el fondo «Cometa»: un caballo de luz que corre de noche en un hipódromo.

Todo es original y sale de este archivo. Uso: dibujar.py [ruta de vitral]
"""
import math, random, subprocess, sys, tempfile
from pathlib import Path

AQUI = Path(__file__).resolve().parent
VITRAL = sys.argv[1] if len(sys.argv) > 1 else "vitral"
W, H = 1920, 1080
TAU = math.tau


def svg(w, h, body, defs=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs>{defs}</defs>{body}</svg>'


def guardar(nombre, w, h, body, defs=""):
    (AQUI / nombre).write_text(svg(w, h, body, defs) + "\n")


def degradado(id, colores, x2=0, y2=1):
    paradas = "".join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o, c, a in colores)
    return f'<linearGradient id="{id}" x1="0" y1="0" x2="{x2}" y2="{y2}">{paradas}</linearGradient>'


def suave(pts, cerrado=True):
    """Curva que pasa por todos los puntos."""
    n = len(pts)
    p = lambda i: pts[i % n] if cerrado else pts[max(0, min(n - 1, i))]
    d = f"M{pts[0][0]:.1f} {pts[0][1]:.1f}"
    for i in range(n if cerrado else n - 1):
        a, b, c, e = p(i - 1), p(i), p(i + 1), p(i + 2)
        d += "C" + " ".join(f"{v:.1f}" for v in (b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (e[0] - b[0]) / 6, c[1] - (e[1] - b[1]) / 6, *c))
    return d + ("z" if cerrado else "")


# --- El caballo -------------------------------------------------------------

CW, CH, SUELO = 920, 640, 600
CUERPO = [(470, 183), (400, 199), (330, 190), (270, 186), (226, 210), (208, 255), (226, 306), (285, 322), (360, 312), (440, 330), (500, 326), (545, 284), (548, 232), (520, 190)]
CUELLO = [(448, 194), (505, 150), (560, 106), (612, 74), (640, 80), (644, 122), (618, 156), (590, 196), (566, 246), (545, 290), (490, 270)]
CABEZA = [(616, 74), (648, 78), (684, 106), (722, 140), (737, 160), (732, 177), (714, 181), (692, 170), (668, 160), (640, 156), (618, 128)]
OREJAS = [[(622, 82), (628, 38), (648, 80)], [(640, 82), (654, 44), (664, 90)]]
ABAJO = 98  # del dibujo en reposo al suelo del lienzo


def girar(p, ang, c=(380, 250)):
    s, k = math.sin(ang), math.cos(ang)
    x, y = p[0] - c[0], p[1] - c[1]
    return c[0] + x * k - y * s, c[1] + x * s + y * k


def tramo(a, b, ra, rb, color):
    ang = math.atan2(b[1] - a[1], b[0] - a[0]) + math.pi / 2
    n = (math.cos(ang), math.sin(ang))
    q = [(a[0] + n[0] * ra, a[1] + n[1] * ra), (b[0] + n[0] * rb, b[1] + n[1] * rb), (b[0] - n[0] * rb, b[1] - n[1] * rb), (a[0] - n[0] * ra, a[1] - n[1] * ra)]
    d = "M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in q) + "z"
    return f'<path fill="{color}" d="{d}"/><circle fill="{color}" cx="{a[0]:.1f}" cy="{a[1]:.1f}" r="{ra}"/><circle fill="{color}" cx="{b[0]:.1f}" cy="{b[1]:.1f}" r="{rb}"/>'


def pata(raiz, pie, delantera, vuelo, color, casco):
    """Pata de dos huesos que llega hasta `pie`, y la cuartilla con el casco."""
    l1, l2 = (92, 84) if delantera else (100, 104)
    dx, dy = pie[0] - raiz[0], pie[1] - raiz[1]
    d = max(60, min(math.hypot(dx, dy), l1 + l2 - 1))
    base = math.atan2(dy, dx)
    pie = (raiz[0] + math.cos(base) * d, raiz[1] + math.sin(base) * d)
    codo = math.acos(max(-1, min(1, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
    # La rodilla se dobla hacia adelante; el corvejón, hacia atrás.
    a = base + (-codo if delantera else codo)
    rod = (raiz[0] + math.cos(a) * l1, raiz[1] + math.sin(a) * l1)
    baja = math.atan2(pie[1] - rod[1], pie[0] - rod[0])
    # En el suelo la cuartilla apunta adelante; en el aire cuelga hacia atrás.
    q = (baja * (1 - vuelo) * 0.4 + math.radians(50) * (1 - vuelo) * 0.6) + vuelo * (baja + 0.55)
    punta = (pie[0] + math.cos(q) * 24, pie[1] + math.sin(q) * 24)
    fin = (punta[0] + math.cos(q) * 13, punta[1] + math.sin(q) * 13)
    gordo = (30, 13) if delantera else (42, 15)
    return tramo(raiz, rod, *gordo, color) + tramo(rod, pie, gordo[1], 9, color) + tramo(pie, punta, 9, 8, color) + tramo(punta, fin, 9, 12, casco), fin


def paso(fase, apoyo, zancada, alto):
    """Dónde está el casco respecto a su raíz: (x, cuánto se levanta, vuelo de 0 a 1)."""
    fase %= 1
    if fase < apoyo:
        return zancada * (1 - 2 * fase / apoyo), 0, 0
    s = (fase - apoyo) / (1 - apoyo)
    e = s * s * (3 - 2 * s)
    return zancada * (2 * e - 1), alto * math.sin(math.pi * s ** 0.8), math.sin(math.pi * s)


def cinta(raiz, ang, largo, ancho, t, desfase, color, onda):
    izq, der = [], []
    for i in range(9):
        s = i / 8
        lado = onda * s * math.sin(TAU * (s * 1.1 - t) + desfase)
        k, n = math.cos(ang), math.sin(ang)
        x, y = raiz[0] + k * largo * s - n * lado, raiz[1] + n * largo * s + k * lado
        g = ancho * (1 - s) ** 0.75 * (0.7 + 0.6 * s) + 0.4
        izq.append((x - n * g, y + k * g))
        der.append((x + n * g, y - k * g))
    return f'<path fill="{color}" d="{suave(izq + der[::-1])}"/>'


def caballo(t, patas, giro, sube, fuego=0.0, cuello=0.0):
    """`patas`: (x, alto, vuelo) de trasera lejana, trasera, delantera lejana, delantera."""
    lleva = lambda p: (lambda q: (q[0] + 120, q[1] + ABAJO + 12 - sube))(girar(p, giro))
    cabeza = lambda p: lleva(girar(p, cuello, (500, 240)))
    defs = (
        degradado("piel", [(0, "#5b63d6", 1), (0.45, "#2f2f8f", 1), (1, "#1b1a55", 1)])
        + degradado("cara", [(0, "#6d78ea", 1), (1, "#2c2b86", 1)], 0.4)
        + "".join(
            f'<linearGradient id="c{i}" x1="1" y1="0" x2="0" y2="0"><stop offset="0" stop-color="{a}"/><stop offset=".55" stop-color="{b}"/><stop offset="1" stop-color="{c}" stop-opacity="{0.15 + 0.35 * fuego:.2f}"/></linearGradient>'
            for i, (a, b, c) in enumerate(
                [("#fff3c4", "#ff9d5c", "#ff4f87"), ("#c9fbff", "#5fc4ff", "#8a5bff"), ("#ffd0ec", "#ff74b8", "#a04dff")]
            )
        )
    )
    out = []
    raices = [((262, 285), False), ((276, 292), False), ((492, 292), True), ((506, 296), True)]
    dibujadas = []
    for i, ((raiz, delantera), (x, alto, vuelo)) in enumerate(zip(raices, patas)):
        lejos = i % 2 == 0
        r = lleva((raiz[0] + x * 0.22, raiz[1]))
        pie = (lleva(raiz)[0] + x, SUELO - 31 - alto - (sube if alto > 200 else 0))
        dibujadas.append(pata(r, pie, delantera, vuelo, "#17164a" if lejos else "#292a80", "#7fe3ff" if not lejos else "#4a7fc4")[0])
    largo = 1 + 0.3 * fuego
    cola = lleva((226, 212))
    for j in range(7):
        out.append(cinta((cola[0], cola[1] + j * 3), math.pi - 0.18 + j * 0.075, (190 + 26 * (j % 3)) * largo, 13, t, j * 0.7, f"url(#c{j % 3})", 26))
    out += [dibujadas[0], dibujadas[2]]
    cuerpo = suave([lleva(p) for p in CUERPO])
    out += [dibujadas[1], dibujadas[3]]
    out.append(f'<path fill="url(#piel)" d="{cuerpo}"/>')
    # Las raíces de las patas cercanas se funden con el cuerpo.
    out.append(f'<path fill="url(#piel)" d="{suave([cabeza(p) for p in CUELLO])}"/>')
    # Luz de luna en el lomo.
    lomo = [lleva(p) for p in [(236, 206), (272, 193), (330, 197), (400, 206), (452, 196)]]
    out.append(f'<path fill="none" stroke="#a9b8ff" stroke-width="5" stroke-linecap="round" opacity=".75" d="{suave(lomo, False)}"/>')
    # Una constelación en el costado.
    puntos = [lleva(p) for p in [(262, 236), (306, 262), (352, 240), (398, 268), (446, 246), (492, 270)]]
    out.append(f'<path fill="none" stroke="#bfe9ff" stroke-width="1.6" opacity=".6" d="M{"L".join(f"{x:.1f} {y:.1f}" for x, y in puntos)}"/>')
    for k, (x, y) in enumerate(puntos):
        r = 5.5 + 2 * math.sin(TAU * t + k * 1.9)
        out.append(f'<path fill="#fff" d="M{x:.1f} {y - r * 1.6:.1f}L{x + r * .4:.1f} {y - r * .4:.1f}L{x + r * 1.6:.1f} {y:.1f}L{x + r * .4:.1f} {y + r * .4:.1f}L{x:.1f} {y + r * 1.6:.1f}L{x - r * .4:.1f} {y + r * .4:.1f}L{x - r * 1.6:.1f} {y:.1f}L{x - r * .4:.1f} {y - r * .4:.1f}z"/>')
    out.append(f'<path fill="#232372" d="{suave([cabeza(p) for p in OREJAS[1]])}"/>')
    out.append(f'<path fill="url(#cara)" d="{suave([cabeza(p) for p in CABEZA])}"/>')
    out.append(f'<path fill="#6d78ea" d="{suave([cabeza(p) for p in OREJAS[0]])}"/>')
    ojo, nariz = cabeza((668, 113)), cabeza((722, 158))
    out.append(f'<ellipse cx="{ojo[0]:.1f}" cy="{ojo[1]:.1f}" rx="8" ry="9.5" fill="#0e0d33"/><ellipse cx="{ojo[0] + 1:.1f}" cy="{ojo[1]:.1f}" rx="5.4" ry="7" fill="#8ff0ff"/><circle cx="{ojo[0] + 3:.1f}" cy="{ojo[1] - 3:.1f}" r="2.2" fill="#fff"/>')
    out.append(f'<ellipse cx="{nariz[0]:.1f}" cy="{nariz[1]:.1f}" rx="4.5" ry="3" fill="#14123f"/>')
    boca = [cabeza(p) for p in [(731, 171), (716, 169), (704, 163)]]
    out.append(f'<path fill="none" stroke="#14123f" stroke-width="2.4" stroke-linecap="round" d="{suave(boca, False)}"/>')
    lucero = [cabeza(p) for p in [(660, 86), (676, 97), (690, 110), (676, 104)]]
    out.append(f'<path fill="#e9f6ff" d="{suave(lucero)}"/>')
    # La crin nace a lo largo del cuello; el flequillo, entre las orejas.
    for j in range(11):
        s = j / 10
        raiz = cabeza((455 + 172 * s, 190 - 116 * s - 14 * math.sin(math.pi * s)))
        out.append(cinta(raiz, math.pi - 0.1 + 0.25 * (1 - s), (118 + 24 * (j % 3)) * largo, 12, t, j * 0.55, f"url(#c{(j + 1) % 3})", 19))
    f = cabeza((640, 78))
    out.append(cinta(f, 0.75 + 0.12 * math.sin(TAU * t), 40, 7, t, 0, "#ffd9a0", 5))
    return svg(CW, CH, "".join(out), defs)


def ciclo(n, dibuja):
    return [dibuja(i / n) for i in range(n)]


def trote(t):
    p = [paso(t + f, 0.46, z, 46) for f, z in ((0.5, 62), (0, 62), (0, 58), (0.5, 58))]
    return caballo(t, p, 0, 7 * abs(math.sin(TAU * t)), cuello=math.radians(-7 + 2 * math.sin(2 * TAU * t)))


def galope(fuerza):
    def cuadro(t):
        z = 112 * fuerza
        p = [paso(t + f, 0.24, zz, a) for f, zz, a in ((0.0, z, 84), (-0.12, z, 84), (-0.42, z, 104), (-0.56, z, 104))]
        return caballo(t, p, math.radians(-4.5) * math.sin(TAU * (t - 0.05)), 14 + 14 * math.sin(TAU * (t - 0.55)), fuerza - 1 and 1.0, math.radians(5 * math.sin(TAU * t + 0.6)))

    return cuadro


def mezcla(claves, t):
    for (t0, a), (t1, b) in zip(claves, claves[1:]):
        if t <= t1:
            s = (t - t0) / (t1 - t0)
            s = s * s * (3 - 2 * s)
            return [x + (y - x) * s for x, y in zip(a, b)]
    return claves[-1][1]


def salto(t):
    sube = 128 * max(0, math.sin(math.pi * min(1, max(0, (t - 0.12) / 0.74)))) ** 0.9
    giro = mezcla([(0, [0]), (0.2, [-15]), (0.5, [-2]), (0.8, [13]), (1, [0])], t)[0]
    #                 x     alto vuelo
    tras = mezcla([(0, [40, 0, 0]), (0.2, [-70, 0, 0]), (0.45, [-125, 130, 0.6]), (0.7, [-60, 190, 1]), (1, [90, 30, 0.4])], t)
    dela = mezcla([(0, [60, 20, 0.2]), (0.2, [70, 150, 1]), (0.45, [80, 215, 1]), (0.75, [120, 60, 0.2]), (1, [10, 0, 0])], t)
    alza = lambda v, dx: (v[0] + dx, v[1] * 0.98, v[2])
    p = [alza(tras, -16), alza(tras, 10), alza(dela, -22), alza(dela, 8)]
    return caballo(t * 2, p, math.radians(giro), sube, 1.0, math.radians(-giro * 0.35))


def animar():
    for nombre, cuadros in {"trote": ciclo(12, trote), "galope": ciclo(12, galope(1.0)), "sprint": ciclo(12, galope(1.12)), "salto": [salto(i / 17) for i in range(18)]}.items():
        with tempfile.TemporaryDirectory() as tmp:
            for i, c in enumerate(cuadros):
                Path(tmp, f"{i:03}.svg").write_text(c)
            subprocess.run([VITRAL, "importar", tmp, str(AQUI / f"{nombre}.tpz")], check=True)


# --- El hipódromo -----------------------------------------------------------


def repetido(x, r, dibuja):
    """Lo que cruza un borde se dibuja también del otro lado, para que la repetición no se note."""
    return "".join(dibuja(x + d) for d in (-W, 0, W) if -r < x + d < W + r)


def cielo(rnd):
    defs = degradado("c", [(0, "#070a26", 1), (0.13, "#1d1650", 1), (0.22, "#5a2a7c", 1), (0.29, "#c9557f", 1), (0.35, "#ffb07a", 1), (1, "#ffb07a", 1)])
    defs += '<radialGradient id="h"><stop offset="0" stop-color="#cfe4ff" stop-opacity=".55"/><stop offset="1" stop-color="#cfe4ff" stop-opacity="0"/></radialGradient><radialGradient id="l" cx=".38" cy=".35"><stop offset="0" stop-color="#fffdf0"/><stop offset="1" stop-color="#d9dcff"/></radialGradient>'
    b = f'<rect width="{W}" height="{H}" fill="url(#c)"/>'
    for _ in range(230):
        y = rnd.random() ** 1.6 * 320
        b += f'<circle cx="{rnd.uniform(0, W):.0f}" cy="{y:.0f}" r="{rnd.uniform(.6, 1.9):.1f}" fill="#fff" opacity="{rnd.uniform(.25, .9) * (1 - y / 330):.2f}"/>'
    b += '<circle cx="1500" cy="215" r="250" fill="url(#h)"/><circle cx="1500" cy="215" r="104" fill="url(#l)"/>'
    for x, y, r in ((1462, 190, 17), (1530, 176, 11), (1516, 252, 22), (1456, 254, 9), (1560, 224, 8)):
        b += f'<circle cx="{x}" cy="{y}" r="{r}" fill="#b9bfee" opacity=".5"/>'
    guardar("cielo.svg", W, H, b, defs)
    b = ""
    for _ in range(46):
        x, y, r = rnd.uniform(0, W), rnd.uniform(10, 330), rnd.uniform(5, 13)
        b += f'<path fill="#dfeaff" opacity="{rnd.uniform(.4, 1):.2f}" d="M{x:.0f} {y - r:.0f}Q{x:.0f} {y:.0f} {x + r:.0f} {y:.0f}Q{x:.0f} {y:.0f} {x:.0f} {y + r:.0f}Q{x:.0f} {y:.0f} {x - r:.0f} {y:.0f}Q{x:.0f} {y:.0f} {x:.0f} {y - r:.0f}z"/>'
    guardar("estrellas.svg", W, 360, b)


def nubes(rnd):
    b = ""
    for _ in range(9):
        x, y, s = rnd.uniform(0, W), rnd.uniform(90, 290), rnd.uniform(.6, 1.4)
        bolas = [(rnd.uniform(-130, 130) * s, rnd.uniform(-16, 8) * s, rnd.uniform(24, 46) * s) for _ in range(7)]
        op = rnd.uniform(.16, .34)
        b += repetido(x, 260, lambda cx: f'<g opacity="{op:.2f}" fill="#e6a4d6">' + "".join(f'<ellipse cx="{cx + dx:.0f}" cy="{y + dy:.0f}" rx="{r * 1.9:.0f}" ry="{r * .55:.0f}"/>' for dx, dy, r in bolas) + "</g>")
    guardar("nubes.svg", W, 340, b)


def ciudad(rnd):
    b, x = "", 0
    defs = degradado("e", [(0, "#4a2467", 1), (1, "#a1466f", 1)])
    while x < W:
        w = min(rnd.randint(46, 120), W - x)
        h = rnd.randint(40, 150)
        b += f'<rect x="{x}" y="{260 - h}" width="{w + 1}" height="{h}" fill="url(#e)"/>'
        for wy in range(260 - h + 12, 250, 18):
            for wx in range(x + 9, x + w - 10, 15):
                if rnd.random() < .34:
                    b += f'<rect x="{wx}" y="{wy}" width="6" height="8" fill="#ffd79a" opacity="{rnd.uniform(.35, .9):.2f}"/>'
        x += w
    guardar("ciudad.svg", W, 260, b, defs)


GRADA = 330


def grada(rnd):
    defs = degradado("t", [(0, "#2a2163", 1), (1, "#15123c", 1)]) + degradado("m", [(0, "#1c184c", 1), (1, "#2c2468", 1)])
    b = f'<rect y="70" width="{W}" height="{GRADA - 70}" fill="url(#m)"/>'
    for i in range(5):
        b += f'<rect y="{112 + i * 38}" width="{W}" height="5" fill="#3a3182"/>'
    for x in range(120, W, 240):
        b += f'<rect x="{x - 6}" y="50" width="12" height="{GRADA - 50}" fill="#120f35"/>'
    b += f'<path fill="url(#t)" d="M0 26H{W}V74H0z"/><rect y="70" width="{W}" height="6" fill="#7a6cff"/>'
    # El tablero de luces, apagado.
    b += f'<rect y="{GRADA - 62}" width="{W}" height="62" fill="#0c0a26"/>'
    guardar("grada.svg", W, GRADA, b, defs)

    colores = ["#ff7eb6", "#7ee0ff", "#ffd36e", "#a58bff", "#7effc5", "#ff9d6e"]
    for k in range(2):
        b = ""
        for fila in range(4):
            y = 40 + fila * 38
            for x in range(k * 13 + (fila % 2) * 7, W, 26):
                xx = x + rnd.uniform(-4, 4)
                c, s = rnd.choice(colores), rnd.uniform(.85, 1.12)
                brazo = rnd.random() < .4
                b += repetido(xx, 16, lambda cx: f'<g transform="translate({cx:.1f} {y}) scale({s:.2f})"><path fill="{c}" opacity=".62" d="M-9 24V8q0-8 9-8t9 8v16z"/>' + (f'<path stroke="{c}" stroke-width="4" stroke-linecap="round" d="M-7 6L-11-13M7 6L11-13"/>' if brazo else "") + '<circle cy="-6" r="6.5" fill="#e9c3b4"/><path fill="#1a1440" d="M-7-6a7 7 0 0 1 14 0q-7-5-14 0z"/></g>')
        guardar(f"publico{k + 1}.svg", W, 190, b)

    # Barras del tablero en tres grupos: cada uno sigue una parte de la música.
    for nombre, resto, color in (("graves", 0, "#ff4f9a"), ("medios", 1, "#ffc24f"), ("agudos", 2, "#4fd8ff")):
        b = ""
        for i, x in enumerate(range(0, W, 20)):
            if (i // 4) % 3 == resto:
                for j in range(rnd.randint(2, 5)):
                    b += f'<rect x="{x + 4}" y="{46 - j * 10}" width="13" height="7" rx="2" fill="{color}"/>'
        guardar(f"tablero-{nombre}.svg", W, 62, b)

    # Torres de luz y sus haces.
    b, luz = "", ""
    for x in (300, 940, 1580):
        b += f'<path fill="#17133f" d="M{x - 7} 90h14l5 390h-24z"/><rect x="{x - 62}" y="36" width="124" height="58" rx="8" fill="#17133f"/>'
        luz += f'<path fill="url(#r)" d="M{x - 60} 66L{x - 330} 480H{x + 330}L{x + 60} 66z"/>'
        for i in range(8):
            cx, cy = x - 45 + (i % 4) * 30, 52 + (i // 4) * 26
            b += f'<circle cx="{cx}" cy="{cy}" r="9.5" fill="#fff4cf"/>'
            luz += f'<circle cx="{cx}" cy="{cy}" r="22" fill="url(#f)"/>'
    guardar("torres.svg", W, 480, b)
    guardar("haces.svg", W, 480, luz, degradado("r", [(0, "#ffe9b8", .5), (1, "#ffe9b8", 0)]) + '<radialGradient id="f"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#ffd98a" stop-opacity="0"/></radialGradient>')


def pista(rnd):
    defs = degradado("p", [(0, "#1c5a57", 1), (1, "#2f8a63", 1)])
    b = f'<rect width="{W}" height="130" fill="url(#p)"/>'
    for i in range(6):
        b += f'<path fill="#fff" opacity=".07" d="M{i * 320 + 60} 0h160l-60 130h-160z"/>'
    guardar("cesped.svg", W, 130, b, defs)
    b = ""
    for x in range(0, W, 240):
        b += f'<path fill="#d7dcff" d="M{x + 116} 16h9l-14 62h-9z"/>'
    b += f'<rect y="6" width="{W}" height="13" rx="0" fill="#fff"/><rect y="15" width="{W}" height="4" fill="#a7aee6"/>'
    guardar("valla.svg", W, 80, b)
    defs = degradado("a", [(0, "#8d4f5e", 1), (.4, "#6d3856", 1), (1, "#2a1738", 1)])
    b = f'<rect width="{W}" height="350" fill="url(#a)"/>'
    for _ in range(150):
        x, y = rnd.uniform(0, W), rnd.uniform(8, 345)
        l, op, c = rnd.uniform(30, 90) * (1 + y / 160), rnd.uniform(.08, .3), rnd.choice(["#ffc7a8", "#1d0f2c"])
        b += repetido(x, 320, lambda cx: f'<rect x="{cx:.0f}" y="{y:.0f}" width="{l:.0f}" height="{1.5 + y / 70:.1f}" rx="2" fill="{c}" opacity="{op:.2f}"/>')
    guardar("tierra.svg", W, 350, b, defs)
    # Pasto muy cerca de la cámara, ya barrido por la velocidad.
    b = ""
    for _ in range(90):
        x, l, y = rnd.uniform(0, W), rnd.uniform(160, 420), rnd.uniform(30, 120)
        c, op = rnd.choice(["#0f2f3a", "#154a4a", "#0b1f30"]), rnd.uniform(.35, .8)
        b += repetido(x, 430, lambda cx: f'<path fill="{c}" opacity="{op:.2f}" d="M{cx:.0f} 130Q{cx + l * .3:.0f} {y:.0f} {cx + l:.0f} {y - 8:.0f}Q{cx + l * .6:.0f} {y + 26:.0f} {cx + l * .5:.0f} 130z"/>')
    guardar("pasto.svg", W, 130, b)
    guardar("sombra.svg", 620, 60, '<ellipse cx="310" cy="30" rx="300" ry="26" fill="url(#s)"/>', '<radialGradient id="s"><stop offset="0" stop-color="#0d0620" stop-opacity=".75"/><stop offset="1" stop-color="#0d0620" stop-opacity="0"/></radialGradient>')


def sueltos():
    guardar("globo.svg", 300, 170,
            '<path fill="#3a2f8f" d="M22 38l-16-26 40 10zM22 88l-16 26 40-10z"/><ellipse cx="156" cy="64" rx="138" ry="56" fill="url(#g)"/><path fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="3" d="M24 52Q156 26 290 52M24 78Q156 104 290 78"/><rect x="116" y="112" width="84" height="26" rx="10" fill="#2a2270"/><path fill="#ffe6a3" d="M126 119h14v11h-14zM151 119h14v11h-14zM176 119h14v11h-14z"/><circle cx="156" cy="64" r="34" fill="#1b1650"/><path fill="#ffe6a3" d="M138 48l22 16-22 16zM165 48h7v32h-7zM177 48h7v32h-7z"/>',
            degradado("g", [(0, "#ff9ac6", 1), (.6, "#b45de0", 1), (1, "#5b3bb5", 1)]))
    formas = {
        "chispa": "M24 2c2 14 8 20 22 22-14 2-20 8-22 22-2-14-8-20-22-22C16 22 22 16 24 2z",
        "papel": "M8 14l26-6 6 24-26 6z",
        "nota": "M18 40a8 6 0 1 1-3-9V8l24-5v28a8 6 0 1 1-4-5V13l-17 4z",
    }
    for nombre, d in formas.items():
        guardar(f"{nombre}.svg", 48, 48, f'<path fill="#fff" d="{d}"/>')
    guardar("polvo.svg", 64, 64, '<circle cx="32" cy="32" r="32" fill="url(#p)"/>', '<radialGradient id="p"><stop offset="0" stop-color="#fff" stop-opacity=".5"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>')
    guardar("estela.svg", 260, 14, '<path fill="url(#e)" d="M0 7Q200 0 250 1a6 6 0 0 1 0 12Q200 14 0 7z"/>', degradado("e", [(0, "#fff", 0), (1, "#fff", 1)], 1, 0))


if __name__ == "__main__":
    rnd = random.Random(7)
    for parte in (cielo, nubes, ciudad, grada, pista):
        parte(rnd)
    sueltos()
    animar()
