#!/usr/bin/env python3
"""Маскот Лин (панголин): собирает SVG всех поз. Запуск: python3 web/brand/mascot/generate.py"""

import math
from pathlib import Path

OUT = Path(__file__).parent
INK = "#1e1b4b"
CREAM, CREAM_D = "#fff1dc", "#f6dcb8"
PINK = "#fb9a9a"
ADULT = ["#4338ca", "#4f46e5", "#5b52e8"]
BABY = ["#818cf8", "#8f99fa", "#a5b4fc"]
ACCENTS = ["#f59e0b", "#10b981", "#fb7185"]  # цвета полос лимитов
EDGE = {"a": "#312e81", "b": "#5f63d8"}


def ell(x, y, rx, ry, fill, extra=""):
    return f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" fill="{fill}" {extra}/>'


def path(d, fill="none", stroke=None, w=0, extra=""):
    s = f' stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"' if stroke else ""
    return f'<path d="{d}" fill="{fill}"{s} {extra}/>'


def group(content, x=0, y=0, s=1.0, r=0):
    return f'<g transform="translate({x} {y}) rotate({r}) scale({s})">{content}</g>'


def scale(x, y, ang, w, h, fill, edge):
    """Чешуйка: основание в (x, y), кончик смотрит под углом ang (градусы, 0 — вправо)."""
    d = f"M{-w * 0.46:.1f} 0C{-w * 0.6:.1f} {h * 0.62:.1f} {-w * 0.42:.1f} {h:.1f} 0 {h:.1f}C{w * 0.42:.1f} {h:.1f} {w * 0.6:.1f} {h * 0.62:.1f} {w * 0.46:.1f} 0Z"  # noqa: E501
    shine = f"M{-w * 0.26:.1f} {h * 0.58:.1f}Q{-w * 0.24:.1f} {h * 0.78:.1f} {-w * 0.04:.1f} {h * 0.82:.1f}"
    return (
        f'<g transform="translate({x:.1f} {y:.1f}) rotate({ang - 90:.1f})">'
        + path(d, fill, edge, 3.5)
        + path(shine, "none", "#fff", 3.5, 'opacity=".35"')
        + "</g>"
    )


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
        sw = width / n * (1.2 if n > 1 else 1.05)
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
            o.append(ell(x, 12, 20 * big, 17 * big, "#4f46e5", 'opacity=".75"'))
            o.append(ell(x + 10, -19, 11 * big, 12 * big, "#fff") + ell(x - 10, 12, 5.5, 5.5, "#fff"))
    if mood == "oops":
        o.append(path("M-104 -62Q-82 -78 -60 -72M104 -62Q82 -78 60 -72", "none", INK, 8))
    return "".join(o)


def face(mood, e):
    """Мордочка: широкие щёки сходятся в длинный носик — главная примета панголина."""
    o = [
        path(
            "M0 -62C38 -108 142 -92 148 -8C152 54 104 84 68 108C46 124 42 164 0 164C-42 164 -46 124 -68 108C-104 84 -152 54 -148 -8C-142 -92 -38 -108 0 -62Z",  # noqa: E501
            CREAM,
            e,
            3.5,
        )
    ]
    o.append(ell(-100, 46, 25, 16, PINK, 'opacity=".6"') + ell(100, 46, 25, 16, PINK, 'opacity=".6"'))
    o.append(eyes(mood))
    o.append(path("M-24 58Q0 50 24 58M-18 74Q0 68 18 74", "none", CREAM_D, 6))
    o.append(ell(0, 108, 23, 16, INK) + ell(-7, 102, 7, 4, "#fff", 'opacity=".75"'))
    if mood == "oops":
        o.append(ell(0, 142, 8, 10, "#9f1239"))
    elif mood == "sleep":
        o.append(path("M-10 140Q0 147 10 140", "none", INK, 6))
    elif mood in ("happy", "open"):
        o.append(
            path("M-19 132Q0 139 19 132Q15 157 0 157Q-15 157 -19 132Z", "#9f1239", INK, 5) + ell(0, 150, 8, 5, PINK)
        )
    else:
        o.append(path("M-18 134Q-9 146 0 135Q9 146 18 134", "none", INK, 6))
    return "".join(o)


def head(mood="open", baby=False):
    """Голова: капюшон из чешуи, ушки, мордочка."""
    pal, e = (BABY, EDGE["b"]) if baby else (ADULT, EDGE["a"])
    acc = [] if baby else [(2, ACCENTS[0])]
    o = [ell(0, -16, 164, 146, pal[0])]
    o.append(ring(0, -10, 124, 112, 164, 376, 10, 84, 66, pal, e, 0))
    o.append(ring(0, -8, 98, 82, 176, 364, 8, 84, 62, pal, e, 1, acc))
    o.append(ring(0, -8, 60, 44, 200, 340, 5, 76, 60, pal, e, 0))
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
    o.append(ring(450, 700, 142, 158, -40, 82, 7, 76, 76, p, e, 0, [(3, ACCENTS[1])], 0.5))
    o.append(ring(450, 700, 142, 158, 220, 98, 7, 76, 76, p, e, 1, [(4, ACCENTS[2])], 0.5))
    o.append(ring(450, 700, 116, 142, -40, 84, 6, 74, 66, p, e, 2, (), 0.5))
    o.append(ring(450, 700, 116, 142, 220, 96, 6, 74, 66, p, e, 0, (), 0.5))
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


def tail_baby(mood):
    pal = tail(
        [(500, 800), (700, 935), (1030, 900), (885, 545)],
        150,
        66,
        18,
        ADULT,
        EDGE["a"],
        [((5, 1), ACCENTS[0]), ((10, 1), ACCENTS[1]), ((14, 0), ACCENTS[2])],
    )
    b = ring(0, 95, 92, 74, -30, 210, 9, 66, 58, BABY, EDGE["b"], 0, (), 0.3) + ell(
        0, 110, 84, 82, CREAM, f'stroke="{EDGE["b"]}" stroke-width="5"'
    )
    hands = "".join(ell(s * 62, 142, 25, 21, CREAM, f'stroke="{EDGE["b"]}" stroke-width="5"') for s in (-1, 1))
    # малыш сидит на изгибе хвоста
    return pal + group(b + head(mood, True) + hands, 738, 690, 0.52, 5)


def figure(mood, front, baby="happy", back="", tilt=0):
    return (
        ell(560, 926, 390, 24, INK, 'opacity=".10"')
        + tail_baby(baby)
        + back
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
    o.append(
        ring(500, 520, 300, 300, 0, 360, 21, 104, 92, p, e, 0, [(3, ACCENTS[1]), (12, ACCENTS[0]), (17, ACCENTS[2])])
    )
    o.append(ring(500, 520, 252, 252, 8, 368, 18, 104, 96, p, e, 1))
    o.append(ring(500, 520, 200, 200, 0, 360, 15, 98, 98, p, e, 2, [(9, ACCENTS[0])]))
    # хвост обёрнут вокруг мордочки снизу; его начало прячут три чешуйки
    o.append(
        tail(
            [(765, 500), (800, 850), (400, 880), (250, 640)],
            160,
            84,
            15,
            p,
            e,
            [((5, 1), ACCENTS[1]), ((10, 0), ACCENTS[2])],
        )
    )
    o.append(ring(500, 520, 206, 206, -54, 18, 3, 106, 112, p, e, 1))
    o.append(ell(500, 520, 205, 205, EDGE["a"]))
    o.append(group(face(mood, e), 500, 490, 1.2, -6))
    o.append(paw(415, 690, -8) + paw(612, 690, 8))
    return "".join(o)


def svg(title, content, box="0 0 1000 1000"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img"><title>{title}</title>{content}</svg>\n'


POSES = {
    "lin-hello": (
        "Лин машет лапкой",
        figure("open", arm(322, 660, 196, 560, -20) + coin(456, 742, 1.25) + arm(594, 650, 528, 752, -70), tilt=-3),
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
        '<rect width="1000" height="1000" rx="220" fill="#c7d2fe"/>' + group(head("wink"), 500, 500, 2.05),
    ),
}

if __name__ == "__main__":
    for name, (title, content) in POSES.items():
        (OUT / f"{name}.svg").write_text(svg(title, content), encoding="utf-8")
