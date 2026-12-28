/**
 * Rhyme Time — Dictionary Loader
 *
 * Loads the curated root words from root-words.json, and answers "does it rhyme" and "how many syllables" from
 * rhymes.txt, a list made from the CMU Pronouncing Dictionary (scripts/gen-rhyme-words.ts, which describes the file).
 */

import fs from 'fs';
import path from 'path';
import { rhymeKey } from './schemas';

// ─── Types ───────────────────────────────────────────────────────

/** Raw shape stored in root-words.json (minimal — no precomputed phonetic data). */
interface RootWordRaw {
  word: string;
  difficulty: 'easy' | 'medium' | 'hard';
}

/** Hydrated root word with runtime-computed syllable count. */
export interface RootWord {
  word: string;
  syllableCount: number;
  difficulty: 'easy' | 'medium' | 'hard';
}

// ─── Singleton Cache ─────────────────────────────────────────────

let cachedRootWords: RootWord[] | null = null;
let cachedWordList: Buffer | null = null;

const DATA_DIR = path.join(process.cwd(), 'data', 'rmhbox', 'rhyme-time');

interface WordSounds {
  syllables: number;
  /** Numbers that stand for what the word rhymes with, one per way of saying it. Two words that share one rhyme. */
  rhymes: string[];
}

const NEWLINE = 10;

/**
 * Finds one word (lower case, no hyphen) by binary search over the sorted list. The file stays one buffer: split into
 * an object it would take tens of megabytes to answer a question asked a few times a second.
 */
function lookUp(word: string): WordSounds | null {
  cachedWordList ??= fs.readFileSync(path.join(DATA_DIR, 'rhymes.txt'));
  const list = cachedWordList;
  let low = 0;
  let high = list.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    const start = middle === 0 ? 0 : list.lastIndexOf(NEWLINE, middle - 1) + 1;
    const end = list.indexOf(NEWLINE, middle);
    const [entry, syllables, rhymes] = list.toString('latin1', start, end).split(' ') as [string, string, string];
    if (entry === word) return { syllables: Number(syllables), rhymes: rhymes.split(',') };
    if (entry < word) low = end + 1;
    else high = start;
  }
  return null;
}

/** Syllables in a word, counting each hyphenated part the list knows. */
function countSyllables(word: string): number {
  return word.split('-').reduce((sum, part) => sum + (lookUp(part)?.syllables ?? 0), 0);
}

/**
 * Loads and returns the root words from root-words.json.
 * Syllable counts come from the word list.
 * Cached as a singleton — subsequent calls return the same array reference.
 */
export function loadRootWords(): RootWord[] {
  if (cachedRootWords) return cachedRootWords;
  const raw = fs.readFileSync(path.join(DATA_DIR, 'root-words.json'), 'utf-8');
  const rawWords = JSON.parse(raw) as RootWordRaw[];
  cachedRootWords = rawWords.map((rw) => ({
    word: rw.word,
    syllableCount: countSyllables(rw.word),
    difficulty: rw.difficulty,
  }));
  return cachedRootWords;
}

// ─── Runtime Rhyme Detection ─────────────────────────────────────

/**
 * Checks whether a submitted word is a valid rhyme for the given root word.
 *
 * A word is a valid rhyme if:
 *  - It is in the word list
 *  - Any way of saying it shares a rhyme with any way of saying the root word
 *  - It is not the root word itself
 *
 * A hyphenated word rhymes by its last part (`rhymeKey`).
 */
export function isValidRhyme(word: string, rootWord: string): boolean {
  if (word === rootWord) return false;
  const rhymes = lookUp(rhymeKey(word))?.rhymes;
  const rootRhymes = lookUp(rhymeKey(rootWord))?.rhymes;
  return rhymes?.some((rhyme) => rootRhymes?.includes(rhyme)) ?? false;
}

/**
 * Checks whether a word qualifies for the multi-syllable rhyme bonus.
 * A multi-syllable rhyme has syllableCount >= rootWord.syllableCount + 1.
 */
export function isMultiSyllableRhyme(word: string, rootSyllableCount: number): boolean {
  return countSyllables(word) >= rootSyllableCount + 1;
}

/** Whether the game knows the word (a hyphenated one by its last part). */
export function isKnownWord(word: string): boolean {
  return lookUp(rhymeKey(word)) !== null;
}

/** Resets the caches (for testing purposes only). */
export function _resetCache(): void {
  cachedRootWords = null;
  cachedWordList = null;
}
