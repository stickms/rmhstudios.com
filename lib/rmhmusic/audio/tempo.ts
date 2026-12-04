/**
 * Tempo from the heard notes. Pure and client-safe. The onsets of a steady piece fall on a pulse; for each tempo we
 * try, we ask how tightly the onsets cluster on a beat or an eighth (the finer, the less it counts), as
 * the length of the average of their phases on that pulse. A tight cluster is a tempo that fits. A run of nothing but sixteenths pins down no beat, so it gets no estimate. Doubled tempos fit just as well as
 * the true one, so a mild preference for tempos near 100 bpm picks the one people would tap.
 */
import type { HeardNote } from '@/lib/rmhmusic/audio/notes-to-score';

export interface TempoEstimate {
  bpm: number;
  /** 0 to 1: how tightly the onsets sit on the pulse. Low means the estimate is close to a guess. */
  confidence: number;
}

export const MIN_BPM = 40;
export const MAX_BPM = 240;
const SEARCH_LOW = 55;
const SEARCH_HIGH = 200;
const STEP = 0.1;
const MIN_ONSETS = 6;
const MIN_AMP = 0.2;
/** Below this the onsets don't sit on any pulse we can find, and we leave the tempo to the member. */
const MIN_CONFIDENCE = 0.55;
/** Onsets closer than this are one onset (the notes of a strummed chord). */
const MERGE_SEC = 0.04;

function onsets(notes: readonly HeardNote[]): { t: number; w: number }[] {
  const sorted = notes
    .filter((n) => n.amp >= MIN_AMP && n.durSec > 0)
    .map((n) => ({ t: n.startSec, w: n.amp }))
    .sort((a, b) => a.t - b.t);
  const out: { t: number; w: number }[] = [];
  for (const o of sorted) {
    const last = out[out.length - 1];
    if (last && o.t - last.t < MERGE_SEC) last.w = Math.max(last.w, o.w);
    else out.push({ ...o });
  }
  return out;
}

/** How tightly `ons` cluster on a pulse of the given period, 0 to 1. */
function coherence(ons: readonly { t: number; w: number }[], period: number, total: number): number {
  let re = 0;
  let im = 0;
  for (const o of ons) {
    const a = (2 * Math.PI * o.t) / period;
    re += o.w * Math.cos(a);
    im += o.w * Math.sin(a);
  }
  return Math.hypot(re, im) / total;
}

/** The tempo the heard notes keep, or null when there are too few notes or they don't keep one. */
export function estimateTempo(notes: readonly HeardNote[]): TempoEstimate | null {
  const ons = onsets(notes);
  if (ons.length < MIN_ONSETS) return null;
  const total = ons.reduce((s, o) => s + o.w, 0);
  let best: { bpm: number; score: number; raw: number } | null = null;
  for (let bpm = SEARCH_LOW; bpm <= SEARCH_HIGH; bpm += STEP) {
    const beat = 60 / bpm;
    const raw = Math.max(coherence(ons, beat, total), 0.95 * coherence(ons, beat / 2, total));
    // Prefer tempos near 100 bpm: a doubled or halved tempo fits the onsets as well.
    const octaves = Math.log2(bpm / 100);
    const score = raw * Math.exp(-0.5 * (octaves / 0.7) ** 2);
    if (!best || score > best.score) best = { bpm, score, raw };
  }
  if (!best || best.raw < MIN_CONFIDENCE) return null;
  return { bpm: Math.max(MIN_BPM, Math.min(MAX_BPM, Math.round(best.bpm))), confidence: best.raw };
}
