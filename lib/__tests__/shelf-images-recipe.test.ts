import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { check } from '../../scripts/shelf-images/cli';
import { describeChanges, outputFile, validateRecipes } from '../../scripts/shelf-images/recipe';

const good = () => ({
  id: 'plate',
  source: 'public/demo/plate-src.jpg',
  width: 1280,
  steps: [
    { op: 'crop', focus: [0.5, 0.4], aspect: '4:5' },
    { op: 'resize', width: 1280 },
    { op: 'duotone', shadow: '#1c1410', highlight: '#e3cf9f' },
    { op: 'grain', amount: 0.12 },
  ],
  outputs: [{ path: 'public/demo/plate', widths: [640, 1280] }],
});

describe('recipe validation', () => {
  it('accepts a well-formed recipe and fills defaults', () => {
    const [r] = validateRecipes([good()]);
    expect(r?.seed).toBe(1);
    expect(r?.steps[3]).toMatchObject({ op: 'grain', amount: 0.12, size: 1.2 });
  });

  it('fills the print-standard defaults of the screens, the cut-out and the leak', () => {
    const r = good();
    r.steps.push(
      { op: 'halftone' } as never,
      { op: 'engraving' } as never,
      { op: 'cutout', shadow: {} } as never,
      { op: 'lightLeak', stops: ['#ffd9a0', '#f08a3a'], blend: 'screen', opacity: 0.4 } as never,
    );
    const [v] = validateRecipes([r]);
    expect(v?.steps[4]).toMatchObject({ op: 'halftone', cells: 140, mode: 'mono', angle: 45, angles: [15, 75, 0, 45], gain: 0.1, ss: 3 });
    expect(v?.steps[5]).toMatchObject({ op: 'engraving', lines: 180, crossFrom: 0.78, ss: 3 });
    expect(v?.steps[6]).toMatchObject({ op: 'cutout', tolerance: 32, keepLargest: true, shadow: { opacity: 0.35 } });
  });

  it('refuses a saturated red light leak', () => {
    const r = good();
    r.steps.push({ op: 'lightLeak', stops: ['#ff1a1a', '#ffb347'], blend: 'screen' } as never);
    expect(() => validateRecipes([r])).toThrow(/not saturated red/);
  });

  it('rejects a file that is not an array', () => {
    expect(() => validateRecipes({})).toThrow(/array/);
  });

  it('names an unknown step, a bad colour and a missing parameter', () => {
    const bad = good();
    bad.steps.push({ op: 'sparkle' } as never);
    expect(() => validateRecipes([bad])).toThrow(/steps/);
    const colour = good();
    (colour.steps[2] as { shadow: string }).shadow = 'brown';
    expect(() => validateRecipes([colour])).toThrow(/colour must be/);
    const noSize = good();
    noSize.steps[1] = { op: 'resize' } as never;
    expect(() => validateRecipes([noSize])).toThrow(/width or a height/);
  });

  it('needs a resize before any step measured in pixels', () => {
    const r = good();
    r.steps = [{ op: 'grain', amount: 0.1 } as never, { op: 'resize', width: 800 } as never];
    expect(() => validateRecipes([r])).toThrow(/needs a resize step before it/);
  });

  it('keeps outputs under public/ or features/, with no repeats', () => {
    const r = good();
    r.outputs = [{ path: '../elsewhere/plate', widths: [640] }];
    expect(() => validateRecipes([r])).toThrow(/output path/);
    const dup = good();
    dup.outputs = [{ path: 'public/demo/plate', widths: [640, 640] }];
    expect(() => validateRecipes([dup])).toThrow(/repeats a width/);
  });

  it('rejects duplicate ids and unknown keys', () => {
    expect(() => validateRecipes([good(), good()])).toThrow(/duplicate id/);
    const extra = { ...good(), colour: 'red' };
    expect(() => validateRecipes([extra])).toThrow();
  });

  it('writes the Changes column from the steps', () => {
    const [r] = validateRecipes([good()]);
    const text = describeChanges(r!, r!.outputs[0]!);
    expect(text).toContain('cropped, resized, duotone #1c1410/#e3cf9f, grain 0.12');
    expect(text).toContain('AVIF, WEBP, JPEG');
  });

  it('names outputs with the width only when there are several', () => {
    expect(outputFile({ path: 'public/a/b', widths: [640] }, 640, 'webp')).toBe('public/a/b.webp');
    expect(outputFile({ path: 'public/a/b', widths: [640, 1280] }, 640, 'avif')).toBe('public/a/b-640.avif');
  });
});

describe('shelf:check', () => {
  it('passes on the repository as committed', () => {
    expect(check().problems).toEqual([]);
  });

  it('reports a missing output and a missing CREDITS row, and passes when both exist', () => {
    const root = mkdtempSync(join(tmpdir(), 'shelf-check-'));
    try {
      const dir = join(root, 'public', 'demo');
      mkdirSync(dir, { recursive: true });
      const recipe = join(dir, 'images.recipes.json');
      const r = good();
      r.outputs = [{ path: 'public/demo/plate', widths: [640] }];
      writeFileSync(recipe, JSON.stringify([r]));
      const first = check(root, [recipe]).problems.join('\n');
      expect(first).toContain('missing output');
      expect(first).toContain('has no row');
      for (const ext of ['avif', 'webp', 'jpg']) writeFileSync(join(dir, `plate.${ext}`), 'x');
      writeFileSync(
        join(dir, 'CREDITS.md'),
        '| File | Source | Author | Licence | Link | Taken | Changes |\n| - | - | - | - | - | - | - |\n' +
          '| `plate.{avif,webp,jpg}` | Cleveland | A. Maker | CC0 1.0 | https://example.org/a | 2026-12-07 | cropped |\n',
      );
      expect(check(root, [recipe]).problems).toEqual([]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
