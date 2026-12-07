#!/usr/bin/env bash
# Deeplink Garamond: the upstream EB Garamond (OFL 1.1, Georg Duffner and Octavio Pardo) with the OpenType features the
# vendored Fontsource build strips (smcp, c2sc, onum, lnum), cut to Latin, as two variable WOFF2 files.
#
#   bash scripts/fonts/subset-deeplink-garamond.sh [dir-holding-the-two-upstream-ttf-files]
#
# Without an argument the two TTFs and OFL.txt are fetched from google/fonts (ofl/ebgaramond) into a temp directory.
# Needs fontTools with brotli (pyftsubset). Output: app/fonts/vendor/upstream/deeplink-garamond/ (files, the two
# Fontsource-shaped stylesheets the generator reads, OFL.txt and VERSION).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/app/fonts/vendor/upstream/deeplink-garamond"
SRC="${1:-}"
BASE="https://raw.githubusercontent.com/google/fonts/main/ofl/ebgaramond"
if [ -z "$SRC" ]; then
  SRC="$(mktemp -d)"
  curl -fsS -o "$SRC/EBGaramond[wght].ttf" "$BASE/EBGaramond%5Bwght%5D.ttf"
  curl -fsS -o "$SRC/EBGaramond-Italic[wght].ttf" "$BASE/EBGaramond-Italic%5Bwght%5D.ttf"
  curl -fsS -o "$SRC/OFL.txt" "$BASE/OFL.txt"
fi
mkdir -p "$OUT/files"
LATIN='U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+2074,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD'
FEATURES='liga,rlig,locl,kern,mark,mkmk,frac,numr,dnom,pnum,tnum,smcp,c2sc,onum,lnum'
subset() { # in out
  pyftsubset "$1" --output-file="$2" --flavor=woff2 --unicodes="$LATIN" --layout-features="$FEATURES" \
    --no-hinting --desubroutinize --drop-tables+=DSIG
}
subset "$SRC/EBGaramond[wght].ttf" "$OUT/files/deeplink-garamond-latin-wght-normal.woff2"
subset "$SRC/EBGaramond-Italic[wght].ttf" "$OUT/files/deeplink-garamond-latin-wght-italic.woff2"
cp "$SRC/OFL.txt" "$OUT/OFL.txt"
face() { # style file
  cat <<CSS
/* deeplink-garamond-latin-wght-$1 */
@font-face {
  font-family: 'Deeplink Garamond';
  font-style: $1;
  font-display: swap;
  font-weight: 400 800;
  src: url(./files/deeplink-garamond-latin-wght-$1.woff2) format('woff2-variations');
  unicode-range: $LATIN;
}
CSS
}
face normal > "$OUT/wght.css"
face italic > "$OUT/wght-italic.css"
SUM1="$(sha256sum "$SRC/EBGaramond[wght].ttf" | cut -d' ' -f1)"
SUM2="$(sha256sum "$SRC/EBGaramond-Italic[wght].ttf" | cut -d' ' -f1)"
cat > "$OUT/VERSION" <<EOF
upstream/deeplink-garamond: google/fonts ofl/ebgaramond (EB Garamond v1.003), fetched 2026-12-07 from the main branch.
EBGaramond[wght].ttf sha256 $SUM1
EBGaramond-Italic[wght].ttf sha256 $SUM2
Subset: Latin, features $FEATURES, no hinting. Renamed Deeplink Garamond in the stylesheet only (no Reserved Font Name).
EOF
echo "wrote $OUT"
