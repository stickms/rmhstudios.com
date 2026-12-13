import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { IZHIKEVICH_KINDS } from '@/lib/adaptive-intelligence/neuro';
import {
  hhGates,
  hhGating,
  izhikevichPhase,
  rateFixedPoints,
  rateTrace,
  twoCompartmentRheobase,
  twoCompartmentRun,
} from '@/lib/adaptive-intelligence/neuro-sheet';
import { buildChannels, scopePath } from '../rack';
import { MODEL_IDS, isModelId } from '@/lib/adaptive-intelligence/models';
import { AI_PAGES, pageFor } from '../registry';

describe('the datasheet curves come from the equations', () => {
  it('Hodgkin-Huxley steady states have the textbook limits', () => {
    const lo = hhGating(-80);
    const hi = hhGating(40);
    expect(lo.mInf).toBeLessThan(0.05);
    expect(hi.mInf).toBeGreaterThan(0.95);
    expect(lo.hInf).toBeGreaterThan(0.5);
    expect(hi.hInf).toBeLessThan(0.05);
    expect(hi.nInf).toBeGreaterThan(0.9);
  });
  it('the gated HH run spikes under 10 uA/cm2 and stays at rest at 0', () => {
    expect(hhGates(10, 40).spikes.length).toBeGreaterThanOrEqual(2);
    expect(hhGates(0, 40).spikes.length).toBe(0);
  });
  it('the two-compartment rheobase is the current where the soma starts to fire', () => {
    const r = twoCompartmentRheobase();
    expect(r).toBeCloseTo(500, 0);
    expect(twoCompartmentRun(r * 0.9, 200).spikes.length).toBe(0);
    expect(twoCompartmentRun(r * 1.4, 200).spikes.length).toBeGreaterThan(0);
  });
  it('the rate model is bistable for moderate input and has one state at the extremes', () => {
    const mid = rateFixedPoints(0);
    expect(mid.length).toBe(3);
    expect(mid.filter((p) => p.stable).length).toBe(2);
    expect(rateFixedPoints(-10).length).toBe(1);
    expect(rateFixedPoints(20).length).toBe(1);
    const up = rateTrace(0, 100, 100);
    const down = rateTrace(0, 0, 100);
    expect(up.r.at(-1)!).toBeGreaterThan(down.r.at(-1)! + 20);
  });
  it('the Izhikevich phase plane keeps the nullclines in step with the parameters', () => {
    const p = izhikevichPhase(IZHIKEVICH_KINDS[0]!, 10, 100);
    expect(p.v.length).toBe(p.u.length);
    expect(p.uNullcline[0]![1]).toBeCloseTo(IZHIKEVICH_KINDS[0]!.b * p.uNullcline[0]![0], 6);
  });
});

describe('the rack', () => {
  const channels = buildChannels();
  it('has one channel per model, in catalogue order, with traces inside the screen', () => {
    expect(channels.map((c) => c.id)).toEqual([...MODEL_IDS]);
    for (const c of channels) {
      for (const l of c.lines) {
        const d = scopePath(l.x, l.y, c.lo, c.hi, c.window);
        const nums = d.match(/-?\d+(\.\d+)?/g)!.map(Number);
        expect(nums.length).toBeGreaterThan(20);
        expect(Math.min(...nums)).toBeGreaterThanOrEqual(0);
      }
    }
  });
});

describe('model ids and the registry', () => {
  it('validates the route param', () => {
    expect(isModelId('lif')).toBe(true);
    expect(isModelId('nonsense')).toBe(false);
    expect(isModelId('__proto__')).toBe(false);
  });
  it('the registry resolves every model address to the datasheet, and every page names one of three grounds', () => {
    for (const id of MODEL_IDS) {
      expect(pageFor(`/adaptive-intelligence/models/${id}`)?.page.id).toBe('model');
    }
    for (const p of AI_PAGES) expect(['paper', 'sheet', 'screen']).toContain(p.ground);
    expect(pageFor('/adaptive-intelligence/models')?.page.id).toBe('models');
    expect(pageFor('/adaptive-intelligence/nowhere')).toBeNull();
    expect(AI_PAGES.length).toBe(17);
    expect(pageFor('/adaptive-intelligence/credits')?.page.id).toBe('credits');
  });
  it('each page draws on the ground the registry gives it (Layout stamps that ground on the root)', () => {
    // The bar, the root and the document behind Safari's bars take their colour from the registry's ground, so it has
    // to equal the ground each page passes to AiPage. Two pages use a shorter id in AiPage.
    const alias: Record<string, string> = { neuro: 'neuromorphic', open: 'open-problems' };
    const dir = join(__dirname, '..', 'pages');
    const found: Record<string, string> = {};
    for (const f of readdirSync(dir).filter((n) => n.endsWith('.tsx'))) {
      const m = /<AiPage\s+id="([^"]+)"\s+ground="([^"]+)"/.exec(readFileSync(join(dir, f), 'utf8'));
      if (m) found[alias[m[1]!] ?? m[1]!] = m[2]!;
    }
    for (const p of AI_PAGES) expect([p.id, found[p.id]]).toEqual([p.id, p.ground]);
  });
});
