/**
 * Choosing key sentences: TF-IDF vectors, a sparse TextRank over each sentence's 20 nearest neighbours, a few stated
 * adjustments, then maximal marginal relevance so the picks do not repeat each other. No model, nothing learned: the
 * same text always gives the same passages.
 */
import { terms } from './lexicon';
import type { SectionKind } from './layout';
import type { Sentence } from './sentences';

/** Above this many eligible sentences, sentences are ranked within each section (in chunks of at most this many). */
export const CAP_ELIGIBLE = 1500;
/** Sentences kept from each section or chunk before the final ranking across them. */
export const PER_SECTION = 40;

const DAMPING = 0.85;
const NEIGHBOURS = 20;
const ITERATIONS = 30;

/** Section weights, used only when the paper is laid out in IMRaD sections. */
const SECTION_WEIGHT: Record<SectionKind, number> = {
  conclusion: 1.3,
  abstract: 1.25,
  results: 1.1,
  discussion: 1.0,
  introduction: 0.9,
  methods: 0.55,
};

type Vec = Map<string, number>;

function vectors(sents: readonly Sentence[]): Vec[] {
  const df = new Map<string, number>();
  const bags = sents.map((s) => {
    const bag = new Map<string, number>();
    for (const t of terms(s.text)) bag.set(t, (bag.get(t) ?? 0) + 1);
    for (const t of bag.keys()) df.set(t, (df.get(t) ?? 0) + 1);
    return bag;
  });
  const n = sents.length;
  return bags.map((bag) => {
    const v: Vec = new Map();
    let norm = 0;
    for (const [t, tf] of bag) {
      const w = (1 + Math.log(tf)) * (Math.log((n + 1) / ((df.get(t) ?? 0) + 1)) + 1);
      v.set(t, w);
      norm += w * w;
    }
    norm = Math.sqrt(norm) || 1;
    for (const [t, w] of v) v.set(t, w / norm);
    return v;
  });
}

function cosine(a: Vec, b: Vec): number {
  const [small, big] = a.size < b.size ? [a, b] : [b, a];
  let dot = 0;
  for (const [t, w] of small) {
    const o = big.get(t);
    if (o !== undefined) dot += w * o;
  }
  return dot;
}

/** TextRank scores for a set of sentences, from their vectors. */
function textRank(vecs: readonly Vec[]): number[] {
  const n = vecs.length;
  if (n === 0) return [];
  // Neighbours through an inverted index; terms in more than half the sentences carry little and cost the most.
  const postings = new Map<string, number[]>();
  vecs.forEach((v, i) => {
    for (const t of v.keys()) {
      let list = postings.get(t);
      if (!list) postings.set(t, (list = []));
      list.push(i);
    }
  });
  const nb: [number, number][][] = [];
  for (let i = 0; i < n; i++) {
    const acc = new Map<number, number>();
    for (const [t, w] of vecs[i]!) {
      const list = postings.get(t)!;
      if (list.length > Math.max(2, n / 2)) continue;
      for (const j of list) {
        if (j === i) continue;
        acc.set(j, (acc.get(j) ?? 0) + w * vecs[j]!.get(t)!);
      }
    }
    nb.push(
      [...acc]
        .filter(([, w]) => w > 0)
        .sort((a, b) => b[1] - a[1] || a[0] - b[0])
        .slice(0, NEIGHBOURS),
    );
  }
  const out = nb.map((list) => list.reduce((s, [, w]) => s + w, 0));
  let pr = new Array<number>(n).fill(1);
  for (let it = 0; it < ITERATIONS; it++) {
    const next = new Array<number>(n).fill(1 - DAMPING);
    for (let i = 0; i < n; i++) {
      const total = out[i]!;
      if (!total) continue;
      const share = (DAMPING * pr[i]!) / total;
      for (const [j, w] of nb[i]!) next[j] = next[j]! + share * w;
    }
    pr = next;
  }
  return pr;
}

/** The stated adjustments, before redundancy. */
function adjusted(s: Sentence, base: number, imrad: boolean, cuesApply: boolean): number {
  let v = base;
  if (imrad && s.kind) v *= SECTION_WEIGHT[s.kind];
  if (cuesApply && s.finding) v *= 1 + 0.5 * s.finding;
  if (s.first || s.last) v *= 1.1;
  if (s.cites >= 3) v *= 0.85;
  return v;
}

export function pickCount(eligible: number): number {
  return Math.min(10, Math.max(4, Math.round(Math.sqrt(eligible) / 2)));
}

export interface RankResult {
  /** indices into the sentences given, document order */
  picked: number[];
  capped: boolean;
  /** the most sentences any one TextRank ran over */
  rankedAtOnce: number;
}

/**
 * Picks key sentences from `sents` (all eligible). Above CAP_ELIGIBLE they are ranked within each section, in chunks
 * of at most CAP_ELIGIBLE, the best PER_SECTION of each kept, and those ranked again across the document.
 */
export function rankSentences(sents: readonly Sentence[], imrad: boolean, cuesApply: boolean): RankResult {
  const n = sents.length;
  if (n === 0) return { picked: [], capped: false, rankedAtOnce: 0 };
  let pool = sents.map((_, i) => i);
  let rankedAtOnce = 0;
  const capped = n > CAP_ELIGIBLE;
  if (capped) {
    const groups = new Map<string, number[]>();
    pool.forEach((i) => {
      const key = sents[i]!.section ?? '';
      let g = groups.get(key);
      if (!g) groups.set(key, (g = []));
      g.push(i);
    });
    const kept: number[] = [];
    for (const g of groups.values()) {
      for (let c = 0; c < g.length; c += CAP_ELIGIBLE) {
        const chunk = g.slice(c, c + CAP_ELIGIBLE);
        rankedAtOnce = Math.max(rankedAtOnce, chunk.length);
        const pr = textRank(vectors(chunk.map((i) => sents[i]!)));
        const best = chunk
          .map((i, k) => [i, adjusted(sents[i]!, pr[k]!, imrad, cuesApply)] as const)
          .sort((a, b) => b[1] - a[1] || a[0] - b[0])
          .slice(0, PER_SECTION)
          .map(([i]) => i);
        kept.push(...best);
      }
    }
    pool = kept.sort((a, b) => a - b);
  }
  const chosen = pool.map((i) => sents[i]!);
  rankedAtOnce = Math.max(rankedAtOnce, chosen.length);
  const vecs = vectors(chosen);
  const pr = textRank(vecs);
  const scores = chosen.map((s, k) => adjusted(s, pr[k]!, imrad, cuesApply));
  const top = Math.max(...scores) || 1;
  const norm = scores.map((s) => s / top);

  // Maximal marginal relevance: 0.75 of the score, less 0.25 of the closest pick already made.
  const k = Math.min(pickCount(n), chosen.length);
  const picked = new Set<number>();
  const localOf = new Map(pool.map((i, local) => [sents[i]!.id, local]));
  while (picked.size < k) {
    let best = -1;
    let bestValue = -Infinity;
    for (let i = 0; i < chosen.length; i++) {
      if (picked.has(i)) continue;
      const s = chosen[i]!;
      const prevLocal = s.prev >= 0 ? localOf.get(s.prev) : undefined;
      const lead = s.anaphoric && !(prevLocal !== undefined && picked.has(prevLocal)) ? 0.7 : 1;
      let redundancy = 0;
      for (const j of picked) redundancy = Math.max(redundancy, cosine(vecs[i]!, vecs[j]!));
      const value = 0.75 * norm[i]! * lead - 0.25 * redundancy;
      if (value > bestValue) {
        bestValue = value;
        best = i;
      }
    }
    if (best < 0) break;
    picked.add(best);
  }
  return { picked: [...picked].map((local) => pool[local]!).sort((a, b) => a - b), capped, rankedAtOnce };
}
