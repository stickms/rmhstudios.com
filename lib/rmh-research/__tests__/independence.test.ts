/**
 * RMH Research is its own microsite: a research co-scientist with its own layout, faces, palette and icons. This
 * holds it apart from the main site: none of the main site's tokens, chrome, toaster or scene helpers, and the two
 * page-level contracts its sticky bar depends on (the root never becomes a scroll container; the bar clears the
 * notch).
 *
 * One main-site name is read on purpose. The Still motion setting is the reader's, and design.md section 1 says
 * every page owes them a still path, so the stylesheets may select `[data-jelly-motion='still']`. Components may
 * not write it: the setting belongs to the main site's controls.
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = join(process.cwd(), 'components/rmh-research');

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (name === '__tests__') continue;
    if (statSync(full).isDirectory()) walk(full, out);
    else if (/\.(css|tsx?)$/.test(name)) out.push(full);
  }
  return out;
}

const FILES = walk(ROOT).map((f) => ({ file: f.slice(process.cwd().length + 1), src: readFileSync(f, 'utf8') }));
const code = (src: string) => src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');

const FORBIDDEN: [string, RegExp][] = [
  ['the main site tokens', /--site-|bg-site-|text-site-/],
  ['the main site toaster', /@\/lib\/toast|from ['"]sonner['"]/],
  ['the main site UI primitives', /@\/components\/(ui|shell|feed|shared)\//],
  ['the main site scene hooks', /useSceneFocus|useVerticalNav|scroll-scene/],
  ['lucide icons (the microsite draws its own)', /from ['"]lucide-react['"]/],
];

/** Components may read nothing of the motion setting but its CSS selector, which only the stylesheets use. */
const TSX_ONLY: [string, RegExp][] = [['the main site motion setting', /data-jelly-motion/]];

describe('RMH Research uses none of the main UI', () => {
  it('has files to check', () => {
    expect(FILES.length).toBeGreaterThan(10);
  });
  for (const [rule, re] of FORBIDDEN) {
    it(`uses no ${rule}`, () => {
      const hits = FILES.filter(({ src }) => re.test(code(src))).map(({ file }) => file);
      expect(hits).toEqual([]);
    });
  }
  for (const [rule, re] of TSX_ONLY) {
    it(`writes no ${rule} from a component`, () => {
      const hits = FILES.filter(({ file, src }) => /\.tsx?$/.test(file) && re.test(code(src))).map(({ file }) => file);
      expect(hits).toEqual([]);
    });
  }
});

describe('the foundation sheet', () => {
  const css = readFileSync(join(ROOT, 'rmh-research.css'), 'utf8');
  it('clips horizontal overflow without becoming a scroll container', () => {
    expect(code(css)).toMatch(/overflow-x:\s*clip/);
    expect(code(css)).not.toMatch(/\.rmhr-root\s*\{[^}]*overflow-x:\s*hidden/);
  });
  it('clears the safe area at the top', () => {
    expect(code(css)).toMatch(/env\(safe-area-inset-top/);
  });
  it('honours the Still motion setting', () => {
    expect(code(css)).toMatch(/:root\[data-jelly-motion='still'\] \.rr \*/);
  });
});

describe('the legacy sheet (the psychology hub and the two reports)', () => {
  const css = readFileSync(join(ROOT, 'legacy.css'), 'utf8');
  it('gives scene progress its end state before scripts run', () => {
    expect(css).toMatch(/@property --p \{[^}]*initial-value: 1/);
  });
});

/**
 * effects.css (2026-12-14) is the one sheet allowed to drive by scroll: E1's strokes drawn at one rate on each row's
 * view timeline, E2's reading stroke on the root scroll timeline and E6's judgement leaving under the head. Its default
 * rules are the drawn, still state, so nothing is pinned or hidden; motion is only added where the reader allows it.
 * Every other sheet keeps the rule below.
 */
const EFFECTS = 'components/rmh-research/effects.css';
const STILL_GUARD = ":root:not([data-jelly-motion='still'])";

describe('every RMH Research sheet', () => {
  it('keeps every pinned or hidden state behind .is-armed', () => {
    for (const { file, src } of FILES.filter((f) => f.file.endsWith('.css') && f.file !== EFFECTS)) {
      expect(code(src), file).not.toMatch(/animation-timeline|view-timeline/);
    }
  });
  it('lets only effects.css move with the scroll, and only where motion is on', () => {
    const src = code(readFileSync(join(process.cwd(), EFFECTS), 'utf8'));
    expect(src).toMatch(/@media \(prefers-reduced-motion: no-preference\)/);
    const driven = [...src.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, , body]) => /animation-timeline/.test(body));
    expect(driven.length).toBeGreaterThan(0);
    for (const [, selector] of driven) {
      for (const one of selector.split(',')) expect(one.trim(), one.trim()).toContain(STILL_GUARD);
    }
  });
});
