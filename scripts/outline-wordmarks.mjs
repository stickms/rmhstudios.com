/* eslint-disable no-console -- a command-line tool: its output is the interface */
/**
 * `node scripts/outline-wordmarks.mjs`: draw the wordmarks the two hubs (/ventures, /services) show each brand's name in.
 *
 * Each wordmark is drawn once, here, as an outlined SVG path from the face of that brand's own site (the copies vendored
 * under `app/fonts/vendor/`): a static instance at the brand's weight and width, the name shaped with the face's own
 * kerning (and Deeplink's real small capitals), the glyph outlines placed and flattened into one path. The hubs then load
 * no font of their own: a wordmark is a logo, not a family set on the page, so the unit stays inside design.md section 3's
 * three families (DM Sans and DM Mono, the site's). The plain name stays in the page as text beside each drawing.
 *
 * The outlines are modified artwork from OFL-1.1 fonts, so the licence text of each source is copied beside the output
 * (`components/hubs/wordmarks/OFL.txt`) and every source has a row in `components/hubs/wordmarks/CREDITS.md`.
 *
 * Needs python3 with fontTools and brotli. Output (`components/hubs/wordmarks/outlines.gen.ts`) is committed; run it
 * again only when a name or a face changes.
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const VENDOR = 'app/fonts/vendor';
const OUT = 'components/hubs/wordmarks';

/** The faces, by key: the vendored file, axis values for a variable source, the family as credited. */
const FACES = {
  capital: { file: '@fontsource-variable/mona-sans/files/mona-sans-latin-wdth-normal.woff2', axes: { wght: 640, wdth: 114 }, family: 'Mona Sans', pkg: '@fontsource-variable/mona-sans', weight: '640, width 114', author: 'GitHub (Mona Sans Project Authors)', note: 'Reserved Font Name "Mona"' },
  adaptive: { file: '@fontsource-variable/fraunces/files/fraunces-latin-opsz-italic.woff2', axes: { wght: 600, opsz: 72 }, family: 'Fraunces Italic', pkg: '@fontsource-variable/fraunces', weight: '600 italic, optical size 72', author: 'Undercase Type (Phaedra Charles, Flavia Zimbardi)' },
  datacenter: { file: '@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2', family: 'IBM Plex Mono', pkg: '@fontsource/ibm-plex-mono', weight: '600', author: 'IBM Corp. (Mike Abbink, Bold Monday)' },
  deeplink: { file: '@fontsource/im-fell-english/files/im-fell-english-latin-400-normal.woff2', family: 'IM Fell English', pkg: '@fontsource/im-fell-english', weight: '400', author: 'Igino Marini', note: 'Reserved Font Name "IM Fell"' },
  'deeplink-rmh': { file: 'upstream/deeplink-garamond/files/deeplink-garamond-latin-wght-normal.woff2', axes: { wght: 600 }, features: ['c2sc'], family: 'EB Garamond (upstream, small capitals)', pkg: 'upstream/deeplink-garamond', licence: 'upstream/deeplink-garamond/OFL.txt', weight: '600, capitals to small capitals (c2sc)', author: 'Georg Duffner, Octavio Pardo' },
  pmc: { file: '@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2', axes: { wght: 800, wdth: 100 }, family: 'Archivo', pkg: '@fontsource-variable/archivo', weight: '800, width 100', author: 'Omnibus-Type' },
  elections: { file: '@fontsource-variable/libre-franklin/files/libre-franklin-latin-wght-normal.woff2', axes: { wght: 800 }, family: 'Libre Franklin', pkg: '@fontsource-variable/libre-franklin', weight: '800', author: 'Impallari Type' },
  research: { file: '@fontsource-variable/playfair-display/files/playfair-display-latin-wght-italic.woff2', axes: { wght: 500 }, family: 'Playfair Display Italic', pkg: '@fontsource-variable/playfair-display', weight: '500 italic', author: 'Claus Eggers Sørensen' },
  'research-rmh': { file: '@fontsource-variable/playfair-display/files/playfair-display-latin-wght-normal.woff2', axes: { wght: 800 }, family: 'Playfair Display', pkg: '@fontsource-variable/playfair-display', weight: '800', author: 'Claus Eggers Sørensen' },
  homes: { file: '@fontsource-variable/familjen-grotesk/files/familjen-grotesk-latin-wght-normal.woff2', axes: { wght: 700 }, family: 'Familjen Grotesk', pkg: '@fontsource-variable/familjen-grotesk', weight: '700', author: 'Familjen' },
  ladder: { file: '@fontsource/ibm-plex-sans-condensed/files/ibm-plex-sans-condensed-latin-700-normal.woff2', family: 'IBM Plex Sans Condensed', pkg: '@fontsource/ibm-plex-sans-condensed', weight: '700', author: 'IBM Corp. (Mike Abbink, Bold Monday)' },
  rideshare: { file: '@fontsource/dm-mono/files/dm-mono-latin-500-normal.woff2', family: 'DM Mono', pkg: '@fontsource/dm-mono', weight: '500', author: 'Colophon Foundry' },
  // Rebar & Rutabaga's shell shouts its name in Bagel Fat One since the maximalist redesign (2026-12-17), the ampersand
  // still in blackletter (components/rebar-rutabaga/rr-chrome.css `.rrx-wordmark`, `.rrx-amp`).
  rebar: { file: '@fontsource/bagel-fat-one/files/bagel-fat-one-latin-400-normal.woff2', family: 'Bagel Fat One', pkg: '@fontsource/bagel-fat-one', weight: '400', author: 'The Bagel Fat Project Authors (JAMO)' },
  'rebar-amp': { file: '@fontsource/unifrakturmaguntia/files/unifrakturmaguntia-latin-400-normal.woff2', family: 'UnifrakturMaguntia', pkg: '@fontsource/unifrakturmaguntia', weight: '400', author: 'J. Victor Gaultney (after Peter Wiegel)' },
  med: { file: '@fontsource-variable/dm-sans/files/dm-sans-latin-wght-normal.woff2', axes: { wght: 700 }, family: 'DM Sans', pkg: '@fontsource-variable/dm-sans', weight: '700', author: 'Colophon Foundry' },
  cars: { file: '@fontsource/marcellus-sc/files/marcellus-sc-latin-400-normal.woff2', family: 'Marcellus SC', pkg: '@fontsource/marcellus-sc', weight: '400', author: 'Astigmatic (Brian J. Bonislawsky)' },
  fashion: { file: '@fontsource/instrument-serif/files/instrument-serif-latin-400-normal.woff2', family: 'Instrument Serif', pkg: '@fontsource/instrument-serif', weight: '400', author: 'Rodrigo Fuenzalida, Jordan Egstad' },
  // RMexcHange draws in the site's own tokens, so its face is the site's: DM Sans at the 600 its header sets the name in.
  exchange: { file: '@fontsource-variable/dm-sans/files/dm-sans-latin-wght-normal.woff2', axes: { wght: 600 }, family: 'DM Sans', pkg: '@fontsource-variable/dm-sans', weight: '600', author: 'Colophon Foundry' },
  'fashion-rmh': { file: '@fontsource-variable/newsreader/files/newsreader-latin-wght-normal.woff2', axes: { wght: 600 }, family: 'Newsreader', pkg: '@fontsource-variable/newsreader', weight: '600', author: 'Production Type' },
};

/**
 * One wordmark per chip, as runs of [face, text]. A space between runs is the following run's own space. Ladder's name
 * is set in capitals, as its site sets it; Deeplink, Research and Fashion set "RMH" in a second face, and Rebar &
 * Rutabaga its ampersand in blackletter between two words of Bagel Fat One.
 */
const WORDMARKS = {
  capital: [['capital', 'RMH Capital']],
  adaptive: [['adaptive', 'Adaptive Intelligence']],
  datacenter: [['datacenter', 'RMH Datacenter']],
  deeplink: [['deeplink-rmh', 'RMH'], ['deeplink', ' Deeplink']],
  pmc: [['pmc', 'RMH PMC']],
  elections: [['elections', 'RMH Elections']],
  research: [['research-rmh', 'RMH'], ['research', ' Research']],
  homes: [['homes', 'RMHHomes']],
  ladder: [['ladder', 'RMHLADDER']],
  rideshare: [['rideshare', 'RMH Rideshare']],
  rebar: [['rebar', 'Rebar '], ['rebar-amp', '&'], ['rebar', ' Rutabaga']],
  med: [['med', 'RMH Med Schools']],
  cars: [['cars', 'RMH Cars']],
  fashion: [['fashion-rmh', 'RMH'], ['fashion', ' Fashion']],
  exchange: [['exchange', 'RMexcHange']],
};

/*
 * The shaper: enough of OpenType for a short Latin name. cmap, then the GSUB single substitutions of the requested
 * features, then pair kerning from GPOS (formats 1 and 2) or the old `kern` table. Outlines are scaled to 1000 units per
 * em, flipped to SVG's y-down and rounded to a tenth.
 */
const PY = `
import json, sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.basePen import BasePen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen


class TinyPen(BasePen):
    """Integer, relative SVG path commands: the smallest text for a path at 1/1000 em."""
    def __init__(self):
        super().__init__(None)
        self.out = []
        self.cur = (0, 0)
        self.start = (0, 0)
        self.last = None
    def _r(self, pt):
        return (int(round(pt[0])), int(round(pt[1])))
    def _emit(self, cmd, pts):
        cx, cy = self.cur
        nums = []
        for (x, y) in pts:
            nums += [x - cx, y - cy]
        body = ''
        for n in nums:
            t = str(n)
            body += t if (body == '' or t.startswith('-')) else ' ' + t
        self.out.append((cmd if cmd != self.last else (' ' if not body.startswith('-') else '')) + body)
        self.last = cmd
        self.cur = pts[-1]
    def _moveTo(self, pt):
        pt = self._r(pt)
        self.out.append('M%d %d' % pt)
        self.last = 'M'
        self.cur = pt
        self.start = pt
    def _lineTo(self, pt):
        self._emit('l', [self._r(pt)])
    def _qCurveToOne(self, p1, p2):
        self._emit('q', [self._r(p1), self._r(p2)])
    def _curveToOne(self, p1, p2, p3):
        self._emit('c', [self._r(p1), self._r(p2), self._r(p3)])
    def _closePath(self):
        self.out.append('z')
        self.last = 'z'
        self.cur = self.start
    def getCommands(self):
        return ''.join(self.out)

spec = json.loads(sys.argv[1])
fonts = {}
def load(key):
    if key in fonts: return fonts[key]
    f = spec['faces'][key]
    font = TTFont(f['src'])
    if f.get('axes') and 'fvar' in font:
        names = {a.axisTag for a in font['fvar'].axes}
        loc = {k: v for k, v in f['axes'].items() if k in names}
        for a in font['fvar'].axes:
            loc.setdefault(a.axisTag, a.defaultValue)
        font = instancer.instantiateVariableFont(font, loc)
    fonts[key] = (font, f.get('features', []))
    return fonts[key]

def lookups_for(table, tags):
    t = table.table
    if not t.FeatureList: return []
    idx = []
    for i, fr in enumerate(t.FeatureList.FeatureRecord):
        if fr.FeatureTag in tags:
            idx += fr.Feature.LookupListIndex
    out = []
    for i in sorted(set(idx)):
        lk = t.LookupList.Lookup[i]
        subs = []
        for st in lk.SubTable:
            if lk.LookupType in (7, 9) and hasattr(st, 'ExtSubTable'):
                subs.append((st.ExtensionLookupType, st.ExtSubTable))
            else:
                subs.append((lk.LookupType, st))
        out.append(subs)
    return out

def substitute(font, glyphs, feats):
    if not feats or 'GSUB' not in font: return glyphs
    for subs in lookups_for(font['GSUB'], feats):
        nxt = []
        for g in glyphs:
            for typ, st in subs:
                if typ == 1 and g in st.mapping:
                    g = st.mapping[g]; break
            nxt.append(g)
        glyphs = nxt
    return glyphs

def pair_kern(font, a, b):
    total = 0
    if 'GPOS' in font:
        for subs in lookups_for(font['GPOS'], ['kern']):
            for typ, st in subs:
                if typ != 2: continue
                cov = st.Coverage.glyphs
                if a not in cov: continue
                if st.Format == 1:
                    ps = st.PairSet[cov.index(a)]
                    hit = next((r for r in ps.PairValueRecord if r.SecondGlyph == b), None)
                    if hit is not None:
                        v = getattr(hit, 'Value1', None)
                        total += getattr(v, 'XAdvance', 0) or 0 if v else 0
                        break
                else:
                    c1 = st.ClassDef1.classDefs.get(a, 0)
                    c2 = st.ClassDef2.classDefs.get(b, 0)
                    v = st.Class1Record[c1].Class2Record[c2].Value1
                    x = (getattr(v, 'XAdvance', 0) or 0) if v else 0
                    if x:
                        total += x
                        break
        return total
    if 'kern' in font:
        for t in font['kern'].kernTables:
            total += t.kernTable.get((a, b), 0)
    return total

result = {}
top, bottom = 0, 0
for chip, runs in spec['wordmarks'].items():
    pen = TinyPen()
    x = 0.0
    for key, text in runs:
        font, feats = load(key)
        upm = font['head'].unitsPerEm
        k = 1000.0 / upm
        cmap = font.getBestCmap()
        gs = font.getGlyphSet()
        hmtx = font['hmtx']
        glyphs = substitute(font, [cmap[ord(c)] for c in text], feats)
        for i, g in enumerate(glyphs):
            if g != cmap.get(32):
                rec = DecomposingRecordingPen(gs)
                gs[g].draw(rec)
                rec.replay(TransformPen(pen, (k, 0, 0, -k, x, 0)))
                bp = BoundsPen(gs)
                gs[g].draw(bp)
                if bp.bounds:
                    top = min(top, -bp.bounds[3] * k)
                    bottom = max(bottom, -bp.bounds[1] * k)
            x += hmtx[g][0] * k
            if i + 1 < len(glyphs):
                x += pair_kern(font, g, glyphs[i + 1]) * k
    d = pen.getCommands()
    result[chip] = {'w': round(x, 1), 'd': d}
print(json.dumps({'marks': result, 'top': top, 'bottom': bottom}))
`;

function round(d) {
  return d.replace(/-?\d+\.\d+/g, (n) => {
    const r = Math.round(parseFloat(n) * 10) / 10;
    return String(Object.is(r, -0) ? 0 : r);
  });
}

const faces = Object.fromEntries(Object.entries(FACES).map(([k, f]) => [k, { src: join(ROOT, VENDOR, f.file), axes: f.axes, features: f.features }]));
const out = JSON.parse(
  execFileSync('python3', ['-I', '-c', PY, JSON.stringify({ faces, wordmarks: WORDMARKS })], {
    maxBuffer: 64 * 1024 * 1024,
  }).toString(),
);
const top = Math.floor(out.top);
const height = Math.ceil(out.bottom) - top;
mkdirSync(join(ROOT, OUT), { recursive: true });
const lines = Object.entries(out.marks).map(([chip, m]) => `  ${chip}: { w: ${m.w}, d: '${round(m.d)}' },`);
const ts = [
  '/* Generated by `node scripts/outline-wordmarks.mjs`; do not edit. Each brand name drawn in its own site\'s face, at 1000',
  '   units per em with the baseline at y 0 (CREDITS.md and OFL.txt beside this file). */',
  "import type { ChipId } from '../identities';",
  '',
  `/** The shared box of every wordmark, in units of 1/1000 em: its top above the baseline and its height. */`,
  `export const WORDMARK_BOX = { top: ${top}, height: ${height} } as const;`,
  '',
  '/** Each wordmark: its advance width and its outline, both in units of 1/1000 em. */',
  'export const WORDMARK_OUTLINES: Record<ChipId, { w: number; d: string }> = {',
  ...lines,
  '};',
  '',
].join('\n');
writeFileSync(join(ROOT, OUT, 'outlines.gen.ts'), ts);

const used = new Set(Object.values(WORDMARKS).flatMap((runs) => runs.map(([k]) => k)));
const licences = new Map();
const rows = [];
for (const [key, f] of Object.entries(FACES)) {
  if (!used.has(key)) continue;
  const lic = readFileSync(join(ROOT, VENDOR, f.licence ?? `${f.pkg}/LICENSE`), 'utf8').trim();
  licences.set(f.family, { pkg: f.pkg, text: lic });
  const source = f.pkg.startsWith('upstream/') ? 'Google Fonts repository, vendored under `app/fonts/vendor/`' : 'Fontsource, from Google Fonts';
  const chips = Object.entries(WORDMARKS)
    .filter(([, runs]) => runs.some(([k]) => k === key))
    .map(([c, runs]) => `\`${c}\` ("${runs.filter(([k]) => k === key).map(([, t]) => t.trim()).join('", "')}")`)
    .join(', ');
  rows.push(`| ${chips} | ${f.family} ${f.weight} | \`${f.pkg}\` (${source}) | ${f.author} | OFL-1.1${f.note ? ` (${f.note})` : ''} | Static instance with fontTools, the name shaped with the face's kerning, glyph outlines drawn as one SVG path |`);
}
writeFileSync(
  join(ROOT, OUT, 'CREDITS.md'),
  [
    '# Wordmark outlines',
    '',
    "Each destination's name, drawn as an SVG path in the face of that destination's own site, for the hubs (`/ventures`,",
    '`/services`), by `scripts/outline-wordmarks.mjs` into `outlines.gen.ts`. No font file is shipped: the outlines are',
    'artwork made from OFL-1.1 fonts, whose licence text is in `OFL.txt` beside this file. Source files are the copies',
    'vendored under `app/fonts/vendor/`. Faces chosen 2026-12-07 and re-cut 2026-12-09 to the sibling schemes; outlined',
    "2026-12-09; RMexcHange added 2026-12-15. The licence was read in each source's licence file.",
    '',
    '| Wordmark | Source face | Package | Author (as in the font) | Licence | Changes |',
    '| -------- | ----------- | ------- | ----------------------- | ------- | ------- |',
    ...rows,
    '',
  ].join('\n'),
);
writeFileSync(
  join(ROOT, OUT, 'OFL.txt'),
  [...licences.entries()].map(([family, { pkg, text }]) => `===== ${family} (${pkg}) =====\n\n${text}\n`).join('\n\n'),
);
console.log(`outlines.gen.ts ${Buffer.byteLength(ts)} B, box top ${top} height ${height}`);
