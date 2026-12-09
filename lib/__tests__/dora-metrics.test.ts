import { describe, expect, it } from 'vitest';
import { classifyJobs, computeDora, computePromotion, parsePromotionNotice, renderMarkdown } from '../../.github/scripts/dora-metrics.mjs';

const run = (conclusion: string, merged: string, finished: string) => ({
  conclusion,
  head_commit: {
    timestamp: merged,
  },
  updated_at: finished,
});

describe('delivery metrics', () => {
  it('computes frequency, lead time, failure rate and time to restore', () => {
    const metrics = computeDora(
      [
        run('success', '2026-10-01T00:00:00Z', '2026-10-01T00:06:00Z'),
        run('failure', '2026-10-02T00:00:00Z', '2026-10-02T00:05:00Z'),
        run('success', '2026-10-02T01:00:00Z', '2026-10-02T01:10:00Z'),
        run('cancelled', '2026-10-03T00:00:00Z', '2026-10-03T00:01:00Z'),
      ],
      10,
    );
    expect(metrics.deploys).toBe(2);
    expect(metrics.deploysPerDay).toBe(0.2);
    expect(metrics.changeFailureRate).toBeCloseTo(1 / 3, 2);
    expect(metrics.timeToRestoreMedianMin).toBe(65);
    expect(metrics.leadTimeMedianMin).toBe(10);
  });
  it('ignores a successful run that deployed nothing (docs/tests-only push)', () => {
    const metrics = computeDora(
      [
        run('failure', '2026-10-02T00:00:00Z', '2026-10-02T00:05:00Z'),
        { ...run('success', '2026-10-02T00:30:00Z', '2026-10-02T00:33:00Z'), shipped: false },
        run('success', '2026-10-02T01:00:00Z', '2026-10-02T01:10:00Z'),
      ],
      10,
    );
    // The skipped run is not a deploy, not a restore, and not a lead-time sample.
    expect(metrics.deploys).toBe(1);
    expect(metrics.changeFailureRate).toBe(0.5);
    expect(metrics.timeToRestoreMedianMin).toBe(65);
    expect(metrics.leadTimeMedianMin).toBe(10);
  });
  it('reports n/a instead of inventing numbers for an empty window', () => {
    const metrics = computeDora([], 30);
    expect(metrics.changeFailureRate).toBeNull();
    expect(renderMarkdown(metrics)).toContain('n/a');
  });
});

describe('image promotion rate', () => {
  const job = (name: string, conclusion: string) => ({ name, conclusion });

  it('tells a promoted release, a built one and a push that shipped nothing apart by their jobs', () => {
    expect(classifyJobs([job('build', 'skipped'), job('release-promoted', 'success')])).toEqual({ promoted: true });
    expect(classifyJobs([job('build', 'skipped'), job('release-promoted', 'failure')])).toEqual({ promoted: true });
    expect(classifyJobs([job('build', 'success'), job('release-promoted', 'skipped')])).toEqual({ promoted: false });
    expect(classifyJobs([job('build', 'skipped'), job('release-promoted', 'skipped')])).toEqual({ shipped: false });
    // Runs from before release-promoted existed.
    expect(classifyJobs([job('build', 'skipped')])).toEqual({ shipped: false });
    expect(classifyJobs([job('build', 'success')])).toEqual({ promoted: false });
    expect(classifyJobs([])).toEqual({});
  });

  it('reads the code from the changes job’s notice', () => {
    const notice = (message: string) => ({ annotation_level: 'notice', message });
    expect(parsePromotionNotice([notice('something else'), notice('promotion promoted=false certain=false code=catalogs reason=web was built with…')])).toEqual({
      promoted: false,
      certain: false,
      code: 'catalogs',
    });
    expect(parsePromotionNotice([notice('promotion promoted=maybe')])).toBeNull();
    expect(parsePromotionNotice(undefined)).toBeNull();
  });

  it('counts how often a release shipped the tested images, and why the others were built again', () => {
    const promotion = computePromotion([
      { promoted: true },
      { promoted: true },
      { promoted: false, promotionCode: 'catalogs' },
      { promoted: false, promotionCode: 'not-vouched' },
      { promoted: false, promotionCode: 'catalogs' },
      { promoted: false },
      { shipped: false },
    ]);
    expect(promotion).toEqual({
      releases: 6,
      promoted: 2,
      rate: 0.333,
      reasons: [
        ['catalogs', 2],
        ['not-vouched', 1],
        ['unknown', 1],
      ],
    });
    const markdown = renderMarkdown(computeDora([], 30), promotion);
    expect(markdown).toContain('2 of 6 releases');
    expect(markdown).toContain('| `catalogs` | 2 |');
    expect(computePromotion([]).rate).toBeNull();
    expect(renderMarkdown(computeDora([], 30))).not.toContain('Image promotion');
  });
});
