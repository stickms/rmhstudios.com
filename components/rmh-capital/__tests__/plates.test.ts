// @vitest-environment node
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { PLATES, plateSrc, type PlateName } from '../ui/plates';

const ROOT = join(process.cwd(), 'components', 'rmh-capital');

/** Every source file of the section, tests and the picture table itself left out. */
function sources(dir: string = ROOT): { file: string; text: string }[] {
  const out: { file: string; text: string }[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== '__tests__') out.push(...sources(full));
      continue;
    }
    if (!/\.tsx?$/.test(entry.name)) continue;
    const file = relative(ROOT, full).split(sep).join('/');
    if (file !== 'ui/plates.ts') out.push({ file, text: readFileSync(full, 'utf8') });
  }
  return out;
}

/** How many times `name` is written as a quoted string in each file that names it. */
function uses(name: string): Record<string, number> {
  const quoted = new RegExp(`['"\`]${name}['"\`]`, 'g');
  const found: Record<string, number> = {};
  for (const { file, text } of sources()) {
    const n = text.match(quoted)?.length ?? 0;
    if (n > 0) found[file] = n;
  }
  return found;
}

const names = Object.keys(PLATES) as PlateName[];

describe('the pictures', () => {
  it('has both files of every picture on disk', () => {
    for (const name of names) {
      for (const width of PLATES[name].widths) {
        expect(existsSync(join(process.cwd(), 'public', plateSrc(name, width))), plateSrc(name, width)).toBe(true);
      }
    }
  });

  it('credits every picture once as a source and once in the table of where it goes', () => {
    const credits = readFileSync(join(process.cwd(), 'public', 'rmh-capital', 'plates', 'CREDITS.md'), 'utf8');
    const rows = credits.split(/\r?\n/).filter((l) => l.startsWith('| `'));
    for (const name of names.filter((n) => !n.startsWith('history-'))) {
      const own = rows.filter((l) => l.startsWith(`| \`${name}-*.webp\``));
      expect(own, name).toHaveLength(2);
      // The source row has a licence and a link; the slot row has the sizes.
      if (!name.startsWith('gen-')) expect(own.some((l) => /https:\/\//.test(l)), name).toBe(true);
      expect(own.some((l) => /\| \d+x\d+ \| \d+x\d+ \|/.test(l)), name).toBe(true);
    }
  });

  it('puts every picture that is not a business picture in one place', () => {
    for (const name of names.filter((n) => !n.startsWith('gen-'))) {
      const found = uses(name);
      expect(Object.values(found), `${name} is named in ${JSON.stringify(found)}`).toEqual([1]);
    }
  });

  it('shows a business picture on its stack item and its own page, and nowhere else', () => {
    const all = sources();
    for (const name of names.filter((n) => n.startsWith('gen-'))) expect(uses(name), name).toEqual({});
    const byId = all.filter(({ text }) => text.includes('`gen-${')).map(({ file }) => file);
    expect(byId.sort()).toEqual(['BusinessPage.tsx', 'journey/BusinessesChapter.tsx']);
  });
});
