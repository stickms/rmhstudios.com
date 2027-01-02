/**
 * Two token gates for the site tier.
 *
 *  - Deleted tokens stay deleted: no stylesheet, class string or style object reads `--site-glass-*`, `--site-jelly-*`,
 *    `--site-arc-*`, `--site-shadow*`, `--site-surface-opaque`, `--site-border-bright`, `--site-text-dim`,
 *    `--site-accent-dim`, or a Tailwind utility built on one. They were removed on 2026-11-11 and are defined nowhere,
 *    so a reader of one gets nothing. A design that wants a shadow or a translucent surface is free to have one (the
 *    flat rule that removed these was retired on 2026-12-06): it adds its own token, under a new name.
 *  - The palette baseline for `local/no-raw-palette-color` and `local/no-hardcoded-radius` (`PALETTE_BASELINE` in
 *    eslint-local-rules/design-scope.js) lists only files that exist and still break a rule.
 *
 * Until 2026-12-06 this file was `steel-flat.test.ts` and also failed any `backdrop-filter`, `filter` or gradient in a
 * site-tier stylesheet (Steel R1, R2, B2). The owner retired those rules ("we've moved on from Steel"), so that gate and
 * its baseline are gone. What a filter or a gradient costs is still measured (`filter-cost-budget.test.ts`,
 * docs/design-sources.md SR3).
 */
import { describe, it, expect } from 'vitest';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { PALETTE_BASELINE } from '../../eslint-local-rules/design-scope.js';
import { PATTERN as PALETTE_PATTERN } from '../../eslint-local-rules/no-raw-palette-color.js';
import { PATTERN as RADIUS_PATTERN } from '../../eslint-local-rules/no-hardcoded-radius.js';

const ROOT = process.cwd();

/** Strip comments the way the token gate needs: a comment may name a deleted token, a declaration may not. */
function code(file: string, src: string): string {
  if (file.endsWith('.css')) return src.replace(/\/\*[\s\S]*?\*\//g, '');
  return src
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .map((l) => l.replace(/(^|[^:'"`])\/\/[^'"`]*$/, '$1'))
    .join('\n');
}

const REMOVED_TOKEN =
  /--site-(?:glass|jelly|arc)-[\w-]*|--site-shadow[\w-]*|--site-(?:surface-opaque|border-bright|text-dim|accent-dim|canvas|aurora-far-[12])\b|\b(?:bg|text|border|ring|from|via|to|fill|stroke|divide|outline|decoration|placeholder|caret|accent)-site-(?:glass-[\w-]+|surface-opaque|border-bright|text-dim|accent-dim)\b|(?<![\w-])(?:[\w[\]&>*:-]+:)?shadow-site(?:-sm)?(?![\w-])/;

function walkSource(dir: string, out: string[] = []): string[] {
  let entries;
  try {
    entries = readdirSync(join(ROOT, dir), {
      withFileTypes: true,
    });
  } catch {
    return out;
  }
  for (const e of entries) {
    const rel = `${dir}/${e.name}`;
    if (e.isDirectory()) {
      if (!['node_modules', '__tests__', 'generated', 'dist-islands'].includes(e.name)) walkSource(rel, out);
    } else if (
      /\.(css|tsx?)$/.test(e.name) &&
      !/\.(test|d)\.tsx?$/.test(e.name) &&
      !rel.startsWith('lib/i18n/resources')
    ) {
      out.push(rel);
    }
  }
  return out;
}

describe('deleted tokens stay deleted', () => {
  const sources = ['app', 'components', 'features', 'hooks', 'lib', 'stores']
    .flatMap((d) => walkSource(d))
    .filter((f) => f !== 'lib/prepaint/generated.ts' && f !== 'app/routeTree.gen.ts');

  it('scans the tree at all', () => {
    expect(sources.length).toBeGreaterThan(1500);
    expect(sources).toContain('app/globals/tokens-themes.css');
  });

  it(
    'nothing reads a deleted token or a utility built on one',
    () => {
      const offenders: string[] = [];
      for (const file of sources) {
        const src = readFileSync(join(ROOT, file), 'utf8');
        // Every removed name holds `-site`; a file without it needs no comment stripping.
        const hit = src.includes('-site') ? REMOVED_TOKEN.exec(code(file, src)) : null;
        if (hit) offenders.push(`${file}: ${hit[0]}`);
      }
      expect(
        offenders,
        'These tokens were deleted on 2026-11-11 and are defined nowhere: use --site-surface, --site-text, ' +
          '--site-text-muted or --site-bg-subtle, or give a shadow or a glass surface its own token under a new name.',
      ).toEqual([]);
    },
    60_000,
  );
});

describe('the palette baseline for the two token lint rules', () => {
  it('lists only files that exist', () => {
    const missing = Object.keys(PALETTE_BASELINE).filter((f) => !existsSync(join(ROOT, f)));
    expect(missing, 'Remove these from PALETTE_BASELINE (design-scope.js).').toEqual([]);
  });

  it('lists only files that still break a rule', () => {
    // Over-approximates a class string with the whole file, so it can only miss a stale entry, never invent one.
    const clean = Object.keys(PALETTE_BASELINE).filter((f) => {
      const src = readFileSync(join(ROOT, f), 'utf8');
      return !new RegExp(PALETTE_PATTERN).test(src) && !new RegExp(RADIUS_PATTERN).test(src);
    });
    expect(clean, 'These files are clean: remove them from PALETTE_BASELINE (design-scope.js).').toEqual([]);
  });

  it('gives a reason for every entry', () => {
    const unnamed = Object.entries(PALETTE_BASELINE).filter(([, why]) => String(why).trim().length < 8);
    expect(unnamed).toEqual([]);
  });
});
