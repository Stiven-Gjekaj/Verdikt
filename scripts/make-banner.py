#!/usr/bin/env python3
"""Builds the logo, the banner, and the favicon of Verdikt.

Run it from the root of the repository:

    python3 scripts/make-banner.py

It writes three files:

    assets/logo.svg     the mark on a dark tile
    assets/banner.svg   the mark, the name, and the tagline
    web/favicon.svg     the same mark as the logo, for the web page

The mark is a V with a red dot between its arms. The two arms are two mods.
The dot is the conflict that Verdikt finds between them.

The name in the banner is a set of strokes, not text in a font. So the file
needs no font on the machine of the viewer, and each viewer sees the same
name. Only the tagline uses a font, and it uses a monospace font stack.
"""

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The palette of the web page.
AMBER = "#f5b041"
CRITICAL = "#ef5350"
HIGH = "#f5b041"
MEDIUM = "#4fc3f7"
LOW = "#66bb6a"
MUTED = "#9097a3"
PANEL_TOP = "#191d24"
PANEL_BOTTOM = "#0f1115"
EDGE = "#2b313b"

NOTE = "<!-- scripts/make-banner.py writes this file. Change the script. -->"


def num(value):
    """A number with no zeros that the file does not need."""
    return f"{value:.2f}".rstrip("0").rstrip(".")


# ---------------------------------------------------------------- the mark

def mark(prefix):
    """The mark in a box of 256 by 256. It returns the defs and the body.

    The prefix makes each id different, because the banner holds the mark
    and its own gradients in one file.
    """
    defs = f"""
    <linearGradient id="{prefix}tile" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{PANEL_TOP}"/>
      <stop offset="1" stop-color="{PANEL_BOTTOM}"/>
    </linearGradient>
    <linearGradient id="{prefix}arm" gradientUnits="userSpaceOnUse" x1="56" y1="55" x2="200" y2="199">
      <stop offset="0" stop-color="#ffe2a3"/>
      <stop offset="0.5" stop-color="{AMBER}"/>
      <stop offset="1" stop-color="#e8862a"/>
    </linearGradient>
    <radialGradient id="{prefix}halo" gradientUnits="userSpaceOnUse" cx="128" cy="67" r="52">
      <stop offset="0" stop-color="{CRITICAL}" stop-opacity="0.5"/>
      <stop offset="1" stop-color="{CRITICAL}" stop-opacity="0"/>
    </radialGradient>"""
    body = f"""
    <rect x="1.5" y="1.5" width="253" height="253" rx="56" fill="url(#{prefix}tile)" stroke="{EDGE}" stroke-width="3"/>
    <circle cx="128" cy="67" r="52" fill="url(#{prefix}halo)"/>
    <path d="M58 67 L128 189 L198 67" fill="none" stroke="url(#{prefix}arm)" stroke-width="29" stroke-linecap="round" stroke-linejoin="round"/>
    <circle cx="128" cy="67" r="20" fill="{CRITICAL}"/>"""
    return defs, body


def logo(note=NOTE, size=True):
    defs, body = mark("")
    dims = ' width="256" height="256"' if size else ""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"{dims} role="img" aria-label="Verdikt">
  <title>Verdikt</title>
  {note}
  <defs>{defs}
  </defs>
  <g>{body}
  </g>
</svg>
"""


# ---------------------------------------------------------------- the name

# One unit of a letter. The top of a tall letter is 0 and the baseline is 80.
XTOP = 24  # the top of a small letter
BASE = 80
MID = 52  # the middle of a small letter
R = 28  # the radius of a round letter
PEN = 13  # the width of the stroke


def glyph_v(x):
    return [f"M{num(x)} 0 L{num(x + 30)} {BASE} L{num(x + 60)} 0"], 60


def glyph_e(x):
    # The bar, then the bowl from the right end of the bar, across the top,
    # and round to an open end below the bar.
    end_x, end_y = x + R + 21.45, MID + 18
    return [
        f"M{num(x)} {MID} L{num(x + 2 * R)} {MID} "
        f"A{R} {R} 0 1 0 {num(end_x)} {num(end_y)}"
    ], 2 * R


def glyph_r(x):
    return [
        f"M{num(x)} {XTOP} L{num(x)} {BASE}",
        f"M{num(x)} {MID} A{R} {R} 0 0 1 {num(x + R)} {XTOP}",
    ], R


def glyph_d(x):
    right = x + 2 * R
    return [
        f"M{num(right)} {MID} A{R} {R} 0 1 0 {num(x)} {MID} "
        f"A{R} {R} 0 1 0 {num(right)} {MID}",
        f"M{num(right)} 0 L{num(right)} {BASE}",
    ], 2 * R


def glyph_i(x):
    return [f"M{num(x)} {XTOP} L{num(x)} {BASE}"], 0


def glyph_k(x):
    return [
        f"M{num(x)} 0 L{num(x)} {BASE}",
        f"M{num(x + 32)} {XTOP} L{num(x)} 58",
        f"M{num(x + 14.4)} 42.7 L{num(x + 34)} {BASE}",
    ], 34


def glyph_t(x):
    # The stem is 14 units from the left end of the bar.
    stem = x + 14
    return [
        f"M{num(stem)} 6 L{num(stem)} 62 A18 18 0 0 0 {num(stem + 18)} {BASE}",
        f"M{num(x)} {XTOP} L{num(x + 32)} {XTOP}",
    ], 32


# Each letter of the name, and the space after it.
NAME = (
    (glyph_v, 16),
    (glyph_e, 24),
    (glyph_r, 14),
    (glyph_d, 28),
    (glyph_i, 28),
    (glyph_k, 20),
    (glyph_t, 0),
)


def wordmark():
    """The strokes of the name, the place of the dot of the i, the width."""
    paths, x, dot = [], 0, None
    for glyph, space in NAME:
        shapes, width = glyph(x)
        if glyph is glyph_i:
            dot = (x, 3)
        paths.extend(shapes)
        x += width + space
    return paths, dot, x


# -------------------------------------------------------------- the banner

WIDTH, HEIGHT = 1000, 240
SCALE = 1.25  # from the units of a letter to the units of the banner
NAME_X, NAME_Y = 216, 48

# The rows of the report on the right: the color of the severity, the
# length of the path of the file, and the length of the name of the mod.
ROWS = (
    (CRITICAL, 88, 40),
    (HIGH, 66, 50),
    (MEDIUM, 96, 34),
    (LOW, 56, 44),
)


def report(x, y):
    """A small picture of a report: one dot and two bars for each row."""
    out = []
    for index, (color, path_len, mod_len) in enumerate(ROWS):
        cy = y + index * 30
        out.append(
            f'<circle cx="{x + 6}" cy="{cy}" r="9" fill="{color}" opacity="0.18"/>'
        )
        out.append(f'<circle cx="{x + 6}" cy="{cy}" r="5" fill="{color}"/>')
        out.append(
            f'<rect x="{x + 26}" y="{cy - 4}" width="{path_len}" height="8" '
            f'rx="4" fill="#3a4250"/>'
        )
        out.append(
            f'<rect x="{x + 26 + path_len + 10}" y="{cy - 4}" width="{mod_len}" '
            f'height="8" rx="4" fill="{color}" opacity="0.55"/>'
        )
    return "\n    ".join(out)


def banner():
    mark_defs, mark_body = mark("m-")
    paths, dot, name_width = wordmark()
    strokes = "\n      ".join(f'<path d="{d}"/>' for d in paths)
    name_px = name_width * SCALE
    rule_x = NAME_X + name_px + 34
    report_x = rule_x + 34
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}" role="img" aria-label="Verdikt. Know before you load.">
  <title>Verdikt. Know before you load.</title>
  {NOTE}
  <defs>{mark_defs}
    <linearGradient id="panel" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="{PANEL_TOP}"/>
      <stop offset="1" stop-color="{PANEL_BOTTOM}"/>
    </linearGradient>
    <linearGradient id="ink" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="{num(name_width)}" y2="{BASE}">
      <stop offset="0" stop-color="#ffe9b8"/>
      <stop offset="0.45" stop-color="#f9c566"/>
      <stop offset="1" stop-color="{AMBER}"/>
    </linearGradient>
    <radialGradient id="warm" gradientUnits="userSpaceOnUse" cx="120" cy="120" r="420" gradientTransform="translate(0 60) scale(1 0.5)">
      <stop offset="0" stop-color="{AMBER}" stop-opacity="0.16"/>
      <stop offset="1" stop-color="{AMBER}" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="fade" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#fff" stop-opacity="0"/>
      <stop offset="0.55" stop-color="#fff" stop-opacity="0.25"/>
      <stop offset="1" stop-color="#fff" stop-opacity="1"/>
    </linearGradient>
    <pattern id="dots" width="20" height="20" patternUnits="userSpaceOnUse">
      <circle cx="10" cy="10" r="1" fill="#3a4250"/>
    </pattern>
    <mask id="dots-mask">
      <rect width="{WIDTH}" height="{HEIGHT}" fill="url(#fade)"/>
    </mask>
    <clipPath id="frame">
      <rect x="1" y="1" width="{WIDTH - 2}" height="{HEIGHT - 2}" rx="22"/>
    </clipPath>
    <filter id="glow" x="-10%" y="-40%" width="120%" height="180%">
      <feGaussianBlur stdDeviation="7" result="blur"/>
      <feComponentTransfer in="blur" result="soft">
        <feFuncA type="linear" slope="0.4"/>
      </feComponentTransfer>
      <feMerge><feMergeNode in="soft"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
  </defs>
  <rect x="1" y="1" width="{WIDTH - 2}" height="{HEIGHT - 2}" rx="22" fill="url(#panel)" stroke="{EDGE}" stroke-width="2"/>
  <g clip-path="url(#frame)">
    <rect width="{WIDTH}" height="{HEIGHT}" fill="url(#dots)" mask="url(#dots-mask)"/>
    <rect width="{WIDTH}" height="{HEIGHT}" fill="url(#warm)"/>
  </g>
  <g transform="translate(48 56) scale(0.5)">{mark_body}
  </g>
  <g transform="translate({NAME_X} {NAME_Y}) scale({SCALE})" filter="url(#glow)">
    <g fill="none" stroke="url(#ink)" stroke-width="{PEN}" stroke-linecap="round" stroke-linejoin="round">
      {strokes}
    </g>
    <circle cx="{num(dot[0])}" cy="{dot[1]}" r="8.5" fill="{CRITICAL}"/>
  </g>
  <text x="{NAME_X}" y="196" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace" font-size="17" letter-spacing="2.5" fill="{MUTED}">Know before you load.</text>
  <rect x="{num(rule_x)}" y="64" width="2" height="112" rx="1" fill="{EDGE}"/>
  <g>
    {report(round(report_x), 75)}
  </g>
</svg>
"""


def main():
    files = {
        "assets/logo.svg": logo(),
        "assets/banner.svg": banner(),
        "web/favicon.svg": logo(
            note="<!-- scripts/make-banner.py writes this file from the logo. "
            "Change the script. -->",
            size=False,
        ),
    }
    for name, text in files.items():
        path = ROOT / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        print(f"wrote {name}")


if __name__ == "__main__":
    main()
