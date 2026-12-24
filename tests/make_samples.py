#!/usr/bin/env python3
"""Writes the sample files for the tests and for the picture in the README:

    make_samples.py <directory>

The board is made up here; it is not a real product.
"""
import math
import sys
from pathlib import Path

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
W, H = 62.0, 40.0


class Layer:
    """A Gerber file, in millimeters with six decimals."""

    def __init__(self, function, negative=False):
        self.function, self.apertures, self.body, self.macros = function, {}, [], []
        self.plot(function)

    def plot(self, _):
        self.current = None

    def use(self, shape):
        code = self.apertures.setdefault(shape, 10 + len(self.apertures))
        if code != self.current:
            self.body.append(f"D{code}*")
            self.current = code

    @staticmethod
    def xy(x, y, names="XY"):
        return f"{names[0]}{round(x * 1e6)}{names[1]}{round(y * 1e6)}"

    def flash(self, shape, x, y):
        self.use(shape)
        self.body.append(self.xy(x, y) + "D03*")

    def line(self, width, *points):
        self.use(f"C,{width:g}")
        self.body.append("G01*")
        for i, p in enumerate(points):
            self.body.append(self.xy(*p) + ("D02*" if i == 0 else "D01*"))

    def circle(self, width, x, y, r):
        self.use(f"C,{width:g}")
        self.body += ["G75*", self.xy(x + r, y) + "D02*", "G03*", self.xy(x + r, y) + self.xy(-r, 0, "IJ") + "D01*", "G01*"]

    def region(self, points):
        self.body += ["G36*", "G01*"]
        for i, p in enumerate(points + points[:1]):
            self.body.append(self.xy(*p) + ("D02*" if i == 0 else "D01*"))
        self.body.append("G37*")

    def polarity(self, p):
        self.body.append(f"%LP{p}*%")

    def text(self):
        head = ["G04 Sample of PCB Layer Quick Look*", f"%TF.FileFunction,{self.function}*%", "%FSLAX46Y46*%", "%MOMM*%"]
        head += self.macros + [f"%ADD{n}{shape}*%" for shape, n in self.apertures.items()]
        return "\n".join(head + ["%LPD*%", "G01*"] + self.body + ["M02*"]) + "\n"

    def save(self, name):
        (out / name).write_text(self.text())


ROUNDED = ("%AMRounded*0 width, height, corner radius*$4=$1/2-$3*$5=$2/2-$3*21,1,$1,$2-2x$3,0,0,0*21,1,$1-2x$3,$2,0,0,0*"
           "1,1,2x$3,$4,$5*1,1,2x$3,-$4,$5*1,1,2x$3,$4,-$5*1,1,2x$3,-$4,-$5*%")
THERMAL = "%AMRelief*7,0,0,$1,$2,$3,45*%"


def rounded(w, h, r=0.12):
    return f"Rounded,{w:g}X{h:g}X{r:g}"


# Pads of parts: (x, y, w, h)
CHIP = (31.0, 21.0)
pads = []
for i in range(11):
    d = (i - 5) * 0.8
    pads += [(CHIP[0] + d, CHIP[1] - 6.2, 0.45, 1.6), (CHIP[0] + d, CHIP[1] + 6.2, 0.45, 1.6),
             (CHIP[0] - 6.2, CHIP[1] + d, 1.6, 0.45), (CHIP[0] + 6.2, CHIP[1] + d, 1.6, 0.45)]
small = [(22.0, 31.6, "R1"), (22.0, 29.1, "R2"), (22.0, 11.2, "C1"), (22.0, 8.7, "C2"), (40.0, 31.6, "R3"), (40.0, 29.1, "R4"), (40.0, 11.2, "C3"), (40.0, 8.7, "C4")]
for x, y, _ in small:
    pads += [(x - 0.95, y, 1.0, 1.3), (x + 0.95, y, 1.0, 1.3)]
header = [(8.0, 10.0 + i * 2.54) for i in range(9)] + [(54.0, 10.0 + i * 2.54) for i in range(9)]
corners = [(3.5, 3.5), (W - 3.5, 3.5), (W - 3.5, H - 3.5), (3.5, H - 3.5)]
usb = [(28.4 + i * 1.3, 4.6) for i in range(5)]
pads += [(x, y, 0.6, 1.8) for x, y in usb]

# Tracks: from the headers to the chip, with corners of 45 degrees
tracks, vias = [], []
for i in range(9):
    y, d = 10.0 + i * 2.54, (i - 4) * 0.8
    target = CHIP[1] + d
    bend = 13.0 + abs(i - 4) * 0.75
    dy = target - y
    tracks.append([(8.0, y), (bend, y), (bend + abs(dy), target), (CHIP[0] - 6.2, target)])
    tracks.append([(54.0, y), (W - bend, y), (W - bend - abs(dy), target), (CHIP[0] + 6.2, target)])
for i in range(5):
    x = CHIP[0] + (i - 2) * 0.8
    tracks.append([(usb[i][0], 5.4), (usb[i][0], 7.0 + abs(i - 2) * 0.3), (x, 7.6 + abs(i - 2) * 0.3 + abs(usb[i][0] - x)), (x, CHIP[1] - 6.2)])
for i in range(11):
    x = CHIP[0] + (i - 5) * 0.8
    if i % 2 == 0:
        vias.append((x, 30.6))
        tracks.append([(x, CHIP[1] + 6.2), (x, 30.6)])
    else:
        vias.append((x, 32.4))
        tracks.append([(x, CHIP[1] + 6.2), (x, 32.4)])
extra_vias = [(12.5 + i * 3.7, 36.0) for i in range(11)] + [(24.0 + i * 3.5, 21.0 + j * 3.0) for i in (1.2, 2.0, 2.8) for j in (-1, 0, 1)]


def copper(function, top):
    f = Layer(function)
    f.macros = [ROUNDED, THERMAL]
    board = [(1.2, 1.2), (W - 1.2, 1.2), (W - 1.2, H - 1.2), (1.2, H - 1.2)]
    f.region(board)  # a ground plane, then the gaps around everything else
    f.polarity("C")
    for x, y in corners:
        f.flash("C,6.4", x, y)
    for x, y in header:
        f.flash("C,2.3", x, y)
    for x, y in vias:
        f.flash("C,1.1", x, y)
    if top:
        for x, y, w, h in pads:
            f.flash(rounded(w + 0.4, h + 0.4, 0.2), x, y)
        for t in tracks:
            f.line(0.65, *t)
    else:
        for i, (x, y) in enumerate(vias):
            f.line(0.65, (x, y), (x, 24.0 - i * 1.1), (50.2 if i % 2 else 11.8, 24.0 - i * 1.1))
    f.polarity("D")
    for x, y in header:
        f.flash("R,1.7X1.7" if (x, y) in (header[0], header[9]) else "C,1.7", x, y)
    f.flash("Relief,2.3X1.7X0.4", *header[4])
    for x, y in vias + extra_vias:
        f.flash("C,0.6X0.3", x, y)
    if top:
        for x, y, w, h in pads:
            f.flash(rounded(w, h), x, y)
        for t in tracks:
            f.line(0.25, *t)
    else:
        for i, (x, y) in enumerate(vias):
            f.line(0.25, (x, y), (x, 24.0 - i * 1.1), (50.2 if i % 2 else 11.8, 24.0 - i * 1.1))
    return f


copper("Copper,L1,Top", True).save("board-F_Cu.gbr")
copper("Copper,L4,Bot", False).save("board-B_Cu.gbr")

plane = Layer("Copper,L2,Inr")
plane.region([(1, 1), (W - 1, 1), (W - 1, H - 1), (1, H - 1)])
plane.polarity("C")
for x, y in header + vias:
    plane.flash("C,1.9", x, y)
for x, y in corners:
    plane.flash("C,5", x, y)
plane.line(0.5, (20, 1), (20, 14), (43, 14), (43, 1))
plane.save("board-In1_Cu.g2")

for name, function, grow in (("board-F_Mask.gts", "Soldermask,Top", 0.1), ("board-F_Paste.gtp", "Paste,Top", -0.05)):
    f = Layer(function)
    f.macros = [ROUNDED]
    for x, y, w, h in pads:
        f.flash(rounded(w + grow, h + grow), x, y)
    if grow > 0:
        for x, y in header:
            f.flash(f"C,{1.7 + grow:g}", x, y)
        for x, y in corners:
            f.flash("C,6", x, y)
    f.save(name)

# Letters as lines on a grid of 4 by 6
LETTERS = {
    "A": "00 04 26 44 40|03 43", "B": "00 06 36 45 44 33 42 41 30 00|03 33", "C": "45 36 16 05 01 10 30 41", "D": "00 06 26 44 42 20 00",
    "E": "40 00 06 46|03 33", "G": "45 36 16 05 01 10 30 41 43 23", "I": "20 26", "K": "00 06|46 03 40", "L": "06 00 40", "N": "00 06 40 46",
    "O": "01 05 16 36 45 41 30 10 01", "P": "00 06 36 45 44 33 03", "Q": "01 05 16 36 45 41 30 10 01|22 40", "R": "00 06 36 45 44 33 03|23 40",
    "S": "45 36 16 05 04 13 33 42 41 30 10 01", "T": "20 26|06 46", "U": "06 01 10 30 41 46", "V": "06 20 46", "W": "06 10 24 30 46",
    "Y": "06 23 46|23 20", "1": "14 26 20|10 30", "2": "05 16 36 45 44 00 40", "3": "05 16 36 45 44 33 42 41 30 10 01|13 33", "4": "30 36 02 42", " ": "",
}


def write(layer, text, x, y, size, width):
    for c in text:
        for stroke in filter(None, LETTERS[c].split("|")):
            layer.line(width, *[(x + int(p[0]) * size / 6, y + int(p[1]) * size / 6) for p in stroke.split()])
        x += size * 5.6 / 6


silk = Layer("Legend,Top")
for x, y, name in small:
    write(silk, name, x + (-4.0 if x < 30 else 2.0), y - 0.6, 1.2, 0.18)
    for s in (-1, 1):
        silk.line(0.15, (x - 0.3, y + s * 0.85), (x + 0.3, y + s * 0.85))
a = 5.0
silk.line(0.2, *[(CHIP[0] + dx * a, CHIP[1] + dy * a) for dx, dy in ((-1, -0.85), (-0.85, -1), (1, -1), (1, 1), (-1, 1), (-1, -0.85))])
silk.circle(0.3, CHIP[0] - 3.9, CHIP[1] - 3.9, 0.5)
write(silk, "PCB", CHIP[0] - 2.0, CHIP[1] + 0.6, 1.5, 0.2)
write(silk, "LAYER", CHIP[0] - 3.4, CHIP[1] - 2.0, 1.5, 0.2)
for x in (8.0, 54.0):
    silk.line(0.2, (x - 1.4, 8.6), (x + 1.4, 8.6), (x + 1.4, 31.8), (x - 1.4, 31.8), (x - 1.4, 8.6))
silk.line(0.2, (26, 1), (26, 6.4))
silk.line(0.2, (36, 1), (36, 6.4))
for x, y in corners:
    silk.circle(0.2, x, y, 3.1)
silk.save("board-F_Silkscreen.gto")

outline = Layer("Profile,NP")
r = 3.0
outline.line(0.1, (r, 0), (W - r, 0))
for start, end, center, line in (((W - r, 0), (W, r), (0, r), (W, H - r)), ((W, H - r), (W - r, H), (-r, 0), (r, H)),
                                 ((r, H), (0, H - r), (0, -r), (0, r)), ((0, r), (r, 0), (r, 0), None)):
    outline.body += ["G75*G03*", Layer.xy(*end) + Layer.xy(*center, "IJ") + "D01*", "G01*"]
    if line:
        outline.body.append(Layer.xy(*line) + "D01*")
outline.save("board-Edge_Cuts.gm1")


def drill(name, function, tools, tail=()):
    lines = ["M48", f"; #@! TF.FileFunction,{function}", "; FORMAT={-:-/ absolute / metric / decimal}", "FMAT,2", "METRIC"]
    lines += [f"T{i}C{d:.3f}" for i, (d, _) in enumerate(tools, 1)] + ["%", "G90", "G05"]
    for i, (_, holes) in enumerate(tools, 1):
        lines.append(f"T{i}")
        lines += [f"X{h[0]:.3f}Y{h[1]:.3f}" + (f"G85X{h[2]:.3f}Y{h[3]:.3f}" if len(h) == 4 else "") for h in holes]
    (out / name).write_text("\n".join(lines + ["T0", "M30"]) + "\n")


drill("board-PTH.drl", "Plated,1,4,PTH", [(0.3, vias + extra_vias), (0.7, [(26.6, 3.2, 26.6, 4.4), (35.4, 3.2, 35.4, 4.4)]), (1.0, header)])
drill("board-NPTH.drl", "NonPlated,1,4,NPTH", [(3.2, corners), (1.5, [(12.0, 5.0, 20.0, 5.0)])])

# Many features in one file, to compare with another program
mix = Layer("Other,Test")
mix.macros = [ROUNDED, THERMAL, "%AMDonut*1,1,$1,0,0*1,0,$2,0,0*21,1,$2,0.2,0,0,30*%", "%AMStar*4,1,5,0,2,0.5,0.5,2,0,0,-1.5,-2,-0.5,0,2,$1*5,1,5,3,0,1,10*%"]
for i, shape in enumerate(["C,2", "C,2X0.8", "R,3X1.5", "R,3X1.5X0.6", "O,3X1.2", "O,1.2X3X0.5", "P,2.4X5X20", "P,2.4X8X0X0.8", rounded(3, 2, 0.5),
                           "Relief,3X2X0.4", "Donut,3X2", "Star,0", "Star,45"]):
    mix.flash(shape, 3 + (i % 5) * 6, 3 + (i // 5) * 6)
mix.line(0.8, (2, 20), (10, 24), (18, 20))
mix.body += ["G75*", Layer.xy(20, 20) + "D02*", "G02*", Layer.xy(26, 20) + Layer.xy(3, 0, "IJ") + "D01*", "G03*", Layer.xy(26, 24) + Layer.xy(0, 2, "IJ") + "D01*", "G01*"]
mix.body += ["G36*", Layer.xy(2, 27) + "D02*", Layer.xy(12, 27) + "D01*", "G03*", Layer.xy(12, 33) + Layer.xy(0, 3, "IJ") + "D01*", "G01*", Layer.xy(2, 33) + "D01*",
             Layer.xy(2, 27) + "D01*", "G37*"]
mix.polarity("C")
mix.flash("C,2", 6, 30)
mix.line(0.8, (8, 26), (14, 34))
mix.polarity("D")
mix.flash("R,3X1.5", 11, 30)
mix.body.append("%SRX3Y2I4J3*%")
mix.flash("O,3X1.2", 19, 28)
mix.body.append("%SR*%")
mix.body += ["%LR30*%", "%LMX*%"]
mix.flash("Star,45", 27, 16)
mix.body += ["%LMN*%", "%LR0*%"]
mix.save("mix.gbr")

# Things that are not what they seem
(out / "map.gml").write_text('<?xml version="1.0"?>\n<gml:FeatureCollection xmlns:gml="http://www.opengis.net/gml"/>\n')
(out / "letter.gbr").write_text("Dear reader,\nthis is not a circuit board.\n")
(out / "old.drl").write_text("%\nT1C0.8\nX2500Y2500\nX12500Y2500\nX12500Y7500\nM30\n")
(out / "damaged.gtl").write_text(copper("Copper,L1,Top", True).text()[:9000])
