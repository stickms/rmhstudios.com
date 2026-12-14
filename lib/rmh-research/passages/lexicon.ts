/**
 * English word lists: a stop list for ranking, the academic function words a later feature (F6) drops when it
 * compares a limitation's words, and a light suffix stemmer. Only Latin-script words are stemmed or stopped.
 */

export const STOP = new Set(
  (
    'a about above after again against all also am an and any are as at be because been before being below between ' +
    'both but by can could did do does doing down during each either few for from further had has have having he her ' +
    'here hers herself him himself his how however i if in into is it its itself just may me might more most must my ' +
    'myself neither no nor not now of off on once one only or other our ours ourselves out over own same shall she ' +
    'should so some such than that the their theirs them themselves then there these they this those through thus to ' +
    'too under until up upon us very was we were what when where whether which while who whom why will with within ' +
    'without would yet you your yours yourself et al'
  ).split(' '),
);

export const ACADEMIC = new Set(
  (
    'study studies data result results effect effects measure measures analysis analyses method methods time level ' +
    'levels use used using show shows shown find finds found examine examined include included includes limit limited ' +
    'limitation limitations previous future research need needs needed may however therefore relationship ' +
    'relationships associate associated association increase increased decrease decreased also model models factor ' +
    'factors sample samples paper work works further'
  ).split(' '),
);

const SUFFIXES = ['ational', 'ations', 'ation', 'ments', 'ment', 'nesses', 'ness', 'ings', 'ing', 'edly', 'ies', 'ied', 'ed', 'es', 'ly', 's'];

const LATIN = /^\p{Script=Latin}+$/u;

/** A light English stemmer: one suffix off, the stem kept at three letters or more. */
export function stem(word: string): string {
  if (word.length <= 4 || !LATIN.test(word)) return word;
  for (const suf of SUFFIXES) {
    if (word.endsWith(suf) && word.length - suf.length >= 3) {
      if (suf === 's' && word.endsWith('ss')) return word;
      const base = word.slice(0, -suf.length);
      return suf === 'ies' || suf === 'ied' ? `${base}y` : base;
    }
  }
  return word;
}

/** The words of a sentence for ranking: letters only, lower-cased, Latin words stopped and stemmed. */
export function terms(sentence: string): string[] {
  const out: string[] = [];
  for (const w of sentence.toLowerCase().match(/\p{L}+/gu) ?? []) {
    if (LATIN.test(w)) {
      if (w.length < 2 || STOP.has(w)) continue;
      out.push(stem(w));
    } else {
      out.push(w);
    }
  }
  return out;
}

/** Whether a text reads as English: enough of its Latin words are English function words. */
export function readsAsEnglish(sample: string): boolean {
  const words = (sample.toLowerCase().match(/\p{L}+/gu) ?? []).slice(0, 3000);
  if (words.length < 20) return false;
  let latin = 0;
  let stop = 0;
  for (const w of words) {
    if (!LATIN.test(w)) continue;
    latin++;
    if (STOP.has(w)) stop++;
  }
  return latin >= words.length * 0.6 && stop >= latin * 0.12;
}
