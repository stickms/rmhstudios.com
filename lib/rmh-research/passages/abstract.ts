/**
 * An abstract split into its sentences, each with the cue its words carry, for marking findings in place on the paper
 * page. The pieces put back together are the abstract exactly, so nothing is reworded.
 */
import { cueOf } from './cues';
import { splitSentences } from './sentences';
import type { Cue } from './types';

export function markAbstract(text: string): { text: string; cue: Cue | null }[] {
  const out: { text: string; cue: Cue | null }[] = [];
  let from = 0;
  for (const [, b] of splitSentences(text)) {
    const piece = text.slice(from, b);
    out.push({ text: piece, cue: cueOf(piece) });
    from = b;
  }
  if (from < text.length) {
    const rest = text.slice(from);
    if (out.length && !rest.trim()) out[out.length - 1]!.text += rest;
    else out.push({ text: rest, cue: cueOf(rest) });
  }
  return out;
}
