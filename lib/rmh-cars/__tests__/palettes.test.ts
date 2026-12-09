// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { MODEL_SLUGS } from '../site';

/**
 * Pins the one site group of RMH Cars (`.rmhc-root .rmhc-pg`, the --pg-* values every page and both apps share) and the
 * seven livery colours at WCAG AA: text pairs at 4.5:1 and control boundaries at 3:1. Change a value in rmh-cars.css
 * without checking it and this fails.
 */
const css = readFileSync(new URL('../../../components/rmh-cars/rmh-cars.css', import.meta.url), 'utf8');

function vars(selector: string, prefix: string): Record<string, string> {
  const at = css.indexOf(`${selector} {`);
  if (at < 0) throw new Error(`no block for ${selector}`);
  const body = css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
  const out: Record<string, string> = {};
  for (const m of body.matchAll(new RegExp(`--${prefix}-([a-z-]+):\\s*(#[0-9a-fA-F]{6})\\s*;`, 'g'))) out[m[1]!] = m[2]!;
  return out;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

const TEXT = 4.5;
const BOUNDARY = 3;
const p = vars('.rmhc-root .rmhc-pg', 'pg');

describe('the site group', () => {
  it('ink and muted read on the lacquer ground and on the panel', () => {
    for (const ground of [p.bg!, p.panel!]) {
      expect(contrast(p.ink!, ground)).toBeGreaterThanOrEqual(TEXT);
      expect(contrast(p.muted!, ground)).toBeGreaterThanOrEqual(TEXT);
    }
  });

  it('the gilt line and the resting control line are visible boundaries on the ground', () => {
    expect(contrast(p.accent!, p.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
    expect(contrast(p.line!, p.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
  });

  it('the claret fill holds its ink and stands off the ground', () => {
    expect(contrast(p['fill-ink']!, p.fill!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p['accent-ink']!, p.fill!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.ink!, p.board!)).toBeGreaterThanOrEqual(TEXT);
  });

  it('the status colours read as type on the ground and the panel', () => {
    for (const ground of [p.bg!, p.panel!]) {
      expect(contrast(p.ok!, ground)).toBeGreaterThanOrEqual(TEXT);
      expect(contrast(p.danger!, ground)).toBeGreaterThanOrEqual(TEXT);
    }
  });

  it('the buff paper holds its ink, its muted text, its claret and the stamp', () => {
    expect(contrast(p['paper-ink']!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p['paper-muted']!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p['paper-claret']!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.stamp!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p['paper-line']!, p.paper!)).toBeGreaterThanOrEqual(BOUNDARY);
  });
});

describe('the seven liveries', () => {
  const all = vars('.rmhc-root', 'livery');

  it('names one livery per model', () => {
    expect(Object.keys(all).sort()).toEqual([...MODEL_SLUGS].sort());
  });

  for (const slug of MODEL_SLUGS) {
    it(`${slug}: ivory type reads on its panel, and the panel stands off the gilt line`, () => {
      expect(contrast(p.ink!, all[slug]!)).toBeGreaterThanOrEqual(TEXT);
      expect(contrast(p.accent!, all[slug]!)).toBeGreaterThanOrEqual(BOUNDARY);
    });
  }
});
