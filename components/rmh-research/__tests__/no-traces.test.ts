// @vitest-environment node
/**
 * The old page design is gone, and this is what keeps it gone (owner, 2026-12-18: "I want all traces gone"). It scans
 * every `.ts`, `.tsx` and `.css` file of RMH Research (the microsite, the two reports it hosts, its routes) and the
 * English catalogue, and fails on anything the paper replaced:
 *
 *  - the notation's glyphs and strokes, and the word-marks that went with them;
 *  - the old `rr-` page classes and tokens, the `rmhr-` scope, the desk, the dock, the plates, the loupe, the vellum;
 *  - the old wording of the notation's pages;
 *  - the Formula and Fraunces faces, KaTeX and JetBrains Mono, in any stylesheet or font sheet;
 *  - any file of the deleted list existing again.
 *
 * REFERENCES.md and CREDITS.md keep their "Earlier versions" and "Retired" sections: Markdown is outside the scan.
 * Translation keys are names, not wording: the first argument of `t()` is not scanned, only the English text.
 */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const SCOPE = ['components/rmh-research', 'components/covid', 'components/optimization', 'app/routes/rmh-research', 'app/routes/rmh-research.tsx'];

function walk(path: string, out: string[] = []): string[] {
  if (!existsSync(path)) return out;
  if (statSync(path).isFile()) {
    if (/\.(css|tsx?)$/.test(path)) out.push(path);
    return out;
  }
  for (const name of readdirSync(path)) {
    if (name === '__tests__' || name === 'node_modules') continue;
    walk(join(path, name), out);
  }
  return out;
}

const FILES = SCOPE.flatMap((p) => walk(join(ROOT, p)))
  .filter((f) => !/\.test\.tsx?$/.test(f))
  .map((f) => ({
    file: relative(ROOT, f),
    // a translation key names a string; it is not the string
    src: readFileSync(f, 'utf8').replace(/\bt\(\s*(['"`])[^'"`\n]+\1/g, 't('),
  }));
const CATALOGUE = Object.values(JSON.parse(readFileSync(join(ROOT, 'locales/en/c-rmh-research.json'), 'utf8')) as Record<string, string>);

const hits = (re: RegExp, only?: RegExp) =>
  FILES.filter(({ file }) => !only || only.test(file))
    .filter(({ src }) => re.test(src))
    .map(({ file }) => file);

describe('no trace of the old page design', () => {
  it('scans the microsite', () => {
    expect(FILES.length).toBeGreaterThan(80);
    expect(CATALOGUE.length).toBeGreaterThan(500);
  });

  it('draws none of the notation: no judgement bar, content stroke, branch or tick glyphs, in code, styles or words', () => {
    const glyphs = /[⊢↦∈∴≡ʺξ]/;
    expect(hits(glyphs)).toEqual([]);
    expect(CATALOGUE.filter((v) => glyphs.test(v))).toEqual([]);
  });

  it('keeps none of the old class or token names', () => {
    const old =
      /(?<![\w-])(?:rr-(?:btn|chip|tabs?|panel|ledger|meter|ruler|search|dock|scrim|sheet|toast|plate|fx|lens|arrive|under|vh|wrap|section|split)\b|rmhr-|rd-desk|wk-|sr-band|--rr-(?:pencil|j|c|gut|formula|ground|sunk|ink|type-|w-|bar-h|text|hair|rule|gap|ease|t-))|\bfolio\b|\bloupe\b|\bvellum\b|data-rr-kind|--rd-desk/i;
    expect(hits(old)).toEqual([]);
  });

  it('keeps the `rr-` names the room and the sheet still use, and no others', () => {
    // Each of these is live. The shell classes: `rr-skip` (the skip link), `rr-main` (the document's main), `rr-paper`
    // with `-page`, `-veil`, `-tab`, `--flying` and `--going` (the sheet, its page region, the veil of a turning sheet,
    // the folded corner, and the two states of a trip, written by silo/Room.tsx). The reader's highlight registry names
    // `rr-find`, `rr-find-now`, `rr-hl`, `rr-hl-now` and `rr-passage` (pages/reader.css). The two keyframes `rr-veil-on`
    // and `rr-veil-off` are the veil's. The rest are keys of this browser's storage (lib/device-data/registry.ts):
    // `rr-lately`, `rr-lately-changed` (its change event), `rr-read` (the page reached in each paper), `rr-cite-style`;
    // and `rr-passages`, the passages worker's name.
    const allowed = new Set([
      'rr-skip', 'rr-main', 'rr-paper', 'rr-paper-page', 'rr-paper-veil', 'rr-paper-tab', 'rr-paper--flying', 'rr-paper--going',
      'rr-find', 'rr-find-now', 'rr-hl', 'rr-hl-now', 'rr-passage', 'rr-veil-on', 'rr-veil-off',
      'rr-lately', 'rr-lately-changed', 'rr-read', 'rr-cite-style', 'rr-passages',
    ]);
    const found = new Set<string>();
    for (const { src } of FILES) for (const m of src.matchAll(/(?<![\w-])rr-[a-z0-9-]+/g)) found.add(m[0]);
    expect([...found].filter((n) => !allowed.has(n)).sort()).toEqual([]);
  });

  it('keeps none of the old wording', () => {
    const words =
      /falls? under|its names\b|its conditions|its time\b|its commentary|kept by me|the register\b|drop the condition|begriffsschrift|concept-script/i;
    // "rests on" is ordinary English (the psychology page says motivation rests on three needs), so it is not scanned.
    expect(hits(words)).toEqual([]);
    expect(CATALOGUE.filter((v) => words.test(v))).toEqual([]);
  });

  it('keeps none of the folio words: frontispiece, leaf, academy, colophon, bench', () => {
    // Whole words only, so "Leaflet" or "benchmark" would pass; "leaf failed" is the old error page's line.
    const words = /\bfrontispiece\b|\bleaf failed\b|\bacademy\b|\bcolophon\b|\bbench\b/i;
    expect(hits(words)).toEqual([]);
    expect(CATALOGUE.filter((v) => words.test(v))).toEqual([]);
  });

  it('sets nothing in Formula, Fraunces, KaTeX or JetBrains Mono', () => {
    const faces = /Fraunces|Formula|KaTeX|JetBrains/;
    expect(hits(faces, /\.css$|app\/routes\/rmh-research\.tsx$/)).toEqual([]);
    const fonts = readFileSync(join(ROOT, 'app/fonts/rmh-research.css'), 'utf8');
    expect(fonts).not.toMatch(faces);
    expect(existsSync(join(ROOT, 'app/fonts/rmh-research-legacy.css'))).toBe(false);
  });

  it('has none of the deleted files back', () => {
    const gone = [
      'components/rmh-research/{rmh-research,notation,composer,extension,effects,legacy}.css',
      'components/rmh-research/pages/{credits,legacy}.css',
      'components/covid/covid.css',
      'components/rmh-research/{CreditsPage,Composer,ComposerTree,Plate,Census,Folio,ItsTime,WorkedOut,PageIndex,YearCondition,RIndexArg}.tsx',
      'components/rmh-research/{chrome,colophon,icons,ornament,notation,rows}.tsx',
      'components/rmh-research/{effects,arrive}.ts',
      'lib/rmh-research/{compose,worked-out,examples}.ts',
      'public/rmh-research/plates',
      'public/rmh-research/wood-dark.webp',
      'public/rmh-research/paper-bone.webp',
    ];
    const expand = (p: string) => {
      const m = p.match(/^(.*)\{(.*)\}(.*)$/);
      return m ? m[2].split(',').map((x) => m[1] + x + m[3]) : [p];
    };
    expect(gone.flatMap(expand).filter((p) => existsSync(join(ROOT, p)))).toEqual([]);
  });

  it('names no key of the old page-kind map', () => {
    const keys = readFileSync(join(ROOT, 'components/rmh-research/page-keys.ts'), 'utf8');
    expect(keys).not.toMatch(/KIND_OF|LEGACY_KEYS|PageKind/);
  });
});
