// @vitest-environment node
import { readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** WCAG 2.x contrast of two #rrggbb colours. */
function lum(hex: string): number {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
};

const shell = readFileSync(new URL('../shell.css', import.meta.url), 'utf8');
const token = (name: string) => {
  const m = shell.match(new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`));
  if (!m) throw new Error(`token --${name} missing from shell.css`);
  return m[1]!;
};

describe('the site scheme: every text pair meets its ratio (shell.css)', () => {
  const paper = token('ai-paper');
  const sheet = token('ai-sheet');
  const screen = token('ai-screen');
  const screen2 = token('ai-screen-2');
  it.each(['ai-ink', 'ai-ink-2', 'ai-meta', 'ai-verdigris', 'ai-indigo'])('%s on paper and on sheet', (name) => {
    expect(ratio(token(name), paper)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(token(name), sheet)).toBeGreaterThanOrEqual(4.5);
  });
  it.each(['ai-on-screen', 'ai-muted', 'ai-phosphor', 'ai-peri'])('%s on screen and screen-2', (name) => {
    expect(ratio(token(name), screen)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(token(name), screen2)).toBeGreaterThanOrEqual(4.5);
  });
  it('control edges clear 3:1', () => {
    expect(ratio(token('ai-edge'), paper)).toBeGreaterThanOrEqual(3);
    expect(ratio(token('ai-edge-s'), screen)).toBeGreaterThanOrEqual(3);
  });
  it('selections: sheet on the blue and the stage on the stage blue', () => {
    expect(ratio(sheet, token('ai-verdigris'))).toBeGreaterThanOrEqual(4.5);
    expect(ratio(screen, token('ai-phosphor'))).toBeGreaterThanOrEqual(4.5);
  });
  it('the pill: white on the blue pill at rest and on hover', () => {
    expect(ratio('#ffffff', token('ai-pill'))).toBeGreaterThanOrEqual(4.5);
    expect(ratio('#ffffff', token('ai-pill-hover'))).toBeGreaterThanOrEqual(4.5);
  });
});

describe('the keynote pieces: every text pair meets its ratio (keynote.css)', () => {
  const css = readFileSync(new URL('../keynote/keynote.css', import.meta.url), 'utf8');
  it('the memorial: ink, grey and the link blue on the page grey', () => {
    // The memorial sits on the page's own #f5f5f7 (the print is multiplied onto it), so no white band shows at the top.
    expect(css).toMatch(/\.kn-memorial \{[^}]*background: #f5f5f7/);
    for (const ink of ['#1d1d1f', '#424245', '#6e6e73', '#0066cc']) {
      expect(css).toContain(ink);
      expect(ratio(ink, '#f5f5f7')).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('the hall and the band: white, grey and orange on the black stage', () => {
    for (const ink of ['#f5f5f7', '#a1a1a6', '#ff9f0a']) {
      expect(css).toContain(ink);
      expect(ratio(ink, '#000000')).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe('pages take their grounds and faces from the scheme', () => {
  const dir = new URL('../pages/', import.meta.url);
  const sheets = readdirSync(dir).filter((f) => f.endsWith('.css'));
  const redrawn = [
    'home',
    'models',
    'datasheet',
    'simulations',
    'simulation',
    'emulator',
    'ledger',
    'compute',
    'method',
    'neuromorphic',
    'ethics',
    'open-problems',
    'careers',
    'contact',
    'fly',
    'lab',
    'credits',
  ];
  it('every page sheet is on the list', () => {
    expect([...sheets].sort()).toEqual([...redrawn].map((n) => `${n}.css`).sort());
  });
  it.each(redrawn)('%s.css sets no ground variable and no face that left the site', (name) => {
    expect(sheets).toContain(`${name}.css`);
    const css = readFileSync(new URL(`${name}.css`, dir), 'utf8');
    expect(css).not.toMatch(/\.ai-p-[\w-]+\s*\{[^}]*--p-(bg|ink|mute|accent|display)\s*:/);
    // `font-family:` and the `font:` shorthand both name faces.
    for (const m of css.matchAll(/(?:^|[\s;{])font(?:-family)?:\s*([^;]+);/g)) {
      expect(m[1]).not.toMatch(/Piazzolla|Teko|Funnel|Goudy|PT Mono|Overpass|Radley|Syncopate|IBM Plex Mono|Hanken|Krona|Faustina|Chonburi|Red Hat|Xanh/);
    }
  });
});

describe('the unit names two faces and no others', () => {
  const files = [
    ...readdirSync(new URL('../pages/', import.meta.url))
      .filter((f) => f.endsWith('.css'))
      .map((f) => new URL(`../pages/${f}`, import.meta.url)),
    new URL('../shell.css', import.meta.url),
    new URL('../status.css', import.meta.url),
    new URL('../rmhtech.css', import.meta.url),
    new URL('../keynote/keynote.css', import.meta.url),
  ];
  // The faces a declaration may name in quotes: the two vendored ones, the local stand-in in the mono stack and the
  // Arabic faces each Arabic letter falls through to.
  const allowed = new Set([
    'Inter',
    'DM Mono',
    'SFMono-Regular',
    'Segoe UI',
    'IBM Plex Sans Arabic',
    'Noto Naskh Arabic',
  ]);
  it.each(files.map((u) => [u.pathname.split('/').slice(-2).join('/'), u] as const))('%s', (_name, url) => {
    const css = readFileSync(url, 'utf8');
    for (const m of css.matchAll(/(?:^|[\s;{])(?:font(?:-family)?|--ai-font-[\w-]+):\s*([^;]+);/g)) {
      for (const q of m[1]!.matchAll(/'([^']+)'/g)) expect(allowed).toContain(q[1]);
    }
  });
});
