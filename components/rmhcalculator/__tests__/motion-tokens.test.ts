/**
 * The calculator's motion has one source with two spellings (spec docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md
 * section 6.1): the millisecond constants in `components/rmhcalculator/motion.ts`, which the plot and the run clock
 * read, and their CSS twins, the `--calc-t-*` and `--calc-stagger-*` custom properties in `styles/base.css`, which every
 * transition and keyframe reads. This test fails when a value changes on one side only, or a token is added on one
 * side without its twin.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CSS_TWINS } from '@/components/rmhcalculator/motion';
import { EASE } from '@/lib/motion';

const ROOT = process.cwd();
const strip = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const BASE = strip(readFileSync(join(ROOT, 'components/rmhcalculator/styles/base.css'), 'utf8'));
const THEMES = strip(readFileSync(join(ROOT, 'app/globals/tokens-themes.css'), 'utf8'));

/** Every `--calc-t-*` and `--calc-stagger-*` declaration in base.css, in milliseconds. */
function cssDurations(): Record<string, number> {
  const out: Record<string, number> = {};
  for (const m of BASE.matchAll(/(--calc-(?:t|stagger)-[\w-]+)\s*:\s*([^;]+);/g)) {
    const v = m[2].trim();
    const n = /^([\d.]+)(ms|s)$/.exec(v);
    if (!n) throw new Error(`${m[1]} is not a plain duration: ${v}`);
    const ms = Number(n[1]) * (n[2] === 's' ? 1000 : 1);
    if (m[1] in out && out[m[1]] !== ms) throw new Error(`${m[1]} is declared twice with different values`);
    out[m[1]] = ms;
  }
  return out;
}

describe('calculator motion tokens', () => {
  const css = cssDurations();

  it('declares every motion.ts constant in base.css with the same value', () => {
    for (const [name, ms] of Object.entries(CSS_TWINS)) {
      expect(css[name], `${name} is missing from styles/base.css`).toBeDefined();
      expect(css[name], name).toBe(ms);
    }
  });

  it('has no CSS duration without its motion.ts twin', () => {
    expect(Object.keys(css).sort()).toEqual(Object.keys(CSS_TWINS).sort());
  });

  it('runs on the shared expo-out curve', () => {
    expect(BASE).toMatch(/--calc-ease:\s*var\(--ease-out-expo\);/);
    const token = /--ease-out-expo:\s*cubic-bezier\(([^)]+)\)/.exec(THEMES);
    if (!token) throw new Error('--ease-out-expo is missing from app/globals/tokens-themes.css');
    expect(token[1].split(',').map(Number)).toEqual([...EASE.outExpo]);
  });
});
