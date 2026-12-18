import { describe, expect, it } from 'vitest';
import {
  LEGAL_LINKS,
  getAdvanced,
  getBuildSpecs,
  getBundleSpecs,
  getDeploySteps,
  getMeasure,
  getMilestones,
  getOptFaq,
  getRenderSpecs,
  type T,
} from './optimization-data';
import { getOptParts } from './optimization-parts';
import { getBuildtime, getRuntime, getStats } from './optimization-runtime-data';

/** A stand-in for `t` that answers with each call's English default, as the page does before a catalogue loads. */
const t = ((_key: string, opts: { defaultValue: string }) => opts.defaultValue) as unknown as T;

const unique = (xs: string[]) => new Set(xs).size === xs.length;

describe('optimization page data', () => {
  it('has content in every list', () => {
    for (const list of [
      getRuntime(t),
      getStats(t),
      getBuildtime(t),
      getMilestones(t),
      getAdvanced(t),
      getRenderSpecs(t),
      getBundleSpecs(t),
      getBuildSpecs(t),
      getDeploySteps(t),
      getMeasure(t),
      getOptFaq(t),
      getOptParts(t),
      LEGAL_LINKS,
    ]) {
      expect(list.length).toBeGreaterThan(0);
    }
  });

  it('uses unique React keys within each list', () => {
    expect(unique(getRuntime(t).map((p) => p.title))).toBe(true);
    expect(unique(getStats(t).map((s) => s.label))).toBe(true);
    expect(unique(getBuildtime(t).map((f) => f.title))).toBe(true);
    expect(unique(getMilestones(t).map((m) => m.metric))).toBe(true);
    expect(unique(getAdvanced(t).map((a) => a.title))).toBe(true);
    for (const specs of [getRenderSpecs(t), getBundleSpecs(t), getBuildSpecs(t)]) {
      expect(unique(specs.map((s) => s.term))).toBe(true);
    }
    expect(unique(getDeploySteps(t).map((s) => s.title))).toBe(true);
    expect(unique(getMeasure(t).map((m) => m.id))).toBe(true);
    expect(unique(getOptFaq(t).map((f) => f.q))).toBe(true);
    expect(unique(getOptParts(t).map((p) => p.id))).toBe(true);
    expect(unique(LEGAL_LINKS.map((l) => l.href))).toBe(true);
  });
});
