/**
 * Readability scores for English text. Syllables are counted with a vowel-group heuristic, so
 * scores are close to the published tools' but not identical; they suit comparing drafts.
 */

export function countSyllables(word: string): number {
  let w = word.toLowerCase().replace(/[^a-z]/g, '');
  if (w.length === 0) return 0;
  if (w.length <= 3) return 1;
  w = w.replace(/(?:[^laeiouy]es|ed|[^laeiouy]e)$/, '').replace(/^y/, '');
  const groups = w.match(/[aeiouy]{1,2}/g);
  return Math.max(1, groups ? groups.length : 1);
}

export interface TextCounts {
  sentences: number;
  words: number;
  syllables: number;
  letters: number;
  /** Words of three or more syllables (a rough "complex word"). */
  complexWords: number;
}

export function countText(text: string): TextCounts {
  const words = text.match(/[A-Za-z]+(?:['’][A-Za-z]+)*/g) ?? [];
  const sentences = Math.max(
    words.length === 0 ? 0 : 1,
    (text.match(/[^.!?…]+[.!?…]+(?=\s|$)|[^.!?…]+$/g) ?? []).filter((s) => /[A-Za-z]/.test(s)).length,
  );
  let syllables = 0;
  let letters = 0;
  let complexWords = 0;
  for (const word of words) {
    const s = countSyllables(word);
    syllables += s;
    letters += word.replace(/[^A-Za-z]/g, '').length;
    if (s >= 3) complexWords++;
  }
  return { sentences, words: words.length, syllables, letters, complexWords };
}

export interface Readability {
  /** 0 to 100, higher is easier. */
  fleschReadingEase: number;
  fleschKincaidGrade: number;
  gunningFog: number;
  smog: number;
  colemanLiau: number;
  automatedReadability: number;
  /** The mean of the grade-level scores. */
  averageGrade: number;
}

export function readability(c: TextCounts): Readability | null {
  if (c.words === 0 || c.sentences === 0) return null;
  const wordsPerSentence = c.words / c.sentences;
  const syllablesPerWord = c.syllables / c.words;
  const fleschReadingEase = 206.835 - 1.015 * wordsPerSentence - 84.6 * syllablesPerWord;
  const fleschKincaidGrade = 0.39 * wordsPerSentence + 11.8 * syllablesPerWord - 15.59;
  const gunningFog = 0.4 * (wordsPerSentence + (100 * c.complexWords) / c.words);
  const smog = 1.043 * Math.sqrt(c.complexWords * (30 / c.sentences)) + 3.1291;
  const L = (c.letters / c.words) * 100;
  const S = (c.sentences / c.words) * 100;
  const colemanLiau = 0.0588 * L - 0.296 * S - 15.8;
  const automatedReadability = 4.71 * (c.letters / c.words) + 0.5 * wordsPerSentence - 21.43;
  const grades = [fleschKincaidGrade, gunningFog, smog, colemanLiau, automatedReadability];
  return {
    fleschReadingEase,
    fleschKincaidGrade,
    gunningFog,
    smog,
    colemanLiau,
    automatedReadability,
    averageGrade: grades.reduce((a, b) => a + b, 0) / grades.length,
  };
}

export type EaseBand = 'very-easy' | 'easy' | 'fairly-easy' | 'standard' | 'fairly-hard' | 'hard' | 'very-hard';

export function easeBand(score: number): EaseBand {
  if (score >= 90) return 'very-easy';
  if (score >= 80) return 'easy';
  if (score >= 70) return 'fairly-easy';
  if (score >= 60) return 'standard';
  if (score >= 50) return 'fairly-hard';
  if (score >= 30) return 'hard';
  return 'very-hard';
}
