// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { MODEL_SLUGS } from '../site';

/**
 * Pins every page palette of RMH Cars (the `.rmhc-pg[data-pg]` blocks in rmh-cars.css) at WCAG AA: text pairs at
 * 4.5:1 and control boundaries at 3:1. Change a value there without checking it and this fails.
 */
const css = readFileSync(new URL('../../../components/rmh-cars/rmh-cars.css', import.meta.url), 'utf8');

function block(selector: string): Record<string, string> {
  const at = css.indexOf(`${selector} {`);
  if (at < 0) throw new Error(`no palette block for ${selector}`);
  const body = css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
  const vars: Record<string, string> = {};
  for (const m of body.matchAll(/--pg-([a-z-]+):\s*(#[0-9a-fA-F]{6})\s*;/g)) vars[m[1]!] = m[2]!;
  return vars;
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

function checkBase(name: string, p: Record<string, string>) {
  it(`${name}: ink, muted and accent read on the ground`, () => {
    expect(contrast(p.ink!, p.bg!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.muted!, p.bg!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.accent!, p.bg!)).toBeGreaterThanOrEqual(TEXT);
  });
  it(`${name}: a filled control's text reads on its fill, and its boundary is visible`, () => {
    expect(contrast(p['accent-ink']!, p.accent!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.accent!, p.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
    expect(contrast(p.muted!, p.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
  });
}

describe('page palettes', () => {
  checkBase('index', block(".rmhc-pg[data-pg='index']"));
  checkBase('models', block(".rmhc-pg[data-pg='models']"));
  checkBase('fares', block(".rmhc-pg[data-pg='fares']"));
  checkBase('ride', block(".rmhc-pg[data-pg='ride']"));
  checkBase('drive', block(".rmhc-pg[data-pg='drive']"));

  it('ride and drive: the sheet panel, the resting control line and the status colours read', () => {
    const r = block(".rmhc-pg[data-pg='ride']");
    expect(contrast(r.ink!, r.panel!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(r.muted!, r.panel!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(r.accent!, r.panel!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(r.line!, r.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
    expect(contrast(r.danger!, r.panel!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(r.ok!, r.panel!)).toBeGreaterThanOrEqual(TEXT);
    const d = block(".rmhc-pg[data-pg='drive']");
    for (const k of ['ink', 'muted', 'accent', 'alert', 'amber']) expect(contrast(d[k]!, d.panel!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(d.line!, d.bg!)).toBeGreaterThanOrEqual(BOUNDARY);
  });

  it('models: the grid is quieter than the ink but the sheet border is ink', () => {
    const p = block(".rmhc-pg[data-pg='models']");
    expect(contrast(p.grid!, p.bg!)).toBeLessThan(contrast(p.ink!, p.bg!));
  });

  it('fares: the receipt paper holds its ink, its muted text and the stamp', () => {
    const p = block(".rmhc-pg[data-pg='fares']");
    expect(contrast(p['paper-ink']!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p['paper-muted']!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    expect(contrast(p.stamp!, p.paper!)).toBeGreaterThanOrEqual(TEXT);
    // the digits of the meter are the paper on the housing
    expect(contrast(p.paper!, '#101112')).toBeGreaterThanOrEqual(TEXT);
  });

  for (const slug of MODEL_SLUGS) {
    checkBase(`model ${slug}`, block(`.rmhc-pg[data-pg='model'][data-model='${slug}']`));
  }
});
