#!/usr/bin/env python3
"""Draws the cherry branch of the wallpaper (branch.svg). Always comes out the same. Usage: draw.py"""
import math
import random
from pathlib import Path

r = random.Random(12)
branches, flowers = [], []


def grow(x, y, a, length, thick, level):
    points = [(x, y, thick)]
    steps = 7
    for i in range(1, steps + 1):
        a += r.uniform(-0.16, 0.16) + 0.015
        x, y = x + math.cos(a) * length / steps, y + math.sin(a) * length / steps
        g = thick * (1 - 0.62 * i / steps)
        points.append((x, y, g))
        if level and i > 1 and r.random() < 0.62:
            side = r.choice((-1, 1))
            grow(x, y, a + side * r.uniform(0.45, 0.95), length * r.uniform(0.38, 0.6), g * 0.72, level - 1)
        if level < 2:
            for _ in range(r.randint(0, 3)):
                flowers.append((x + r.gauss(0, 15), y + r.gauss(0, 13), r.uniform(10, 19), r.random()))
    left, right = [], []
    for (x0, y0, g), (x1, y1, _) in zip(points, points[1:] + [(2 * points[-1][0] - points[-2][0], 2 * points[-1][1] - points[-2][1], 0)]):
        n = math.atan2(y1 - y0, x1 - x0) + math.pi / 2
        left.append(f"{x0 + math.cos(n) * g / 2:.0f} {y0 + math.sin(n) * g / 2:.0f}")
        right.append(f"{x0 - math.cos(n) * g / 2:.0f} {y0 - math.sin(n) * g / 2:.0f}")
    branches.append(f'<path d="M{"L".join(left + right[::-1])}Z"/>')


grow(1010, 40, math.pi - 0.16, 830, 40, 3)
grow(1010, 190, math.pi - 0.42, 400, 24, 2)
petal = "M0 0C-.62-.28-.58-.98-.14-1L0-.86.14-1C.58-.98.62-.28 0 0Z"
flower = "".join(f'<path d="{petal}" transform="rotate({72 * i})"/>' for i in range(5)) + '<circle r=".17" fill="#c23a62"/>'
# The canvas comes from what was drawn, so nothing is cut. Except on the right: the branch comes from outside.
x0 = min(x - s for x, _, s, _ in flowers) - 20
y0 = min(y - s for _, y, s, _ in flowers) - 20
height = max(y + s for _, y, s, _ in flowers) + 20 - y0
width = 1000 - x0
print(f"branch of {width:.0f} × {height:.0f}, top at {y0:.0f}")
uses = "".join(
    f'<use href="#f" fill="{["#f7a8c0", "#ffc6d6", "#ffe1ea"][int(t * 3)]}" transform="translate({x:.0f} {y:.0f})rotate({t * 360:.0f})scale({s:.1f})"/>'
    for x, y, s, t in sorted(flowers, key=lambda f: f[3])
)
(Path(__file__).parent / "branch.svg").write_text(
    f'<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0f}" height="{height:.0f}" viewBox="{x0:.0f} {y0:.0f} {width:.0f} {height:.0f}"><defs><g id="f">{flower}</g></defs>'
    f'<g fill="#1f1226">{"".join(branches)}</g>{uses}</svg>\n'
)
