import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  cocitationCounts,
  foldTwins,
  jaccard,
  labelAll,
  labelOf,
  linkSignals,
  rankRows,
  sharedRefs,
  topCocited,
  type GraphNode,
} from '../cosci/graph';
import { toGraphNode } from '../cosci/nodes.server';
import type { ExplainedRow } from '../cosci/signals';
import type { RawWork } from '../scholar/openalex.server';
import type { WorkSummary } from '../scholar/types';

type RawNode = RawWork & { referenced_works?: string[] | null };
const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));
/** The three best-ranked rows of Taheri 2004's related list, counted against its 39 references (OpenAlex, CC0, read 13 Dec 2026). */
const TOP_THREE = [
  { id: 'W1964615628', title: 'Short Sleep Duration is Associated with Reduced Leptin Levels and Increased Adiposity: Results from the Québec Family Study', year: 2007, citedBy: 568, sharedRefs: 14, citesSeed: true },
  { id: 'W2044379606', title: 'Sleep, Appetite, and Obesity—What Is the Link?', year: 2004, citedBy: 61, sharedRefs: 5, citesSeed: true },
  { id: 'W1972925546', title: 'Short Sleep Duration, Glucose Dysregulation and Hormonal Regulation of Appetite in Men and Women', year: 2012, citedBy: 230, sharedRefs: 2, citesSeed: true },
];
const seed = toGraphNode(fixture('oa-work-taheri.json') as RawNode);
const related: GraphNode[] = (fixture('oa-related-rows.json').results as RawNode[]).map(toGraphNode);
const byId = new Map(related.map((n) => [n.row.id, n]));

function relatedRows(): ExplainedRow[] {
  const labels = labelAll(related.map((n) => n.row));
  return related.map((n, i) => ({
    work: n.row,
    label: labels[i]!,
    signals: [{ kind: 'related' as const }, ...linkSignals(seed, n)],
    saved: false,
  }));
}

function row(id: string, over: Partial<WorkSummary> = {}): WorkSummary {
  return {
    id,
    title: `Untitled ${id}`,
    year: 2020,
    date: null,
    type: 'article',
    venue: null,
    authors: [],
    moreAuthors: false,
    citedBy: 0,
    field: null,
    ids: { openalex: id, doi: null, pmid: null, pmcid: null, arxiv: null },
    locations: { pdfUrl: null, landingUrl: null, isOpenAccess: false, oaStatus: null, readable: false },
    source: 'openalex',
    ...over,
  };
}

describe('the Taheri 2004 records (OpenAlex, read 13 Dec 2026)', () => {
  it('reads the seed: 39 references, 10 related works, Neuroscience', () => {
    expect(seed.row.id).toBe('W2130357926');
    expect(seed.refs).toHaveLength(39);
    expect(seed.refsCapped).toBe(false);
    expect(seed.related).toHaveLength(10);
    expect(seed.row.field?.name).toBe('Neuroscience');
    expect(seed.related).not.toContain(seed.row.id);
  });

  it('couples Taheri 2004 and Chaput 2007 on 14 shared references, Jaccard 0.26', () => {
    const chaput = byId.get('W1964615628')!;
    expect(chaput.refs).toHaveLength(29);
    expect(sharedRefs(seed.refs, chaput.refs)).toBe(14);
    expect(jaccard(seed.refs, chaput.refs)).toBeCloseTo(14 / 54, 4);
    expect(jaccard(seed.refs, chaput.refs).toFixed(2)).toBe('0.26');
  });

  it('ranks the related list by references in common, then a direct citation, then field, then citations', () => {
    const ranked = rankRows(relatedRows(), 'shared-refs');
    expect(ranked.slice(0, 3).map((r) => r.work.id)).toEqual(TOP_THREE.map((r) => r.id));
    // Two rows share 2 references: the one that cites the seed (and is in its field) goes first.
    const twos = ranked.filter((r) => r.signals.some((s) => s.kind === 'shared-refs' && s.n === 2)).map((r) => r.work.id);
    expect(twos).toEqual(['W1972925546', 'W2894633600']);
  });

  it('ranks the top three rows as recorded', () => {
    const ranked = rankRows(relatedRows(), 'shared-refs');
    expect(seed.refs).toHaveLength(39);
    expect({ resolved: related.length, asked: seed.related.length }).toEqual({ resolved: 9, asked: 10 });
    TOP_THREE.forEach((ex, i) => {
      const r = ranked[i]!;
      expect(r.work.title).toBe(ex.title);
      expect(r.work.year).toBe(ex.year);
      expect(r.work.citedBy).toBe(ex.citedBy);
      expect(r.signals).toContainEqual({ kind: 'shared-refs', n: ex.sharedRefs, of: 39 });
      expect(r.signals.some((s) => s.kind === 'cites-seed')).toBe(ex.citesSeed);
    });
  });

  it('keeps an other-field row and says so: Chaput 2007 is filed under Psychology', () => {
    const chaput = relatedRows().find((r) => r.work.id === 'W1964615628')!;
    expect(chaput.signals).toContainEqual({ kind: 'other-field', field: 'Psychology' });
  });
});

describe('graph arithmetic', () => {
  it('counts co-citation once per citer and leaves the seed out', () => {
    const counts = cocitationCounts(
      [
        ['W1', 'W2', 'W2', 'W9'],
        ['W2', 'W3', 'W9'],
        ['W3', 'W9'],
        ['W4', 'W9'],
      ],
      'W9',
    );
    expect(counts.get('W2')).toBe(2);
    expect(counts.has('W9')).toBe(false);
    expect(topCocited(counts, 10)).toEqual([
      { id: 'W2', n: 2 },
      { id: 'W3', n: 2 },
    ]);
  });

  it('breaks ties by id as numbers, so the order never changes between runs', () => {
    const counts = new Map([
      ['W100', 3],
      ['W99', 3],
      ['W5', 4],
    ]);
    expect(topCocited(counts, 10).map((t) => t.id)).toEqual(['W5', 'W99', 'W100']);
    const tie = (id: string): ExplainedRow => ({ work: row(id, { citedBy: 5 }), label: id, signals: [], saved: false });
    expect(rankRows([tie('W100'), tie('W99')], 'shared-refs').map((r) => r.work.id)).toEqual(['W99', 'W100']);
  });

  it('puts an other-field row after its equals and keeps the signal', () => {
    const other: ExplainedRow = {
      work: row('W1', { citedBy: 900 }),
      label: 'a',
      signals: [{ kind: 'shared-refs', n: 2, of: 30 }, { kind: 'other-field', field: 'Psychology' }],
      saved: false,
    };
    const same: ExplainedRow = { work: row('W2', { citedBy: 10 }), label: 'b', signals: [{ kind: 'shared-refs', n: 2, of: 30 }], saved: false };
    const ranked = rankRows([other, same], 'shared-refs');
    expect(ranked.map((r) => r.work.id)).toEqual(['W2', 'W1']);
    expect(ranked[1]!.signals).toContainEqual({ kind: 'other-field', field: 'Psychology' });
  });

  it('never lists a row as related to itself', () => {
    expect(linkSignals(seed, seed).some((s) => s.kind === 'shared-refs' && s.n === seed.refs.length)).toBe(true);
    // The callers filter the seed out; the related list OpenAlex gives does not hold it either.
    expect(related.map((n) => n.row.id)).not.toContain(seed.row.id);
  });

  it('folds the Joint Consensus Statement printed twice into the copy with more citations', () => {
    const title =
      'Joint Consensus Statement of the American Academy of Sleep Medicine and Sleep Research Society on the Recommended Amount of Sleep for a Healthy Adult: Methodology and Discussion';
    const a = row('W1848122840', { title, year: 2015, citedBy: 573 });
    const b = row('W1494323672', { title, year: 2015, citedBy: 1021 });
    const c = row('W1', { title: 'Something else entirely', year: 2015 });
    expect(foldTwins([a, c, b], (r) => r).map((r) => r.id)).toEqual(['W1494323672', 'W1']);
  });

  it('labels by first author and year, with letters for collisions and Anonymous with no byline', () => {
    const author = (name: string) => ({ id: null, name, orcid: null, institutions: [] });
    const x = row('W1', { year: 2004, authors: [author('Shahrad Taheri')] });
    const y = row('W2', { year: 2004, authors: [author('Taheri, S.')] });
    const z = row('W3', { year: null, authors: [] });
    expect(labelOf(x)).toBe('Taheri 2004');
    expect(labelOf(z)).toBe('Anonymous');
    expect(labelAll([x, y, z])).toEqual(['Taheri 2004a', 'Taheri 2004b', 'Anonymous']);
  });

  it('handles empty reference lists', () => {
    expect(sharedRefs([], ['W1'])).toBe(0);
    expect(jaccard(['W1'], [])).toBe(0);
    const bare: GraphNode = { ...seed, refs: [] };
    expect(linkSignals(bare, related[0]!).some((s) => s.kind === 'shared-refs')).toBe(false);
  });
});
