"""Draw Pixie, the mascot, as pixel-art SVG files in site/assets/.

Pixie's body is a mosaic: 2x2 tiles in sunset colours, the same idea as the
pixelation the app draws over private values.
"""
import random, pathlib

OUT = pathlib.Path(__file__).resolve().parents[2] / "site" / "assets"
N = 24
INK = "#24123F"
TILES_TOP = ["#FF4FA0", "#FF6FB5", "#FF5A8A", "#FF7EC4"]
TILES_MID = ["#FF7A4D", "#FF8A3D", "#FF6B5E", "#FF9A52"]
TILES_LOW = ["#FFC93C", "#FFD95A", "#FFB547", "#FFE27A"]
WING, WING_HI = "#6FD8FF", "#D3F5FF"
BLUSH = "#FF3D7F"
STAR = "#FFE45C"


def body():
    cx, cy, rx, ry = 12, 14, 8.6, 8.1
    inside = set()
    for y in range(N):
        for x in range(N):
            if ((x + .5 - cx) / rx) ** 2 + ((y + .5 - cy) / ry) ** 2 <= 1:
                inside.add((x, y))
    return inside


def sprite(face="open", seed=7):
    rnd = random.Random(seed)
    px = {}
    inside = body()
    # wings first, so the body outline sits on top
    wing = ["..kk", ".kgk", "kgGk", "kgGk", "kgk.", ".k.."]
    for dy, row in enumerate(wing):
        for dx, ch in enumerate(row):
            if ch == ".":
                continue
            col = {"k": INK, "g": WING, "G": WING_HI}[ch]
            px[(0 + dx, 9 + dy)] = col            # left wing
            px[(N - 1 - dx, 9 + dy)] = col        # right wing (mirrored)
    tile_col = {}
    for (x, y) in inside:
        t = (x // 2, y // 2)
        if t not in tile_col:
            band = TILES_TOP if y < 11 else TILES_MID if y < 17 else TILES_LOW
            tile_col[t] = rnd.choice(band)
        px[(x, y)] = tile_col[t]
    for (x, y) in list(inside):
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if (nx, ny) not in inside:
                px[(nx, ny)] = INK
    # face
    for ex in (8, 14):
        if face == "open" or (face == "wink" and ex == 8):
            for y in (12, 13, 14):
                px[(ex, y)] = INK
                px[(ex + 1, y)] = INK
            px[(ex, 12)] = "#FFFFFF"
        else:  # happy closed eye: ^
            px[(ex - 1, 14)] = INK
            px[(ex, 13)] = INK
            px[(ex + 1, 13)] = INK
            px[(ex + 2, 14)] = INK
    for bx in (6, 16):
        px[(bx, 16)] = BLUSH
        px[(bx + 1, 16)] = BLUSH
    for x, y in ((10, 16), (11, 17), (12, 17), (13, 16)):
        px[(x, y)] = INK
    # pixie dust
    for x, y in ((19, 2), (18, 3), (19, 3), (20, 3), (19, 4), (16, 5), (22, 6)):
        px[(x, y)] = STAR
    return px


def svg(px, pad=0, bg=None, radius=0):
    size = N + pad * 2
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" shape-rendering="crispEdges">']
    if bg:
        out.append('<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">'
                   f'<stop offset="0" stop-color="{bg[0]}"/><stop offset="1" stop-color="{bg[1]}"/></linearGradient></defs>')
        out.append(f'<rect width="{size}" height="{size}" rx="{radius}" fill="url(#g)" shape-rendering="geometricPrecision"/>')
    for (x, y), c in sorted(px.items(), key=lambda kv: (kv[0][1], kv[0][0])):
        if 0 <= x < N and 0 <= y < N:
            out.append(f'<rect x="{x + pad}" y="{y + pad}" width="1" height="1" fill="{c}"/>')
    out.append("</svg>")
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "pixie.svg").write_text(svg(sprite("open")))
    (OUT / "pixie-wink.svg").write_text(svg(sprite("wink")))
    (OUT / "pixie-shy.svg").write_text(svg(sprite("closed")))
    (OUT / "pixie-icon.svg").write_text(svg(sprite("open"), pad=4, bg=("#2B1A5E", "#7B2FF7"), radius=7))
    print("wrote", sorted(p.name for p in OUT.glob("pixie*.svg")))
