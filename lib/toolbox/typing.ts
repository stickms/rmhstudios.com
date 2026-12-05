/** Typing speed. A "word" is five characters, the usual convention, so results compare with other tests. */

export interface TypingResult {
  /** Characters typed that match the text at the same position. */
  correct: number;
  /** Characters typed that do not. */
  errors: number;
  typed: number;
  /** Net words per minute: correct characters only. */
  wpm: number;
  /** Words per minute counting every character typed. */
  rawWpm: number;
  /** Percent of typed characters that were right. */
  accuracy: number;
}

export function typingResult(target: string, typed: string, elapsedMs: number): TypingResult {
  let correct = 0;
  for (let i = 0; i < typed.length; i++) if (typed[i] === target[i]) correct++;
  const errors = typed.length - correct;
  const minutes = Math.max(elapsedMs, 1) / 60_000;
  return {
    correct,
    errors,
    typed: typed.length,
    wpm: correct / 5 / minutes,
    rawWpm: typed.length / 5 / minutes,
    accuracy: typed.length === 0 ? 100 : (correct / typed.length) * 100,
  };
}

/** Per-character state for drawing the text: right, wrong, the next one to type, or still to come. */
export type CharState = 'correct' | 'wrong' | 'current' | 'pending';

export function charStates(target: string, typed: string): CharState[] {
  return [...target].map((ch, i) => (i < typed.length ? (typed[i] === ch ? 'correct' : 'wrong') : i === typed.length ? 'current' : 'pending'));
}

export const PASSAGES: readonly string[] = [
  'The quick brown fox jumps over the lazy dog while the morning sun climbs slowly above the quiet hills.',
  'A good tool does one thing well, stays out of your way, and is simple enough that you can explain it to a friend in a sentence.',
  'Typing is mostly rhythm. Keep your eyes on the words, let your fingers find their places, and do not stop to fix every small slip.',
  'Rain tapped on the window as she wrote the last line of the letter, folded it twice, and set it beside the cold cup of tea.',
  'Every system has edges. The careful engineer finds them early, writes them down, and tests the places where two good ideas meet.',
  'The market opens at dawn: bread still warm, oranges stacked in pyramids, and a man calling out prices to no one in particular.',
  'Maps are promises about the ground. When the road and the map disagree, trust the road, then go and correct the map.',
];

const COMMON =
  'the of and to in is you that it he was for on are as with his they at be this from have or by one had not but what all were we when your can said there use an each which she do how their if will up other about out many then them these so some her would make like him into time has look two more write go see number no way could people my than first water been call who oil its now find long down day did get come made may part'.split(' ');

/** `count` common words, drawn with `rand` (0 to 1), for a test that is different each time. */
export function randomWords(count: number, rand: () => number): string {
  return Array.from({ length: count }, () => COMMON[Math.floor(rand() * COMMON.length)]).join(' ');
}
