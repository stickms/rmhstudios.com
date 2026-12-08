import { describe, expect, it } from 'vitest';
import { CLIMB_STAGES, nextStage, rungNumber, stageLabel } from './stages';

describe('stages', () => {
  it('moves one rung at a time and stops at the ends', () => {
    expect(nextStage('applied', 1)).toBe('networking');
    expect(nextStage('applied', -1)).toBe('planning');
    expect(nextStage('offer', 1)).toBeNull();
    expect(nextStage('not_applied', -1)).toBeNull();
  });
  it('does not move a card that is off the ladder', () => {
    expect(nextStage('rejected', 1)).toBeNull();
    expect(nextStage('withdrawn', -1)).toBeNull();
  });
  it('numbers the bays from the bottom, offer on top', () => {
    expect(rungNumber('not_applied')).toBe(1);
    expect(rungNumber('offer')).toBe(CLIMB_STAGES.length);
    expect(rungNumber('rejected')).toBe(0);
  });
  it('names a stage, and falls back to the raw value for an unknown one', () => {
    const t = ((_k: string, o: { defaultValue: string }) => o.defaultValue) as never;
    expect(stageLabel(t, 'final_round')).toBe('Final round');
    expect(stageLabel(t, 'zzz')).toBe('zzz');
  });
});
