/**
 * F7, how saved papers connect: the counts on real OpenAlex records. The sleep library is the 16 works of Taheri et
 * al. 2004's reference list that OpenAlex returned with their own references (fixtures/cosci/oa-foundations-seeds.json).
 * The humanities library is a 2025 paper on disability in late medieval Venice and the works OpenAlex lists as related
 * to it (fixtures/cosci/oa-venice-nodes.json), most of which OpenAlex holds no references for.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { candidateLists, citingCounts, countAcross, MIN_SEEDS, topCounted, topPairs } from '../cosci/connections';
import { toGraphNode } from '../cosci/nodes.server';

const nodes = (name: string) =>
  (JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8')).results as Parameters<typeof toGraphNode>[0][]).map(toGraphNode);
const sleep = nodes('oa-foundations-seeds.json');
const venice = nodes('oa-venice-nodes.json');

describe('foundations', () => {
  it('lists works several saved papers cite, most first', () => {
    const { foundations } = candidateLists(sleep, null, new Set());
    expect(foundations.slice(0, 3).map((c) => [c.id, c.seeds.length])).toEqual([
      ['W2139826323', 5],
      ['W802254', 4],
      ['W2151482188', 4],
    ]);
    expect(foundations.every((c) => c.seeds.length >= MIN_SEEDS)).toBe(true);
  });

  it('leaves out what the member has saved, and the saved papers themselves', () => {
    const { foundations } = candidateLists(sleep, null, new Set(['W2139826323']));
    expect(foundations.map((c) => c.id)).not.toContain('W2139826323');
    const seedIds = new Set(sleep.map((n) => n.row.id));
    expect(foundations.some((c) => seedIds.has(c.id))).toBe(false);
  });

  it('counts a seed naming a work twice once', () => {
    const counts = countAcross(
      [
        { seed: 'W1', ids: ['W9', 'W9'] },
        { seed: 'W2', ids: ['W9'] },
      ],
      new Set(),
    );
    expect(counts.get('W9')).toEqual(['W1', 'W2']);
    expect(topCounted(new Map([['W9', ['W1']]]))).toEqual([]);
  });
});

describe('related to several, where references are thin', () => {
  it('works from OpenAlex related lists alone in the humanities', () => {
    expect(venice.filter((n) => n.refs.length === 0).length).toBeGreaterThanOrEqual(6);
    const { foundations, related } = candidateLists(venice, null, new Set());
    expect(foundations).toEqual([]);
    expect(related[0]).toMatchObject({ id: 'W4246351195' });
    expect(related[0]!.seeds).toHaveLength(6);
  });
});

describe('citing several', () => {
  it('counts each citer once, exactly, however the seeds were chunked', () => {
    const seeds = new Set(['W1', 'W2', 'W3']);
    const chunkA = [{ id: 'W10', refs: ['W1', 'W2', 'W3', 'W1'] }];
    const chunkB = [{ id: 'W10', refs: ['W1', 'W2', 'W3'] }, { id: 'W11', refs: ['W3'] }];
    const counts = citingCounts([...chunkA, ...chunkB], seeds, new Set());
    expect(counts.get('W10')).toEqual(['W1', 'W2', 'W3']);
    expect(topCounted(counts).map((c) => c.id)).toEqual(['W10']);
  });

  it('is skipped as null when the citers were not read', () => {
    expect(candidateLists(sleep, null, new Set()).citing).toBeNull();
  });
});

describe('pairs', () => {
  it('names the saved pairs sharing the most references', () => {
    const pairs = topPairs(sleep);
    expect(pairs[0]).toMatchObject({ a: 'W13109001', b: 'W2084451542', shared: 13 });
    expect(pairs[0]!.jaccard).toBeGreaterThan(0);
    expect(pairs.every((p, i) => i === 0 || p.shared <= pairs[i - 1]!.shared)).toBe(true);
  });

  it('finds none where references are thin', () => {
    expect(topPairs(venice).every((p) => p.shared >= MIN_SEEDS)).toBe(true);
  });
});
