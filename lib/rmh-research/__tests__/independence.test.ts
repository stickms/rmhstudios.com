/**
 * RMH Research is its own microsite: the Royal Academy of Sciences, with its own
 * layout, faces, palette and ornament. This holds it apart from the main site:
 * none of the main site's tokens, chrome, toaster or scene helpers, and the two
 * page-level contracts its pinned scenes depend on (the root never becomes a
 * scroll container; the fixed bar clears the notch).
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
  ['the main site motion setting', /data-jelly-motion/],
  ['lucide icons (the academy engraves its own)', /from ['"]lucide-react['"]/],
];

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
  it('gives scene progress its end state before scripts run', () => {
    expect(css).toMatch(/@property --p \{[^}]*initial-value: 1/);
  });
  it('keeps every pinned or hidden state behind .is-armed', () => {
    for (const { file, src } of FILES.filter((f) => f.file.endsWith('.css'))) {
      expect(code(src), file).not.toMatch(/animation-timeline|view-timeline/);
    }
  });
});
