#!/usr/bin/env python3
"""
Rebuild the two found pictures of RMH Ladder (public/images/rmhladder/) from their ambientCG sources, as the site
scheme's one image recipe asks (docs/superpowers/specs/2026-12-07-ladder-site-scheme.md, "Image treatment").

    python3 scripts/rmhladder-textures.py <dir holding Rock051_1K-JPG_Color.jpg and Paper002_1K-JPG_Color.jpg>

Sources (CC0 1.0, Lennart Demes, https://ambientcg.com): Rock051 and Paper002, the 1K JPG colour maps.

Recipe "spot-colour print": greyscale, levelled, then mapped from oxford-blue black #14243d (shadows) to the sheet
colour #fdf4ec (highlights), the way a markets paper prints a picture in its second ink. No mat, no frame, WebP.
`paper-grain.webp` is the same print on a sheet: a high-pass of the paper fibre applied only as a darkening of the
sheet colour, so on the darkest grain pixel ink, meta text, orange-ink and blue keep their contrast.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

src = Path(sys.argv[1])
out = Path(__file__).resolve().parent.parent / 'public' / 'images' / 'rmhladder'

BLUE_BLACK = np.array([0x14, 0x24, 0x3D], np.float32)
SHEET = np.array([0xFD, 0xF4, 0xEC], np.float32)

# Rock: levelled, then kept in the lower two thirds of the ramp so the sheet-coloured rope and the ink route cases read
# on every part of it. The route line is drawn over it in SVG.
rock = np.asarray(Image.open(src / 'Rock051_1K-JPG_Color.jpg').convert('L'), np.float32) / 255
lo, hi = np.percentile(rock, 2), np.percentile(rock, 98)
g = np.clip((rock - lo) / (hi - lo), 0, 1)
g = 0.12 + 0.50 * g
rgb = BLUE_BLACK[None, None, :] * (1 - g[..., None]) + SHEET[None, None, :] * g[..., None]
Image.fromarray(rgb.clip(0, 255).astype(np.uint8)).save(out / 'rock-strata.webp', quality=38, method=6)

# Paper grain: the fibre detail only, mirrored 2x2 so the 512px tile is seamless, as a darkening of the sheet colour.
crop = Image.open(src / 'Paper002_1K-JPG_Color.jpg').convert('L').crop((100, 100, 356, 356))
a = np.asarray(crop, np.float32)
blur = np.asarray(crop.filter(ImageFilter.GaussianBlur(6)), np.float32)
d = np.clip((a - blur) / 255.0 * 2.2, -0.12, 0.12)
d = -np.abs(d) * (0.05 / 0.12)  # only darker than the sheet, never more than 5 percent
tile = (SHEET[None, None, :] * (1 + d[..., None])).clip(0, 255).astype(np.uint8)
top = np.concatenate([tile, tile[:, ::-1]], 1)
tile = np.concatenate([top, top[::-1]], 0)
Image.fromarray(tile).save(out / 'paper-grain.webp', quality=72, method=6)
print('wrote rock-strata.webp and paper-grain.webp')
