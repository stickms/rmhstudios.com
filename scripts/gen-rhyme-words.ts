/**
 * Writes `data/rmhbox/rhyme-time/rhymes.txt`, the word list Rhyme Time checks a submission against
 * (`lib/rmhbox/rhyme-time/dictionary-loader.ts` reads it), from the CMU Pronouncing Dictionary.
 *
 * The game needs three facts about a word: is it a word, what does it rhyme with, how many syllables has it. The
 * dictionary as a JavaScript object costs the hub about 65 MB to answer them; this file is searched as bytes.
 *
 * One line per word, sorted: `word syllables rhyme[,rhyme…]`. A rhyme is a number that stands for the sounds from the
 * last stressed vowel on, without the stress marks; a word with several pronunciations has several.
 *
 *   pnpm exec tsx scripts/gen-rhyme-words.ts          # write
 *   pnpm exec tsx scripts/gen-rhyme-words.ts --check  # fail when the file is out of date
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { dictionary } from 'cmu-pronouncing-dictionary';

const FILE = 'data/rmhbox/rhyme-time/rhymes.txt';
/** What a player can submit as one segment (`SubmitRhymeSchema`). The rest are abbreviations and punctuation. */
const WORD = /^[a-z]+(?:'[a-z]+)?$/;

function sounds(entry: string): string[] {
  return (dictionary[entry] ?? '').split('#')[0]!.trim().split(' ');
}

/** The sounds from the last stressed vowel on, or null for a word that has none. */
function rhymeOf(entry: string): string | null {
  const all = sounds(entry);
  const from = all.findLastIndex((sound) => /[12]$/.test(sound));
  return from < 0 ? null : all.slice(from).join(' ').replace(/[012]/g, '');
}

const ids = new Map<string, number>();
const idOf = (rhyme: string) => ids.get(rhyme) ?? ids.set(rhyme, ids.size).size - 1;

const lines: string[] = [];
for (const word of Object.keys(dictionary).filter((w) => WORD.test(w)).sort()) {
  const spoken = [word, ...Array.from({ length: 9 }, (_, i) => `${word}(${i + 1})`)];
  const rhymes = new Set(spoken.map(rhymeOf).filter((r) => r !== null));
  if (rhymes.size === 0) continue;
  const syllables = sounds(word).filter((sound) => /\d$/.test(sound)).length;
  lines.push(`${word} ${syllables} ${[...rhymes].map(idOf).join(',')}\n`);
}
const text = lines.join('');

if (process.argv.includes('--check')) {
  if (readFileSync(FILE, 'utf8') !== text) {
    console.error(`${FILE} is out of date. Run: pnpm exec tsx scripts/gen-rhyme-words.ts`);
    process.exit(1);
  }
} else {
  writeFileSync(FILE, text);
  console.log(`${FILE}: ${lines.length} words, ${ids.size} rhymes`);
}
