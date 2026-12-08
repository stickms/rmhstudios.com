/**
 * The returns edition (docs/superpowers/specs/2026-12-07-elections-site-scheme.md): the site loads three faces, in one
 * sheet, and every page reads the one set of tokens. These fail when a page brings back its own ground or face.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = join(__dirname, '..', '..', '..');
const read = (p: string) => readFileSync(join(ROOT, p), 'utf8');

describe('RMH Elections scheme', () => {
  it('loads exactly Libre Franklin, PT Serif and Space Mono', () => {
    const fam = new Set([...read('app/fonts/elections.css').matchAll(/font-family: '([^']+)'/g)].map((m) => m[1]));
    expect([...fam].sort()).toEqual(['Libre Franklin', 'PT Serif', 'Space Mono']);
  });

  it('has no per-page font sheets left', () => {
    const left = readdirSync(join(ROOT, 'app/fonts')).filter((f) => /^elections-.+\.css$/.test(f));
    expect(left).toEqual([]);
  });

  it('declares the site tokens once, in chrome.css', () => {
    const css = read('components/elections/chrome.css');
    for (const [token, hex] of [
      ['--el-paper', '#ebebe6'],
      ['--el-sheet', '#fafaf7'],
      ['--el-ink', '#16181b'],
      ['--el-mark', '#f5c400'],
    ]) {
      expect(css).toContain(`${token}: ${hex}`);
    }
  });

  it('keeps pages off their own palette and faces', () => {
    const dir = 'components/elections/pages';
    for (const f of readdirSync(join(ROOT, dir)).filter((n) => /^(overview|map|races|ballot|forecast|leagues|calendar|newswire|methodology)\.css$/.test(n))) {
      const css = read(`${dir}/${f}`);
      // forecast (the yellow block) and newswire (the roll) re-scope the palette inside one object on purpose
      if (!/^(forecast|newswire)/.test(f)) expect(css, f).not.toMatch(/--pg-(bg|ink|accent|display):/);
      expect(css, f).not.toMatch(/Alumni|Epilogue|Domine|Overpass|Inconsolata|Alfa Slab|Podkova|Oswald|Noticia|Space Grotesk/);
    }
  });

  it('has no Rococo tokens left in the older component layer', () => {
    const css = read('components/elections/elections.css');
    expect(css).not.toMatch(/--el-(gilt|plum|salon)/);
  });

  it('keeps the retired neo-brutalist hub out of the component layer, and --el-r a colour only', () => {
    const css = read('components/elections/elections.css');
    expect(css).not.toMatch(/Space Grotesk/);
    expect(css).not.toMatch(/#6d28ff/i);
    expect(css).not.toMatch(/--el-r:\s*\d+px/);
    expect(css).not.toMatch(/border-radius:\s*var\(--el-r\)/);
  });
});
