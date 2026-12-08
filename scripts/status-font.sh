#!/usr/bin/env bash
# Rebuilds go-services/internal/status/assets/rcb-latin.woff2 from the
# Fontsource package @fontsource-variable/radio-canada-big 5.3.1 (OFL-1.1).
# Subset: Basic Latin, Latin-1 punctuation, en/em dash, curly quotes, ellipsis,
# U+2212, with tnum/pnum/kern/liga/ccmp/locl kept. Needs pyftsubset (fonttools, brotli).
set -euo pipefail
src="${1:?usage: status-font.sh path/to/radio-canada-big-latin-wght-normal.woff2}"
out="$(dirname "$0")/../go-services/internal/status/assets/rcb-latin.woff2"
pyftsubset "$src" \
  --unicodes="U+0020-007E,U+00A0,U+00B7,U+00D7,U+2013,U+2014,U+2018,U+2019,U+201C,U+201D,U+2026,U+2212,U+2022" \
  --layout-features="tnum,pnum,kern,liga,ccmp,locl,lnum" \
  --flavor=woff2 --output-file="$out"
ls -l "$out"
