#!/usr/bin/env python3
"""Writes the title screen's "ALWAYS AND FOREVER" banner mesh
(crates/horizon-client-render/src/title_edition/always_and_forever.obj).

Dev tool only (the game reads the .obj). The glyphs are original blocky letters
on a 16-row grid in the shape language of the upstream "RUST EDITION" mesh
(square strokes, notched corners), condensed so 16 letters fit the 512x64
banner. Each filled cell becomes the same layered geometry the upstream mesh
uses: a front face (z = 0) with a highlight band above every downward-facing
edge, a rim / extrusion / edge band under it, extrusion side and top walls with
an edge band at the back, and a back face at z = -WORLD_D.

Run: python3 tools/always_forever_edition.py
"""
import os

VP_X = 262.0
WORLD_H = 45.60
WORLD_D = 15.67
ROW_H = WORLD_H / 16.0  # 2.85
HIGHLIGHT = 1.15
RIM_D = 1.9
EDGE_D = 13.37

COL_W = 2.05  # banner px per glyph column
LETTER_GAP = 5.0  # px between letters of a word
WORD_GAP = 24.0  # px between words
CENTER = 254.0  # banner px the text is centred on (as upstream's 4..504)

# Row 0 is the top. '#' is filled.
GLYPHS = {
    "A": [
        "..########..",
        "..########..",
        "############",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "############",
        "############",
        "############",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
    ],
    "L": ["###......."] * 13 + ["##########"] * 3,
    "W": ["###.......###"] * 6
    + ["###..###..###"] * 7
    + ["#############", "..####.####..", "..####.####.."],
    "Y": ["###.....###"] * 6
    + ["###########", "..#######..", "..#######.."]
    + ["....###...."] * 7,
    "S": [
        "..##########",
        "..##########",
        "############",
        "###.........",
        "###.........",
        "###.........",
        "##########..",
        "..########..",
        "..########..",
        "..##########",
        ".........###",
        ".........###",
        ".........###",
        "############",
        "##########..",
        "##########..",
    ],
    "N": ["###......###"] * 3
    + ["######...###"] * 2
    + ["###.###..###"] * 2
    + ["###..###.###"] * 2
    + ["###...######"] * 2
    + ["###....#####"] * 2
    + ["###......###"] * 3,
    "D": ["##########.."] * 2
    + ["############"]
    + ["###......###"] * 10
    + ["############"]
    + ["##########.."] * 2,
    "F": ["###########"] * 3
    + ["###........"] * 3
    + ["########..."] * 3
    + ["###........"] * 7,
    "O": ["..########.."] * 2
    + ["############"]
    + ["###......###"] * 10
    + ["############"]
    + ["..########.."] * 2,
    "R": ["##########.."] * 2
    + ["############"]
    + ["###......###"] * 3
    + ["############"]
    + ["##########.."] * 2
    + ["############"]
    + ["###......###"] * 6,
    "E": ["###########"] * 3
    + ["###........"] * 3
    + ["########..."] * 3
    + ["###........"] * 4
    + ["###########"] * 3,
    "V": ["###......###"] * 9
    + ["####....####"] * 2
    + [".####..####."] * 2
    + ["..########.."] * 2
    + ["...######..."],
}

TEXT = "ALWAYS AND FOREVER"


def layout():
    words = TEXT.split(" ")
    width = 0.0
    for wi, word in enumerate(words):
        if wi:
            width += WORD_GAP
        for li, ch in enumerate(word):
            if li:
                width += LETTER_GAP
            width += len(GLYPHS[ch][0]) * COL_W
    x = CENTER - width / 2.0
    placed = []
    counts = {}
    for wi, word in enumerate(words):
        if wi:
            x += WORD_GAP
        for li, ch in enumerate(word):
            if li:
                x += LETTER_GAP
            counts[ch] = counts.get(ch, 0) + 1
            placed.append((f"{ch}{counts[ch]}", ch, x))
            x += len(GLYPHS[ch][0]) * COL_W
    return placed, width


class Obj:
    def __init__(self):
        self.verts = []
        self.index = {}
        self.lines = []

    def v(self, p):
        key = tuple(round(c, 4) for c in p)
        if key not in self.index:
            self.verts.append(key)
            self.index[key] = len(self.verts)
        return self.index[key]

    def quad(self, pts, normal):
        # Order the four corners so (p1 - p0) x (p2 - p0) points along `normal`.
        a, b, c = pts[0], pts[1], pts[2]
        u = [b[i] - a[i] for i in range(3)]
        w = [c[i] - a[i] for i in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        if sum(n[i] * normal[i] for i in range(3)) < 0:
            pts = [pts[0], pts[3], pts[2], pts[1]]
        return "f " + " ".join(str(self.v(p)) for p in pts)


def runs(flags):
    """(start, end) index runs of consecutive True."""
    out, start = [], None
    for i, f in enumerate(flags + [False]):
        if f and start is None:
            start = i
        elif not f and start is not None:
            out.append((start, i))
            start = None
    return out


def letter(obj, glyph, x0):
    rows, cols = len(glyph), len(glyph[0])
    assert rows == 16 and all(len(r) == cols for r in glyph), glyph
    filled = lambda r, c: 0 <= r < rows and 0 <= c < cols and glyph[r][c] == "#"
    X = lambda c: x0 + c * COL_W - VP_X
    Y = lambda r: (16 - r) * ROW_H  # top edge of row r (row 0 at the top)
    out = {m: [] for m in ("face", "highlight", "rim", "extrusion", "edge")}
    Z0, ZR, ZE, ZB = 0.0, -RIM_D, -EDGE_D, -WORLD_D
    for r in range(rows):
        top, bot = Y(r), Y(r + 1)
        here = [filled(r, c) for c in range(cols)]
        open_below = [here[c] and not filled(r + 1, c) for c in range(cols)]
        open_above = [here[c] and not filled(r - 1, c) for c in range(cols)]
        closed_below = [here[c] and not open_below[c] for c in range(cols)]
        # Front face: full height where the cell below is filled, else a highlight band
        # along the downward-facing edge and face above it.
        for a, b in runs(closed_below):
            out["face"].append(obj.quad([(X(a), bot, Z0), (X(b), bot, Z0), (X(b), top, Z0), (X(a), top, Z0)], (0, 0, 1)))
        for a, b in runs(open_below):
            hb = bot + HIGHLIGHT
            out["face"].append(obj.quad([(X(a), hb, Z0), (X(b), hb, Z0), (X(b), top, Z0), (X(a), top, Z0)], (0, 0, 1)))
            out["highlight"].append(obj.quad([(X(a), bot, Z0), (X(b), bot, Z0), (X(b), hb, Z0), (X(a), hb, Z0)], (0, 0, 1)))
            # The underside: rim, extrusion, then the back edge band.
            for m, z1, z2 in (("rim", Z0, ZR), ("extrusion", ZR, ZE), ("edge", ZE, ZB)):
                out[m].append(obj.quad([(X(a), bot, z2), (X(b), bot, z2), (X(b), bot, z1), (X(a), bot, z1)], (0, -1, 0)))
        for a, b in runs(open_above):
            out["extrusion"].append(obj.quad([(X(a), top, Z0), (X(b), top, Z0), (X(b), top, ZB), (X(a), top, ZB)], (0, 1, 0)))
        for a, b in runs(here):
            out["extrusion"].append(obj.quad([(X(a), bot, ZB), (X(b), bot, ZB), (X(b), top, ZB), (X(a), top, ZB)], (0, 0, -1)))
    # Side walls, merged down each column boundary.
    for c in range(cols + 1):
        for side, normal in ((-1, (-1, 0, 0)), (1, (1, 0, 0))):
            # side -1: wall on the left of cell c (cell c filled, c-1 empty);
            # side +1: wall on the right of cell c-1 (c-1 filled, c empty).
            owner = c if side == -1 else c - 1
            other = c - 1 if side == -1 else c
            flags = [filled(r, owner) and not filled(r, other) for r in range(rows)]
            for a, b in runs(flags):
                top, bot = Y(a), Y(b)
                x = X(c)
                for m, z1, z2 in (("extrusion", Z0, ZE), ("edge", ZE, ZB)):
                    out[m].append(obj.quad([(x, bot, z1), (x, top, z1), (x, top, z2), (x, bot, z2)], normal))
    return out


def main():
    placed, width = layout()
    obj = Obj()
    body = []
    for name, ch, x0 in placed:
        body.append(f"o {name}")
        faces = letter(obj, GLYPHS[ch], x0)
        for m in ("face", "highlight", "rim", "extrusion", "edge"):
            body.append(f"usemtl {m}")
            body.extend(faces[m])
    head = [
        "# Clean-room 3D ALWAYS AND FOREVER geometry (original; tools/always_forever_edition.py)",
        "# World units = baseline px relative to VP_X=262, baseline y=42, Z=0 front.",
    ]
    verts = ["v %.4f %.4f %.4f" % v for v in obj.verts]
    path = os.path.join(
        os.path.dirname(os.path.abspath(__file__)),
        "../crates/horizon-client-render/src/title_edition/always_and_forever.obj",
    )
    with open(path, "w") as f:
        f.write("\n".join(head + verts + body) + "\n")
    quads = sum(1 for l in body if l.startswith("f "))
    print(f"{path}: {len(obj.verts)} vertices, {quads} quads, text {width:.1f} px wide from x={placed[0][2]:.1f}")


if __name__ == "__main__":
    main()
