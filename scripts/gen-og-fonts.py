#!/usr/bin/env python3
"""
Builds the static Geist / Geist Mono TTFs that the satori image generators load
(lib/og/shared.server.ts, lib/discord-activity-image.tsx, scripts/gen-pwa-icons.tsx),
and DM Sans 400/500/600 for the RMH Med Schools cards (lib/og/med-card.server.tsx),
which keep that app's own face.

satori reads TTF / OTF / WOFF only, and @fontsource-variable ships WOFF2 variable
files, so this decodes the installed package's latin subset and pins one static
instance per weight. The output is committed to public/fonts/og/ so OG rendering
has no network dependency and no build-time step.

IM Fell English 400 roman and italic, for the RMH Deeplink cards (lib/og/deeplink-card.server.tsx), are the
Fontsource WOFF2 files re-wrapped as TTF with no change to the outlines or the name (OFL Reserved Font Name).

Run (needs `pip install fonttools brotli`):  python3 scripts/gen-og-fonts.py
"""
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = Path(__file__).resolve().parent.parent
PKG = ROOT / "node_modules" / "@fontsource-variable"
OUT = ROOT / "public" / "fonts" / "og"

JOBS = [
    ("geist", "Geist", [400, 500, 600, 700, 800]),
    ("geist-mono", "GeistMono", [400, 700]),
    ("dm-sans", "DMSans", [400, 500, 600]),
]

OUT.mkdir(parents=True, exist_ok=True)
for pkg, stem, weights in JOBS:
    src = PKG / pkg / "files" / f"{pkg}-latin-wght-normal.woff2"
    for w in weights:
        font = TTFont(src)
        font.flavor = None
        inst = instantiateVariableFont(font, {"wght": w}, inplace=False)
        dest = OUT / f"{stem}-{w}.ttf"
        inst.save(dest)
        print(dest.relative_to(ROOT), dest.stat().st_size)

# IM Fell English: decode only, never subset or rename.
FELL = ROOT / "app" / "fonts" / "vendor" / "@fontsource" / "im-fell-english" / "files"
for style, dest_name in (("normal", "ImFellEnglish-400.ttf"), ("italic", "ImFellEnglish-400-italic.ttf")):
    font = TTFont(FELL / f"im-fell-english-latin-400-{style}.woff2")
    font.flavor = None
    dest = OUT / dest_name
    font.save(dest)
    print(dest.relative_to(ROOT), dest.stat().st_size)
