/**
 * The English cue phrases that say what a sentence does: states a finding, a limitation, further work, or something
 * unknown. A cue counts only where it governs the clause, so a phrase inside parentheses does not count:
 * "possibilities (and limitations)" states no limitation. The lists are English only, and the reader is told so.
 */
import type { Cue } from './types';

export const CUE_PHRASES: Readonly<Record<Cue, readonly string[]>> = {
  finding: [
    'we show',
    'we find',
    'we found',
    'our results',
    'our findings',
    'results suggest',
    'results show',
    'results indicate',
    'these findings',
    'this paper argues',
    'this article argues',
    'we argue',
    'we demonstrate',
    'we report',
    'we observed',
    'we identify',
    'we propose',
    'we conclude',
    'in conclusion',
    'was observed',
    'were observed',
    'was found',
    'were found',
    'was associated with',
    'were associated with',
    'is associated with',
    'are associated with',
    'suggest that',
    'suggests that',
    'indicate that',
    'indicates that',
  ],
  limitation: [
    'a limitation of',
    'one limitation',
    'limitations of this',
    'limitations of our',
    'limitations include',
    'is limited by',
    'were not included',
    'was not included',
    'was not possible',
    'were not possible',
    'should be interpreted with caution',
  ],
  future: ['future studies', 'future research', 'future work', 'further research', 'further work', 'will need to', 'remains to be'],
  uncertain: ['little is known', 'it is unclear', 'remains unclear', 'remain unclear', 'unclear whether', 'unknown whether', 'is unknown', 'are unknown', 'remains unknown', 'not yet known', 'is not known'],
};

/**
 * Phrases that state a limitation only beside a self-reference: "we could not be certain" does, "no reason why such data
 * could not be covered" does not.
 */
const SELF_LIMITATION = ['could not be', 'were unable to', 'was unable to'];
const SELF = /(^|[^\p{L}])(we|our|this (study|paper|article|analysis|review|work|survey|trial)|the present (study|analysis)|these (data|results|findings))([^\p{L}]|$)/u;

/** Which cue wins when a sentence carries several: a limitation is the most useful thing to point at. */
const ORDER: readonly Cue[] = ['limitation', 'future', 'uncertain', 'finding'];

/** The sentence with every parenthesised or bracketed span blanked, lower-cased, whitespace collapsed. */
function governing(sentence: string): string {
  let depth = 0;
  let out = '';
  for (const c of sentence) {
    if (c === '(' || c === '[') depth++;
    if (depth === 0) out += c;
    else out += ' ';
    if ((c === ')' || c === ']') && depth > 0) depth--;
  }
  return ` ${out.toLowerCase().replace(/[’']/g, "'").replace(/\s+/g, ' ')} `;
}

const BOUNDED = new Map<string, RegExp>();
function phraseRe(p: string): RegExp {
  let re = BOUNDED.get(p);
  if (!re) {
    re = new RegExp(`(^|[^\\p{L}])${p.replace(/ /g, '\\s+')}([^\\p{L}]|$)`, 'u');
    BOUNDED.set(p, re);
  }
  return re;
}

/** The cue a sentence carries, or null. */
export function cueOf(sentence: string): Cue | null {
  const g = governing(sentence);
  for (const cue of ORDER) {
    for (const p of CUE_PHRASES[cue]) if (phraseRe(p).test(g)) return cue;
    if (cue === 'limitation' && SELF.test(g) && SELF_LIMITATION.some((p) => phraseRe(p).test(g))) return cue;
  }
  return null;
}

/** A finding cue, used to weight a sentence in ranking; limitation cues are listed, not weighted. */
export function findingStrength(sentence: string): number {
  const g = governing(sentence);
  let n = 0;
  for (const p of CUE_PHRASES.finding) if (phraseRe(p).test(g)) n++;
  return Math.min(1, n);
}
