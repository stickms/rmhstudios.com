/** Word and phrase frequency, for keyword density. */

const STOP = new Set(
  'a about above after again against all am an and any are as at be because been before being below between both but by can could did do does doing down during each few for from further had has have having he her here hers herself him himself his how i if in into is it its itself just me more most my myself no nor not now of off on once only or other our ours ourselves out over own same she should so some such than that the their theirs them themselves then there these they this those through to too under until up very was we were what when where which while who whom why will with would you your yours yourself yourselves'.split(' '),
);

export interface KeywordOptions {
  /** Words in the phrase: 1 for single words, 2 or 3 for phrases. */
  size: 1 | 2 | 3;
  ignoreStopWords: boolean;
  minLength: number;
  top: number;
}

export interface KeywordRow {
  phrase: string;
  count: number;
  /** Share of all counted phrases, in percent. */
  density: number;
}

export function tokenize(text: string): string[] {
  return (text.toLowerCase().match(/[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu) ?? []).map((w) => w.replace(/’/g, "'"));
}

export function keywordDensity(text: string, o: KeywordOptions): { rows: KeywordRow[]; totalWords: number; unique: number } {
  const tokens = tokenize(text);
  const counts = new Map<string, number>();
  let total = 0;
  for (let i = 0; i + o.size <= tokens.length; i++) {
    const gram = tokens.slice(i, i + o.size);
    const first = gram[0] as string;
    const last = gram[gram.length - 1] as string;
    // A phrase may not start or end with a stop word, and every single word must be long enough.
    if (o.ignoreStopWords && (STOP.has(first) || STOP.has(last))) continue;
    if (o.size === 1 && first.length < o.minLength) continue;
    if (/^\d+$/.test(gram.join(''))) continue;
    const phrase = gram.join(' ');
    counts.set(phrase, (counts.get(phrase) ?? 0) + 1);
    total++;
  }
  const rows = [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, o.top)
    .map(([phrase, count]) => ({ phrase, count, density: total === 0 ? 0 : (count / total) * 100 }));
  return { rows, totalWords: tokens.length, unique: counts.size };
}
