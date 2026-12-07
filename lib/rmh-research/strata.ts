/**
 * The core sample of one field: a strip of years, each year a column of strata, one block per paper that year with
 * its height from the paper's resonance. Arcs join a paper to the papers of its own field that it cites; a citation
 * that leaves the field exits through the top of the block. Pure: the page draws what this returns.
 */
import type { FieldId, Paper } from './types';

export interface StrataBlock {
  id: string;
  year: number;
  /** Column index from the first year. */
  col: number;
  /** Position in the column, 0 at the bottom. */
  slot: number;
  score: number;
  raw: number;
}

export interface StrataColumn {
  year: number;
  col: number;
  blocks: StrataBlock[];
}

export interface CoreArc {
  /** The citing paper (newer). */
  from: string;
  /** The cited paper (older or equal). */
  to: string;
}

export interface CoreExit {
  from: string;
  /** The other field the citations go to. */
  field: FieldId;
  count: number;
}

export interface Core {
  first: number;
  last: number;
  columns: StrataColumn[];
  arcs: CoreArc[];
  exits: CoreExit[];
  /** Years with no paper in the field. */
  quiet: number[];
  /** The block with the highest resonance (the earliest on a tie), or null for an empty field. */
  peak: string | null;
}

/** A block is `BLOCK_BASE` px tall at no resonance and `BLOCK_BASE + BLOCK_SPAN` at the field's best paper. */
export const BLOCK_BASE = 40;
export const BLOCK_SPAN = 150;
export const blockHeight = (score: number, max: number) => BLOCK_BASE + (Math.max(0, score) / Math.max(1, max)) * BLOCK_SPAN;

export function buildCore(
  papers: readonly Paper[],
  field: FieldId,
  lookup: (id: string) => Paper | undefined,
  resonance: (id: string) => { score: number; raw: number },
): Core {
  const own = papers.filter((p) => p.field === field).sort((a, b) => a.year - b.year || a.id.localeCompare(b.id));
  if (own.length === 0) return { first: 0, last: 0, columns: [], arcs: [], exits: [], quiet: [], peak: null };
  const first = own[0]!.year;
  const last = own[own.length - 1]!.year;
  const columns: StrataColumn[] = Array.from({ length: last - first + 1 }, (_, col) => ({ year: first + col, col, blocks: [] }));
  let peak: StrataBlock | null = null;
  for (const p of own) {
    const col = columns[p.year - first]!;
    const r = resonance(p.id);
    const block: StrataBlock = { id: p.id, year: p.year, col: col.col, slot: col.blocks.length, score: r.score, raw: r.raw };
    col.blocks.push(block);
    if (!peak || block.score > peak.score) peak = block;
  }
  const arcs: CoreArc[] = [];
  const exits: CoreExit[] = [];
  for (const p of own) {
    const out = new Map<FieldId, number>();
    for (const ref of new Set(p.refs)) {
      const q = lookup(ref);
      if (!q || q.id === p.id) continue;
      if (q.field === field) arcs.push({ from: p.id, to: q.id });
      else out.set(q.field, (out.get(q.field) ?? 0) + 1);
    }
    for (const [f, count] of out) exits.push({ from: p.id, field: f, count });
  }
  return { first, last, columns, arcs, exits, quiet: columns.filter((c) => c.blocks.length === 0).map((c) => c.year), peak: peak ? (peak as StrataBlock).id : null };
}
