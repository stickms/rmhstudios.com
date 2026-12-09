/* eslint-disable no-console -- a command-line tool: its output is the interface */
/**
 * `node scripts/subset-wordmarks.mjs`: cut the wordmark faces the two hubs (/ventures, /services) draw each brand's name in.
 *
 * Each output is a static instance of a vendored face (`app/fonts/vendor/`), reduced to the glyphs of one name (its
 * upper-case and lower-case letters too, so `text-transform` works), written as woff2 under `public/hubs/wordmarks/`.
 * A subset is a modified version under the SIL Open Font License, so the family is renamed "Hub Wordmark <id>" and
 * the licence text of each source is copied beside the files (`OFL.txt`). The record is `public/hubs/wordmarks/CREDITS.md`.
 *
 * Needs python3 with fontTools and brotli. Output is committed; run it again only when a name or a face changes.
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const VENDOR = 'app/fonts/vendor';
const OUT = 'public/hubs/wordmarks';

/**
 * id, the text whose glyphs are kept, the vendored file, axis values for a variable source, the family as credited.
 * `features` adds OpenType features to keep (Deeplink's "RMH" is set in real small capitals); `licence` names the
 * licence file when it is not the package's `LICENSE`. A destination whose wordmark mixes two faces ("RMH" in one, the
 * name in another, as Deeplink, Research and Fashion set theirs) has a second file, `<id>-rmh`.
 */
const WORDMARKS = [
  { id: 'capital', text: 'RMH Capital', file: '@fontsource-variable/mona-sans/files/mona-sans-latin-wdth-normal.woff2', axes: { wght: 640, wdth: 114 }, family: 'Mona Sans', pkg: '@fontsource-variable/mona-sans', weight: '640, width 114', author: 'GitHub (Mona Sans Project Authors)', note: 'Reserved Font Name "Mona": the subset is renamed' },
  { id: 'adaptive', text: 'Adaptive Intelligence', file: '@fontsource-variable/fraunces/files/fraunces-latin-opsz-italic.woff2', axes: { wght: 600, opsz: 72 }, family: 'Fraunces Italic', pkg: '@fontsource-variable/fraunces', weight: '600 italic, optical size 72', author: 'Undercase Type (Phaedra Charles, Flavia Zimbardi)' },
  { id: 'datacenter', text: 'RMH Datacenter', file: '@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2', family: 'IBM Plex Mono', pkg: '@fontsource/ibm-plex-mono', weight: '600', author: 'IBM Corp. (Mike Abbink, Bold Monday)' },
  { id: 'deeplink', text: 'Deeplink', file: '@fontsource/im-fell-english/files/im-fell-english-latin-400-normal.woff2', family: 'IM Fell English', pkg: '@fontsource/im-fell-english', weight: '400', author: 'Igino Marini', note: 'Reserved Font Name "IM Fell": the subset is renamed' },
  { id: 'deeplink-rmh', text: 'RMH', file: 'upstream/deeplink-garamond/files/deeplink-garamond-latin-wght-normal.woff2', axes: { wght: 600 }, features: ['smcp', 'c2sc'], family: 'EB Garamond (upstream, small capitals)', pkg: 'upstream/deeplink-garamond', licence: 'upstream/deeplink-garamond/OFL.txt', weight: '600, smcp and c2sc kept', author: 'Georg Duffner, Octavio Pardo' },
  { id: 'pmc', text: 'RMH PMC', file: '@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2', axes: { wght: 800, wdth: 100 }, family: 'Archivo', pkg: '@fontsource-variable/archivo', weight: '800, width 100', author: 'Omnibus-Type' },
  { id: 'elections', text: 'RMH Elections', file: '@fontsource-variable/libre-franklin/files/libre-franklin-latin-wght-normal.woff2', axes: { wght: 800 }, family: 'Libre Franklin', pkg: '@fontsource-variable/libre-franklin', weight: '800', author: 'Impallari Type' },
  { id: 'research', text: 'Research', file: '@fontsource-variable/playfair-display/files/playfair-display-latin-wght-italic.woff2', axes: { wght: 500 }, family: 'Playfair Display Italic', pkg: '@fontsource-variable/playfair-display', weight: '500 italic', author: 'Claus Eggers Sørensen' },
  { id: 'research-rmh', text: 'RMH', file: '@fontsource-variable/playfair-display/files/playfair-display-latin-wght-normal.woff2', axes: { wght: 800 }, family: 'Playfair Display', pkg: '@fontsource-variable/playfair-display', weight: '800', author: 'Claus Eggers Sørensen' },
  { id: 'homes', text: 'RMHHomes', file: '@fontsource-variable/familjen-grotesk/files/familjen-grotesk-latin-wght-normal.woff2', axes: { wght: 700 }, family: 'Familjen Grotesk', pkg: '@fontsource-variable/familjen-grotesk', weight: '700', author: 'Familjen' },
  { id: 'ladder', text: 'RMHLadder', file: '@fontsource/ibm-plex-sans-condensed/files/ibm-plex-sans-condensed-latin-700-normal.woff2', family: 'IBM Plex Sans Condensed', pkg: '@fontsource/ibm-plex-sans-condensed', weight: '700', author: 'IBM Corp. (Mike Abbink, Bold Monday)' },
  { id: 'rebar', text: 'Rebar Rutabaga', file: '@fontsource-variable/alegreya/files/alegreya-latin-wght-normal.woff2', axes: { wght: 700 }, family: 'Alegreya', pkg: '@fontsource-variable/alegreya', weight: '700', author: 'Juan Pablo del Peral' },
  { id: 'rebar-amp', text: '&', file: '@fontsource/unifrakturmaguntia/files/unifrakturmaguntia-latin-400-normal.woff2', family: 'UnifrakturMaguntia', pkg: '@fontsource/unifrakturmaguntia', weight: '400', author: 'J. Victor Gaultney (after Peter Wiegel)' },
  { id: 'cars', text: 'RMH Cars', file: '@fontsource/marcellus-sc/files/marcellus-sc-latin-400-normal.woff2', family: 'Marcellus SC', pkg: '@fontsource/marcellus-sc', weight: '400', author: 'Astigmatic (Brian J. Bonislawsky)' },
  { id: 'fashion', text: 'Fashion', file: '@fontsource/instrument-serif/files/instrument-serif-latin-400-normal.woff2', family: 'Instrument Serif', pkg: '@fontsource/instrument-serif', weight: '400', author: 'Rodrigo Fuenzalida, Jordan Egstad' },
  { id: 'fashion-rmh', text: 'RMH', file: '@fontsource-variable/newsreader/files/newsreader-latin-wght-normal.woff2', axes: { wght: 600 }, family: 'Newsreader', pkg: '@fontsource-variable/newsreader', weight: '600', author: 'Production Type' },
];

const PY = `
import json, sys
from fontTools.ttLib import TTFont
from fontTools.subset import Subsetter, Options
from fontTools.varLib import instancer
spec = json.loads(sys.argv[1])
font = TTFont(spec['src'])
if spec.get('axes') and 'fvar' in font:
    names = {a.axisTag for a in font['fvar'].axes}
    font = instancer.instantiateVariableFont(font, {k: v for k, v in spec['axes'].items() if k in names}, inplace=True)
    # Axes the source has but the spec leaves alone are pinned at their default by the instancer call above.
chars = set(spec['text']) | set(spec['text'].upper()) | set(spec['text'].lower())
opts = Options()
opts.layout_features = ['kern', 'liga', 'calt', 'ccmp', 'locl', 'mark', 'mkmk'] + spec.get('features', [])
opts.hinting = False
opts.name_IDs = [1, 2, 3, 4, 6]
opts.notdef_outline = True
opts.flavor = 'woff2'
sub = Subsetter(opts)
sub.populate(text=''.join(sorted(chars)))
sub.subset(font)
family = 'Hub Wordmark ' + spec['id']
for rec in font['name'].names:
    if rec.nameID in (1, 16, 3): rec.string = family
    elif rec.nameID in (4,): rec.string = family + ' Regular'
    elif rec.nameID == 6: rec.string = family.replace(' ', '') + '-Regular'
    elif rec.nameID in (2, 17): rec.string = 'Regular'
font.flavor = 'woff2'
font.save(spec['out'])
`;

mkdirSync(join(ROOT, OUT), { recursive: true });
const rows = [];
const licences = new Map();
let total = 0;
for (const w of WORDMARKS) {
  const out = join(ROOT, OUT, `${w.id}.woff2`);
  execFileSync('python3', ['-I', '-c', PY, JSON.stringify({ src: join(ROOT, VENDOR, w.file), out, id: w.id, text: w.text, axes: w.axes, features: w.features })], { stdio: 'inherit' });
  const bytes = readFileSync(out).length;
  total += bytes;
  const lic = readFileSync(join(ROOT, VENDOR, w.licence ?? `${w.pkg}/LICENSE`), 'utf8').trim();
  licences.set(w.family, { pkg: w.pkg, text: lic });
  const source = w.pkg.startsWith('upstream/') ? 'Google Fonts repository, vendored under `app/fonts/vendor/`' : 'Fontsource, from Google Fonts';
  rows.push(`| \`${w.id}.woff2\` | ${w.family} ${w.weight} | \`${w.pkg}\` (${source}) | ${w.author} | OFL-1.1${w.note ? ` (${w.note})` : ''} | ${bytes} B | Static instance cut with fontTools, reduced to the glyphs of "${w.text}", family renamed "Hub Wordmark ${w.id}", woff2 |`);
  console.log(`${w.id.padEnd(10)} ${String(bytes).padStart(6)} B`);
}
writeFileSync(
  join(ROOT, OUT, 'CREDITS.md'),
  [
    '# Wordmark subsets',
    '',
    'The face of each destination\'s own wordmark, cut to the glyphs of its name for the hubs (`/ventures`, `/services`) by',
    '`scripts/subset-wordmarks.mjs`. Each is a modified version of an OFL-1.1 family: renamed, instanced and subset. The',
    'licence text of every source is in `OFL.txt` beside this file. Source files are the Fontsource copies vendored under',
    '`app/fonts/vendor/`. Taken 2026-12-07, re-cut 2026-12-09 to the sibling schemes; the licence was read in each source\'s licence file.',
    '',
    '| File | Source face | Package | Author (as in the font) | Licence | Size | Changes |',
    '| ---- | ----------- | ------- | ----------------------- | ------- | ---- | ------- |',
    ...rows,
    '',
    `Total ${total} B for ${WORDMARKS.length} files. The Med Schools wordmark is DM Sans 700 and the Rideshare wordmark DM Mono 500, both already loaded by the site.`,
    '',
  ].join('\n'),
);
writeFileSync(
  join(ROOT, OUT, 'OFL.txt'),
  [...licences.entries()].map(([family, { pkg, text }]) => `===== ${family} (${pkg}) =====\n\n${text}\n`).join('\n\n'),
);
console.log(`total ${total} B`);
