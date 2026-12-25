#!/usr/bin/env python3
"""Dibuja la rama de cerezo del fondo (rama.svg). Siempre sale igual. Uso: dibujar.py"""
import math
import random
from pathlib import Path

r = random.Random(12)
ramas, flores = [], []


def crecer(x, y, a, largo, grueso, nivel):
    puntos = [(x, y, grueso)]
    pasos = 7
    for i in range(1, pasos + 1):
        a += r.uniform(-0.16, 0.16) + 0.015
        x, y = x + math.cos(a) * largo / pasos, y + math.sin(a) * largo / pasos
        g = grueso * (1 - 0.62 * i / pasos)
        puntos.append((x, y, g))
        if nivel and i > 1 and r.random() < 0.62:
            lado = r.choice((-1, 1))
            crecer(x, y, a + lado * r.uniform(0.45, 0.95), largo * r.uniform(0.38, 0.6), g * 0.72, nivel - 1)
        if nivel < 2:
            for _ in range(r.randint(0, 3)):
                flores.append((x + r.gauss(0, 15), y + r.gauss(0, 13), r.uniform(10, 19), r.random()))
    izq, der = [], []
    for (x0, y0, g), (x1, y1, _) in zip(puntos, puntos[1:] + [(2 * puntos[-1][0] - puntos[-2][0], 2 * puntos[-1][1] - puntos[-2][1], 0)]):
        n = math.atan2(y1 - y0, x1 - x0) + math.pi / 2
        izq.append(f"{x0 + math.cos(n) * g / 2:.0f} {y0 + math.sin(n) * g / 2:.0f}")
        der.append(f"{x0 - math.cos(n) * g / 2:.0f} {y0 - math.sin(n) * g / 2:.0f}")
    ramas.append(f'<path d="M{"L".join(izq + der[::-1])}Z"/>')


crecer(1010, 40, math.pi - 0.16, 830, 40, 3)
crecer(1010, 190, math.pi - 0.42, 400, 24, 2)
petalo = "M0 0C-.62-.28-.58-.98-.14-1L0-.86.14-1C.58-.98.62-.28 0 0Z"
flor = "".join(f'<path d="{petalo}" transform="rotate({72 * i})"/>' for i in range(5)) + '<circle r=".17" fill="#c23a62"/>'
# El lienzo sale de lo dibujado, para que nada quede cortado. A la derecha sí: la rama viene de afuera.
x0 = min(x - s for x, _, s, _ in flores) - 20
y0 = min(y - s for _, y, s, _ in flores) - 20
alto = max(y + s for _, y, s, _ in flores) + 20 - y0
ancho = 1000 - x0
print(f"rama de {ancho:.0f} × {alto:.0f}, arriba en {y0:.0f}")
usos = "".join(
    f'<use href="#f" fill="{["#f7a8c0", "#ffc6d6", "#ffe1ea"][int(t * 3)]}" transform="translate({x:.0f} {y:.0f})rotate({t * 360:.0f})scale({s:.1f})"/>'
    for x, y, s, t in sorted(flores, key=lambda f: f[3])
)
(Path(__file__).parent / "rama.svg").write_text(
    f'<svg xmlns="http://www.w3.org/2000/svg" width="{ancho:.0f}" height="{alto:.0f}" viewBox="{x0:.0f} {y0:.0f} {ancho:.0f} {alto:.0f}"><defs><g id="f">{flor}</g></defs>'
    f'<g fill="#1f1226">{"".join(ramas)}</g>{usos}</svg>\n'
)
