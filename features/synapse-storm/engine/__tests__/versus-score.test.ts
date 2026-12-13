/**
 * Synapse Storm versus: a client's score report is bounded by time (`checkVersusReport`).
 *
 * The properties: a huge final score straight after the start is refused; a jump after five seconds of silence is
 * bounded by the silence, not waved through; the whole score is capped by the time the match has run; malformed and
 * decreasing reports are refused; an honest pace is accepted.
 */
import { describe, expect, it } from 'vitest';
import {
  checkVersusReport,
  SS_MAX_SCORE_PER_SECOND,
  SS_SCORE_RATE_LIMIT,
  type SSAcceptedReport,
} from '@features/synapse-storm/engine/versus-score';

const START = 1_000_000;
const fresh = (over: Partial<SSAcceptedReport> = {}): SSAcceptedReport => ({
  score: 0,
  maxCombo: 0,
  puzzlesSolved: 0,
  puzzlesMissed: 0,
  lastUpdateAt: START,
  lastScore: 0,
  ...over,
});

describe('checkVersusReport', () => {
  it('refuses a two-billion final score sent as the match starts', () => {
    const verdict = checkVersusReport(fresh(), { score: 2_000_000_000, puzzlesSolved: 9999 }, START, START + 100);
    expect(verdict.ok).toBe(false);
  });

  it('bounds a jump after five seconds of silence by the silence', () => {
    const before = fresh({ score: 20_000, lastScore: 20_000, lastUpdateAt: START + 60_000 });
    const now = START + 66_000;
    // Six seconds of silence buys two windows, not an unbounded jump.
    expect(checkVersusReport(before, { score: 20_000 + 2 * SS_SCORE_RATE_LIMIT }, START, now).ok).toBe(true);
    expect(checkVersusReport(before, { score: 20_000 + 2 * SS_SCORE_RATE_LIMIT + 1 }, START, now)).toEqual({
      ok: false,
      reason: 'rate',
    });
  });

  it('caps the whole score by the time the match has run', () => {
    // Frequent small reports each pass the per-report rule, but not past the match-time ceiling.
    const before = fresh({ score: 31_000, lastScore: 31_000, lastUpdateAt: START + 9_000 });
    const now = START + 10_000;
    const ceiling = SS_SCORE_RATE_LIMIT + SS_MAX_SCORE_PER_SECOND * 10;
    expect(checkVersusReport(before, { score: ceiling }, START, now).ok).toBe(true);
    expect(checkVersusReport(before, { score: ceiling + 1 }, START, now)).toEqual({ ok: false, reason: 'ceiling' });
  });

  it('refuses malformed, negative and decreasing reports', () => {
    const before = fresh({ score: 500, lastScore: 500 });
    for (const payload of [{ score: -1 }, { score: 1.5 }, { score: '900' }, { puzzlesSolved: -3 }, { puzzlesMissed: 0.5 }]) {
      expect(checkVersusReport(before, payload, START, START + 2_000).ok).toBe(false);
    }
    expect(checkVersusReport(before, { score: 400 }, START, START + 2_000)).toEqual({ ok: false, reason: 'decrease' });
  });

  it('accepts an honest pace and keeps the best combo', () => {
    const before = fresh({ score: 3_000, lastScore: 3_000, maxCombo: 7, puzzlesSolved: 4, lastUpdateAt: START + 4_000 });
    const verdict = checkVersusReport(
      before,
      { score: 4_200, maxCombo: 3, puzzlesSolved: 5, puzzlesMissed: 1 },
      START,
      START + 6_000,
    );
    expect(verdict).toEqual({ ok: true, score: 4_200, maxCombo: 7, puzzlesSolved: 5, puzzlesMissed: 1 });
  });
});
