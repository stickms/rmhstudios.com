import { describe, expect, it } from 'vitest';
import { decodeReliable, ReliableWriter, SCORE_STATS, type ScoreRow } from './protocol';
import { ClientStringTable } from './string-table';

describe('the scores message', () => {
  it('carries dominations, the receiver’s own stats and when the map ends, with rows after it intact', () => {
    const row = (entity: number, more: Partial<ScoreRow> = {}): ScoreRow => ({
      entity,
      score: -2,
      kills: 1,
      deaths: 2,
      assists: 3,
      pingMs: 40,
      dominating: 0,
      ...more,
    });
    const rows = [row(1, { dominating: 4, stats: SCORE_STATS.map((_, i) => i * 100) }), row(2)];
    const w = new ReliableWriter().begin(7);
    w.scores(rows, 1800);
    const packet = decodeReliable(w.finish()!, new ClientStringTable());
    expect(packet?.messages).toEqual([{ kind: 'scores', rows, mapEndsAt: 1800 }]);
  });
});
