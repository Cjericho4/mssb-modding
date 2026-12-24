#!/usr/bin/env python3
"""Draws the program's icon: a cut-out shirt with its stitches. Writes icon.ico and icon.png beside this file. Needs Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw

S = 4096
im = Image.new("RGBA", (S, S))
d = ImageDraw.Draw(im)
at = lambda *p: [(x * S / 100, y * S / 100) for x, y in p]


def neck(x0, x1, y, dip, n=24):
    return [(x0 + (x1 - x0) * i / n, y + dip * 4 * (i / n) * (1 - i / n)) for i in range(n + 1)]


d.rounded_rectangle(at((4, 4), (96, 96)), S * .2, fill="#1a212c")
shirt = [*neck(35, 65, 20, 8), (87, 33), (79, 53), (69, 48), (69, 82), (31, 82), (31, 48), (21, 53), (13, 33)]
d.polygon(at(*shirt), fill="#ffffff")
seam = [*neck(37, 63, 24, 7.5), (82, 35), (77, 47.5), (65.5, 42), (65.5, 78.5), (34.5, 78.5), (34.5, 42), (23, 47.5), (18, 35)]
seam.append(seam[0])
# Dashes of even length along the seam
left, on, dash = 0.0, True, [seam[0]]
for (x0, y0), (x1, y1) in zip(seam, seam[1:]):
    length = ((x1 - x0) ** 2 + (y1 - y0) ** 2) ** .5
    pos = 0.0
    while length - pos > 1e-6:
        step = min((4.6 if on else 3.0) - left, length - pos)
        pos += step
        left += step
        here = (x0 + (x1 - x0) * pos / length, y0 + (y1 - y0) * pos / length)
        if on:
            dash.append(here)
        if left >= (4.6 if on else 3.0) - 1e-6:
            if on:
                d.line(at(*dash), fill="#1f73b0", width=int(S * .022), joint="curve")
            left, on, dash = 0.0, not on, [here]
here = Path(__file__).parent
im.resize((1024, 1024), Image.LANCZOS).save(here / "icon.png", optimize=True)
im.resize((256, 256), Image.LANCZOS).save(here / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
