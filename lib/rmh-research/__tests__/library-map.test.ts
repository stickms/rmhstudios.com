/**
 * F7, the library map, on real OpenAlex records: the sleep library (16 works of Taheri et al. 2004's reference list,
 * with their own references and topics) and the humanities library (a paper on disability in late medieval Venice and
 * the works OpenAlex lists as related to it, most with no references held). The cap tests build their own nodes.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { GraphNode } from '../cosci/graph';
import {
  draftLibraryMap,
  finishLibraryMap,
  linksAmong,
  MAP_CANDIDATES,
  MAP_EDGES,
  MAP_SEEDS,
  roundRobin,
  SHARED_MIN,
} from '../cosci/library-map';
import { toGraphNode } from '../cosci/nodes.server';

const nodes = (name: string) =>
  (JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8')).results as Parameters<typeof toGraphNode>[0][]).map(toGraphNode);
const sleep = nodes('oa-foundations-seeds.json');
const venice = nodes('oa-venice-nodes.json');
const ids = (ns: readonly GraphNode[]) => ns.map((n) => n.row.id);

/** Eight sleep papers saved, the other eight offered as candidates from the foundations list. */
function sleepMap(saved: ReadonlySet<string> = new Set()) {
  const seeds = sleep.slice(0, 8);
  const cands = sleep.slice(8);
  const draft = draftLibraryMap(seeds, { foundations: cands.map((n) => ({ id: n.row.id })), citing: null, related: [] }, new Map(cands.map((n) => [n.row.id, n])));
  return { draft, map: finishLibraryMap(draft, saved, {}) };
}

function fake(id: string, refs: string[] = [], related: string[] = [], subfield: string | null = 'S'): GraphNode {
  return {
    row: { id, title: `Paper ${id}`, year: 2020, authors: [], venue: null, citedBy: 0 } as unknown as GraphNode['row'],
    refs,
    refsCapped: false,
    related,
    retracted: false,
    topic: subfield ? { id: 'T1', name: 'T', subfield, field: 'F' } : null,
  };
}

describe('links', () => {
  it('finds citations, shared references and related entries among real records, strongest kind first', () => {
    const { map } = sleepMap();
    const kinds = map.edges.map((e) => e.kind);
    expect(kinds).toContain('cites');
    expect(kinds).toContain('shared-refs');
    expect(kinds.indexOf('shared-refs')).toBeGreaterThan(kinds.lastIndexOf('cites'));
    const shared = map.edges.filter((e) => e.kind === 'shared-refs').map((e) => e.n);
    expect(shared.every((n) => n >= SHARED_MIN)).toBe(true);
    expect(shared).toEqual([...shared].sort((a, b) => b - a));
  });

  it('draws a citation from the citing paper to the cited one, as OpenAlex holds it', () => {
    const { map } = sleepMap();
    for (const e of map.edges.filter((x) => x.kind === 'cites')) {
      const from = sleep.find((n) => n.row.id === map.nodes[e.a]!.id)!;
      expect(from.refs).toContain(map.nodes[e.b]!.id);
    }
  });

  it('links the humanities library by related lists, and says it leans on them', () => {
    const seeds = venice.slice(0, 4);
    const rest = venice.slice(4);
    const draft = draftLibraryMap(seeds, { foundations: [], citing: [], related: rest.map((n) => ({ id: n.row.id })) }, new Map(rest.map((n) => [n.row.id, n])));
    const map = finishLibraryMap(draft, new Set(), {});
    expect(map.edges.filter((e) => e.kind === 'related').length).toBeGreaterThan(0);
    expect(map.edges.every((e) => e.kind !== 'related' || map.nodes[e.a]!.mine)).toBe(true);
    expect(map.citationShare).toBeLessThan(0.2);
  });

  it('counts a reference listed twice once', () => {
    const edges = linksAmong([fake('W1', ['W2', 'W2']), fake('W2')], new Set(['W1']));
    expect(edges.filter((e) => e.kind === 'cites')).toHaveLength(1);
  });
});

describe('groups and order', () => {
  it('groups by subfield, largest first, and keeps each group together', () => {
    const { map } = sleepMap();
    expect(map.groups.map((g) => g.size)).toEqual([...map.groups.map((g) => g.size)].sort((a, b) => b - a));
    expect(map.groups.reduce((s, g) => s + g.size, 0)).toBe(map.nodes.length);
    const order = map.nodes.map((n) => n.group);
    expect(order).toEqual([...order].sort((a, b) => a - b));
    // Two subfields hold four papers each; a tie goes by name.
    expect(map.groups.slice(0, 2)).toEqual([
      { name: 'Cognitive Neuroscience', size: 4 },
      { name: 'Experimental and Cognitive Psychology', size: 4 },
    ]);
  });

  it('puts papers with no topic last, under no name', () => {
    const draft = draftLibraryMap([fake('W1', [], [], null), fake('W2'), fake('W3')], { foundations: [], citing: null, related: [] }, new Map());
    const map = finishLibraryMap(draft, new Set(), {});
    expect(map.groups.at(-1)).toEqual({ name: null, size: 1 });
    expect(map.nodes.at(-1)!.id).toBe('W1');
  });

  it("marks the member's papers and names them as the lists do", () => {
    const { draft } = sleepMap();
    const map = finishLibraryMap(draft, new Set(), { [sleep[0]!.row.id]: 'Mine 2004' });
    expect(map.nodes.filter((n) => n.mine).map((n) => n.id).sort()).toEqual(ids(sleep.slice(0, 8)).sort());
    expect(map.nodes.find((n) => n.id === sleep[0]!.row.id)!.label).toBe('Mine 2004');
  });
});

describe('what the member has saved elsewhere', () => {
  it('is dropped from the candidates, with its links, after the draft', () => {
    const gone = sleep[9]!.row.id;
    const { draft } = sleepMap();
    const before = finishLibraryMap(draft, new Set(), {});
    const after = finishLibraryMap(draft, new Set([gone]), {});
    expect(before.nodes.map((n) => n.id)).toContain(gone);
    expect(after.nodes.map((n) => n.id)).not.toContain(gone);
    expect(after.nodes).toHaveLength(before.nodes.length - 1);
    expect(after.edges.every((e) => e.a < after.nodes.length && e.b < after.nodes.length)).toBe(true);
  });
});

describe('caps', () => {
  it('takes candidates in turn from the three lists, skipping repeats', () => {
    expect(roundRobin([[{ id: 'a' }, { id: 'b' }], [{ id: 'a' }, { id: 'c' }], [{ id: 'd' }]], 10, new Set(['d']))).toEqual(['a', 'c', 'b']);
    expect(roundRobin([[{ id: 'a' }, { id: 'b' }], [{ id: 'c' }]], 2, new Set())).toEqual(['a', 'c']);
  });

  it('holds at most 30 of the member\'s papers, 30 candidates and 400 links', () => {
    const all = Array.from({ length: 90 }, (_, i) => `W${1000 + i}`);
    // Every paper cites every other: far more links than the cap.
    const seedNodes = all.slice(0, 40).map((id) => fake(id, all));
    const cands = all.slice(40).map((id) => fake(id, all));
    const draft = draftLibraryMap(seedNodes, { foundations: cands.map((n) => ({ id: n.row.id })), citing: null, related: [] }, new Map(cands.map((n) => [n.row.id, n])));
    const map = finishLibraryMap(draft, new Set(), {});
    expect(map.nodes.filter((n) => n.mine)).toHaveLength(MAP_SEEDS);
    expect(map.nodes.filter((n) => !n.mine)).toHaveLength(MAP_CANDIDATES);
    expect(map.edges).toHaveLength(MAP_EDGES);
    expect(map.edgesCapped).toBe(true);
    // Saving ten candidates elsewhere still leaves a full map: the draft keeps a spare ten.
    const saved = new Set(draft.candidates.slice(0, 10));
    expect(finishLibraryMap(draft, saved, {}).nodes.filter((n) => !n.mine)).toHaveLength(MAP_CANDIDATES);
  });
});
