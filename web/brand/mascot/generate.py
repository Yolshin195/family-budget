#!/usr/bin/env python3
"""Маскот Лин (панголин): собирает SVG всех поз. Запуск: python3 web/brand/mascot/generate.py"""

import math
from pathlib import Path

OUT = Path(__file__).parent
INK = "#3b2a2a"
CREAM, CREAM_D = "#fff4e3", "#f3d9b8"
PINK = "#f59a86"
ADULT = ["#e08447", "#e78e50", "#ec9859"]
BABY = ["#f6c471", "#f8cb7e", "#fad28b"]
BRAND, BRAND_D = "#4f46e5", "#312e81"  # фирменный индиго — только в вещах
EDGE = {"a": "#a9562a", "b": "#c98a35"}


def ell(x, y, rx, ry, fill, extra=""):
    return f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" fill="{fill}" {extra}/>'


def path(d, fill="none", stroke=None, w=0, extra=""):
    s = f' stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"' if stroke else ""
    return f'<path d="{d}" fill="{fill}"{s} {extra}/>'


def group(content, x=0, y=0, s=1.0, r=0):
    return f'<g transform="translate({x} {y}) rotate({r}) scale({s})">{content}</g>'


def scale(x, y, ang, w, h, fill, edge):
    """Чешуйка: основание в (x, y), кончик смотрит под углом ang (градусы, 0 — вправо)."""
    d = (
        f"M0 {-h * 0.12:.1f}C{-w * 0.34:.1f} {-h * 0.12:.1f} {-w * 0.5:.1f} {h * 0.12:.1f} {-w * 0.52:.1f} {h * 0.44:.1f}"  # noqa: E501
        f"C{-w * 0.52:.1f} {h * 0.8:.1f} {-w * 0.3:.1f} {h:.1f} 0 {h:.1f}"
        f"C{w * 0.3:.1f} {h:.1f} {w * 0.52:.1f} {h * 0.8:.1f} {w * 0.52:.1f} {h * 0.44:.1f}"
        f"C{w * 0.5:.1f} {h * 0.12:.1f} {w * 0.34:.1f} {-h * 0.12:.1f} 0 {-h * 0.12:.1f}Z"
    )
    return f'<g transform="translate({x:.1f} {y:.1f}) rotate({ang - 90:.1f})">' + path(d, fill, edge, 3.5) + "</g>"


def ring(cx, cy, rx, ry, a0, a1, n, w, h, pal, edge, shift=0, accents=(), droop=0.0):
    """Дуга чешуек вокруг эллипса, кончиками наружу; droop наклоняет их вниз."""
    out = []
    for i in range(n):
        a = a0 + (a1 - a0) * (i + 0.5) / n
        t = math.radians(a)
        x, y = cx + rx * math.cos(t), cy + ry * math.sin(t)
        dx, dy = math.cos(t), math.sin(t) + droop
        fill = dict(accents).get(i, pal[(i * 2 + shift) % 3])
        out.append(scale(x, y, math.degrees(math.atan2(dy, dx)), w, h, fill, edge))
    return "".join(out)


def tail(pts, w0, w1, rows, pal, edge, accents=()):
    """Хвост вдоль кубической кривой: ряды через равные отрезки, черепицей от основания к кончику."""

    def at(t):
        a, b, c, d = pts
        u = 1 - t
        p = [u**3 * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t**3 * d[k] for k in (0, 1)]
        q = [3 * u * u * (b[k] - a[k]) + 6 * u * t * (c[k] - b[k]) + 3 * t * t * (d[k] - c[k]) for k in (0, 1)]
        return p[0], p[1], math.atan2(q[1], q[0])

    line, length = [(0.0, *at(0))], 0.0
    for i in range(1, 401):
        p = at(i / 400)
        length += math.dist(p[:2], line[-1][1:3])
        line.append((length, *p))
    step = length / (rows - 1)
    # подложка, чтобы между чешуйками не было просветов
    out = [ell(x, y, r, r, pal[0]) for s, x, y, _ in line[::8] for r in [(w0 + (w1 - w0) * s / length) * 0.44]]
    for r in range(rows - 1, -1, -1):
        _, x, y, a = min(line, key=lambda p: abs(p[0] - r * step))
        width = w0 + (w1 - w0) * r / (rows - 1)
        n = 1 if r == rows - 1 else 2 + r % 2
        sw = width / n * (1.2 if n > 1 else 1.0)
        for i in sorted(range(n), key=lambda i: -abs(i - (n - 1) / 2)):
            off = (i - (n - 1) / 2) * width / n
            fill = dict(accents).get((r, i), pal[(i + r) % 3])
            out.append(
                scale(
                    x - math.sin(a) * off,
                    y + math.cos(a) * off,
                    math.degrees(a) + off / width * 24,
                    sw,
                    step * 1.75,
                    fill,
                    edge,
                )
            )
    return "".join(out)


def eyes(mood):
    o = []
    for s in (-1, 1):
        x = s * 68
        if mood == "happy" or (mood == "wink" and s == 1):
            o.append(path(f"M{x - 25} 6Q{x} -30 {x + 25} 6", "none", INK, 11))
        elif mood == "sleep":
            o.append(path(f"M{x - 24} -4Q{x} 20 {x + 24} -4", "none", INK, 10))
        else:
            big = 1.12 if mood == "oops" else 1
            o.append(ell(x, -4, 30 * big, 36 * big, INK))
            o.append(ell(x, 12, 20 * big, 17 * big, "#8a5a3c", 'opacity=".7"'))
            o.append(ell(x + 10, -19, 11 * big, 12 * big, "#fff") + ell(x - 10, 12, 5.5, 5.5, "#fff"))
    if mood == "sly":  # косится на малыша, бровь домиком
        o = []
        for x, ry in ((-66, 36), (66, 31)):
            o.append(ell(x, 0, 34, ry, "#fff", f'stroke="{INK}" stroke-width="5"'))
            o.append(ell(x + 12, 8, 18, 20, INK) + ell(x + 18, 1, 6, 7, "#fff"))
        o.append(path("M-98 -56Q-70 -82 -38 -62M36 -44Q66 -52 98 -34", "none", INK, 10))
    if mood == "wink":
        o.append(path("M-98 -58Q-70 -82 -40 -62", "none", INK, 10))
    if mood == "oops":
        o.append(path("M-104 -62Q-82 -78 -60 -72M104 -62Q82 -78 60 -72", "none", INK, 8))
    return "".join(o)


def face(mood, e):
    """Мордочка: широкие щёки и мягкий вытянутый носик без острых углов."""
    o = [
        path(
            "M0 -70C38 -108 146 -94 150 -2C153 62 118 88 86 104C62 118 52 148 0 148C-52 148 -62 118 -86 104C-118 88 -153 62 -150 -2C-146 -94 -38 -108 0 -70Z",  # noqa: E501
            CREAM,
            e,
            3.5,
        )
    ]
    o.append(ell(-100, 46, 25, 16, PINK, 'opacity=".6"') + ell(100, 46, 25, 16, PINK, 'opacity=".6"'))
    o.append(eyes(mood))
    o.append(ell(0, 100, 62, 46, "#ffe6c6"))
    o.append(ell(0, 76, 29, 20, INK) + ell(-9, 69, 8, 5, "#fff", 'opacity=".75"'))
    if mood == "oops":
        o.append(ell(0, 122, 11, 13, "#9f3a35"))
    elif mood == "sleep":
        o.append(path("M-14 116Q0 126 14 116", "none", INK, 6))
    elif mood in ("happy", "open"):
        o.append(
            path("M-30 108Q0 118 30 108Q24 140 0 140Q-24 140 -30 108Z", "#9f3a35", INK, 5) + ell(0, 131, 13, 6, PINK)
        )
    else:  # ухмылка набок
        o.append(path("M-20 118Q8 132 38 104M31 99Q41 100 44 109", "none", INK, 7))
    return "".join(o)


def head(mood="open", baby=False):
    """Голова: капюшон из чешуи, ушки, мордочка."""
    pal, e = (BABY, EDGE["b"]) if baby else (ADULT, EDGE["a"])
    o = [ell(0, -16, 164, 146, pal[0])]
    o.append(ring(0, -10, 124, 112, 164, 376, 9, 94, 60, pal, e, 0))
    o.append(ring(0, -8, 92, 76, 172, 368, 7, 96, 62, pal, e, 1))
    o.append(ring(0, -8, 52, 36, 200, 340, 4, 92, 64, pal, e, 0))
    for s in (-1, 1):  # ушки маленькие
        o.append(
            ell(s * 156, 26, 22, 27, CREAM_D, f'stroke="{e}" stroke-width="3.5"')
            + ell(s * 157, 28, 11, 15, PINK, 'opacity=".8"')
        )
    return "".join(o) + face(mood, e)


def paw(x, y, r=0):
    e = EDGE["a"]
    c = "".join(path(f"M{i * 15 - 7} -18Q{i * 17} -52 {i * 15 + 7} -18Z", "#fff", e, 3) for i in (-1, 1, 0))
    return group(c + ell(0, 0, 30, 28, CREAM, f'stroke="{e}" stroke-width="3.5"'), x, y, 1, r)


def arm(x0, y0, x1, y1, hand=0):
    """Рукав из трёх чешуек от плеча и лапка с коготками поверх."""
    a = math.degrees(math.atan2(y1 - y0, x1 - x0))
    n = math.dist((x0, y0), (x1, y1))
    o = [ell(x0, y0, 34, 34, ADULT[2], f'stroke="{EDGE["a"]}" stroke-width="3.5"')]
    o += [
        scale(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, a, 72 - k * 3, n * 0.42 + 14, ADULT[k], EDGE["a"])
        for k, t in enumerate((0.5, 0.25, 0))
    ]
    return "".join(o) + paw(x1, y1, hand)


def foot(x, s):
    c = "".join(
        ell(x + s * 8 + i * 22, 912, 11, 10, "#fff", f'stroke="{EDGE["a"]}" stroke-width="3"') for i in (-1, 0, 1)
    )
    return ell(x, 893, 56, 31, CREAM_D, f'stroke="{EDGE["a"]}" stroke-width="3.5"') + c


def body():
    p, e = ADULT, EDGE["a"]
    o = [ell(450, 710, 165, 185, p[0])]
    for a0, a1 in ((-40, 84), (220, 96)):
        o.append(ring(450, 700, 128, 148, a0, a1, 6, 96, 84, p, e, 0, (), 0.5))
    o.append(ell(450, 712, 124, 166, CREAM, f'stroke="{e}" stroke-width="3.5"'))
    o.append(path("M392 800Q450 822 508 800M404 838Q450 854 496 838", "none", CREAM_D, 7))
    return "".join(o)


def coin(x, y, s=1.0):
    return group(
        ell(0, 0, 50, 50, "#d97706")
        + ell(0, -4, 50, 48, "#f59e0b")
        + ell(0, -4, 37, 35, "#fbbf24")
        + path("M0 14C-26 -4 -20 -24 -7 -22Q-1 -21 0 -14Q1 -21 7 -22C20 -24 26 -4 0 14Z", "#fff7ed"),
        x,
        y,
        s,
    )


def colander():
    """Дуршлаг вместо шлема: малыш всегда чудит."""
    dots = "".join(ell(x, y, 9, 9, BRAND_D) for x, y in ((-60, -118), (0, -128), (60, -118), (-32, -156), (32, -156)))
    return (
        path("M-128 -120Q-176 -138 -160 -84M128 -120Q176 -138 160 -84", "none", BRAND_D, 15)
        + path("M-138 -76C-138 -236 138 -236 138 -76Q0 -112 -138 -76Z", BRAND)
        + dots
        + path("M-150 -72Q0 -112 150 -72", "none", BRAND_D, 22)
    )


def tail_baby(mood, loot=""):
    pal = tail(
        [(500, 800), (700, 935), (1030, 900), (885, 545)],
        150,
        70,
        15,
        ADULT,
        EDGE["a"],
    )
    b = ring(0, 95, 92, 74, -30, 210, 9, 66, 58, BABY, EDGE["b"], 0, (), 0.3) + ell(
        0, 110, 84, 82, CREAM, f'stroke="{EDGE["b"]}" stroke-width="5"'
    )
    hands = "".join(ell(s * 62, 142, 25, 21, CREAM, f'stroke="{EDGE["b"]}" stroke-width="5"') for s in (-1, 1))
    # малыш сидит на изгибе хвоста
    return pal + group(b + head(mood, True) + colander() + loot + hands, 742, 690, 0.52, 7)


def figure(mood, front, baby="happy", loot="", tilt=0):
    return (
        ell(560, 926, 390, 24, INK, 'opacity=".10"')
        + tail_baby(baby, loot)
        + body()
        + foot(376, -1)
        + foot(524, 1)
        + group(head(mood), 450, 372, 1.22, tilt)
        + front
    )


def receipt():
    z = "".join(f"l-14 {12 if i % 2 == 0 else -12}" for i in range(14))
    o = [path(f"M352 640H548V846{z}Z", "#fff", EDGE["a"], 3.5)]
    for i, (w, c) in enumerate(((112, "#10b981"), (138, "#f59e0b"), (70, "#10b981"))):
        y = 696 + i * 46
        o.append(path(f"M380 {y - 14}h{58 - i * 9}", "none", "#d6d3d1", 7))
        o.append(path(f"M380 {y + 4}h140", "none", "#f0eeec", 12) + path(f"M380 {y + 4}h{w}", "none", c, 12))
    return "".join(o)


def limit_bar():
    return (
        path("M372 726H528", "none", EDGE["a"], 41)
        + path("M372 726H528", "none", "#fff", 34)
        + path("M374 726H502", "none", "#e11d48", 22)
        + path("M374 720H500", "none", "#fff", 4, 'opacity=".4"')
    )


def ball(mood="sleep"):
    p, e = ADULT, EDGE["a"]
    o = [ell(500, 906, 300, 24, INK, 'opacity=".10"'), ell(500, 520, 340, 340, p[0])]
    o.append(ring(500, 520, 286, 286, 0, 360, 14, 146, 106, p, e, 0))
    o.append(ring(500, 520, 214, 214, 13, 373, 12, 136, 112, p, e, 1))
    # хвост обёрнут вокруг мордочки снизу; его начало прячут три чешуйки
    o.append(
        tail(
            [(765, 500), (800, 850), (400, 880), (250, 640)],
            160,
            84,
            12,
            p,
            e,
        )
    )
    o.append(ring(500, 520, 206, 206, -50, 22, 2, 136, 116, p, e, 1))
    o.append(ell(500, 520, 205, 205, "#8a4524"))
    o.append(group(face(mood, e), 500, 490, 1.2, -6))
    o.append(paw(415, 690, -8) + paw(612, 690, 8))
    return "".join(o)


def svg(title, content, box="0 0 1000 1000"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img"><title>{title}</title>{content}</svg>\n'


POSES = {
    "lin-hello": (
        "Лин машет лапкой, а малыш утащил монетку",
        figure("sly", arm(322, 660, 196, 560, -20) + arm(594, 650, 520, 752, -70), loot=coin(0, 196, 1.3), tilt=3),
    ),
    "lin-receipt": (
        "Лин разбирает чек",
        figure("happy", receipt() + arm(300, 640, 350, 740, 60) + arm(600, 640, 550, 740, -60), "open"),
    ),
    "lin-limit": (
        "Лин заметил: лимит на исходе",
        figure("oops", limit_bar() + arm(312, 672, 300, 492, 22) + arm(588, 672, 600, 492, -22), "oops"),
    ),
    "lin-coin": ("Лин свернулся монеткой: всё сошлось", ball()),
    "lin-avatar": (
        "Лин",
        '<rect width="1000" height="1000" rx="220" fill="#c9d0fb"/>' + group(head("wink"), 500, 500, 2.05),
    ),
}

if __name__ == "__main__":
    for name, (title, content) in POSES.items():
        (OUT / f"{name}.svg").write_text(svg(title, content), encoding="utf-8")
