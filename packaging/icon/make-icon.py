#!/usr/bin/env python3
"""Writes AppIcon.svg, and AppIcon-small.svg for the images of 16 and 32 pixels.

scripts/make-icon.sh runs this and makes the other icon files from them.
"""
import math
from pathlib import Path

YELLOW = "#ffd23c"


def tile():
    """A superellipse with exponent 5."""
    def axis(value):
        return 512 + 412 * math.copysign(abs(value) ** 0.4, value)
    angles = [2 * math.pi * i / 200 for i in range(200)]
    return "M" + "L".join(f"{axis(math.cos(t)):.2f},{axis(math.sin(t)):.2f}" for t in angles) + "Z"


def circle(x, y, r):
    return f"M{x - r},{y}a{r},{r} 0 1 0 {2 * r},0a{r},{r} 0 1 0 {-2 * r},0Z"


def board(x, y, size, corner, holes):
    """A square with round corners and holes in it."""
    side = size - 2 * corner
    outline = (f"M{x + corner},{y}h{side}a{corner},{corner} 0 0 1 {corner},{corner}v{side}"
               f"a{corner},{corner} 0 0 1 {-corner},{corner}h{-side}a{corner},{corner} 0 0 1 {-corner},{-corner}"
               f"v{-side}a{corner},{corner} 0 0 1 {corner},{-corner}Z")
    return outline + "".join(circle(*hole) for hole in holes)


def icon(small):
    if small:
        x, y, size, back, corner = 256, 320, 512, 64, 52
        pad, hole, stroke = 88, 38, 66
        traces = [[(384, 704), (384, 588), (524, 448), (640, 448)]]
        chip = []
    else:
        x, y, size, back, corner = 232, 296, 496, 64, 48
        pad, hole, stroke = 56, 25, 32
        traces = [[(318, 706), (318, 548), (484, 382), (642, 382)],
                  [(480, 706), (480, 632), (568, 544), (642, 544)]]
        chip = [(318, 382), (642, 706)]
    ends = [p for t in traces for p in (t[0], t[-1])] + chip
    front = board(x, y, size, corner, [(a, b, hole) for a, b in ends])
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">',
        "<defs>",
        f'<path id="tile" d="{tile()}"/>',
        '<clipPath id="in-tile"><use href="#tile"/></clipPath>',
        f'<clipPath id="in-board"><path d="{front}" clip-rule="evenodd"/></clipPath>',
        '<linearGradient id="copper" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff9a4d"/><stop offset="1" stop-color="#b8410c"/></linearGradient>',
        '<linearGradient id="paper" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ffe3cf"/></linearGradient>',
        '<linearGradient id="shine" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient>',
        '<filter id="blur-12" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="12"/></filter>',
        "</defs>",
        '<use href="#tile" y="12" fill="#000" fill-opacity=".28" filter="url(#blur-12)"/>',
        '<use href="#tile" fill="url(#copper)"/>',
        '<g clip-path="url(#in-tile)">',
    ]
    # The layers below, each a little further back
    behind = [1] if small else [2, 1]
    for i in behind:
        shift = back * i * (1.0 if small else 0.75)
        parts.append(f'<path d="{board(x + shift, y - shift, size, corner, [])}" fill="{"#ffc79c" if i == 1 else "#f7a468"}"'
                     ' stroke="#a83a0a" stroke-opacity=".35" stroke-width="8"/>')
    parts.append(f'<path d="{board(x, y, size, corner, [])}" fill="#8a2f08"/>')
    parts.append('<g clip-path="url(#in-board)">')
    parts.append(f'<path d="{board(x, y, size, corner, [])}" fill="url(#paper)"/>')
    copper = "#e0671c"
    for t in traces:
        d = "M" + "L".join(f"{a},{b}" for a, b in t)
        parts.append(f'<path d="{d}" fill="none" stroke="{copper}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/>')
    for a, b in ends:
        parts.append(f'<circle cx="{a}" cy="{b}" r="{pad}" fill="{YELLOW if not small else copper}"/>')
        if not small:
            parts.append(f'<circle cx="{a}" cy="{b}" r="{pad - 3}" fill="none" stroke="#e8a41c" stroke-width="6"/>')
    parts += ["</g>", "</g>", '<use href="#tile" fill="none" stroke="url(#shine)" stroke-width="4"/>', "</svg>"]
    return "\n".join(parts) + "\n"


folder = Path(__file__).parent
(folder / "AppIcon.svg").write_text(icon(small=False))
(folder / "AppIcon-small.svg").write_text(icon(small=True))
