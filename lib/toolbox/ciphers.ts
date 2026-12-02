/** Classic codes and ciphers: Morse, the NATO alphabet, Caesar and ROT13, Atbash and Vigenère. */

const MORSE: Record<string, string> = {
  A: '.-', B: '-...', C: '-.-.', D: '-..', E: '.', F: '..-.', G: '--.', H: '....', I: '..', J: '.---', K: '-.-', L: '.-..', M: '--',
  N: '-.', O: '---', P: '.--.', Q: '--.-', R: '.-.', S: '...', T: '-', U: '..-', V: '...-', W: '.--', X: '-..-', Y: '-.--', Z: '--..',
  '0': '-----', '1': '.----', '2': '..---', '3': '...--', '4': '....-', '5': '.....', '6': '-....', '7': '--...', '8': '---..', '9': '----.',
  '.': '.-.-.-', ',': '--..--', '?': '..--..', "'": '.----.', '!': '-.-.--', '/': '-..-.', '(': '-.--.', ')': '-.--.-', '&': '.-...', ':': '---...',
  ';': '-.-.-.', '=': '-...-', '+': '.-.-.', '-': '-....-', _: '..--.-', '"': '.-..-.', $: '...-..-', '@': '.--.-.',
};

const FROM_MORSE = Object.fromEntries(Object.entries(MORSE).map(([k, v]) => [v, k]));

/** Letters, digits and punctuation to Morse: letters separated by a space, words by ` / `. Unknown characters are skipped. */
export function toMorse(text: string): string {
  return text
    .toUpperCase()
    .split(/\s+/)
    .filter(Boolean)
    .map((word) => [...word].map((c) => MORSE[c]).filter(Boolean).join(' '))
    .filter(Boolean)
    .join(' / ');
}

/** Morse back to text. Accepts `.`/`-`, and `·`/`−`; words split on `/` or a run of three spaces. Null if a code is unknown. */
export function fromMorse(code: string): string | null {
  const clean = code.replace(/[·•]/g, '.').replace(/[−–—_]/g, '-');
  const words = clean.trim().split(/\s*\/\s*|\s{3,}/);
  const out: string[] = [];
  for (const word of words) {
    let text = '';
    for (const letter of word.split(/\s+/).filter(Boolean)) {
      const ch = FROM_MORSE[letter];
      if (ch === undefined) return null;
      text += ch;
    }
    out.push(text);
  }
  return out.join(' ');
}

const NATO: Record<string, string> = {
  A: 'Alfa', B: 'Bravo', C: 'Charlie', D: 'Delta', E: 'Echo', F: 'Foxtrot', G: 'Golf', H: 'Hotel', I: 'India', J: 'Juliett', K: 'Kilo', L: 'Lima', M: 'Mike',
  N: 'November', O: 'Oscar', P: 'Papa', Q: 'Quebec', R: 'Romeo', S: 'Sierra', T: 'Tango', U: 'Uniform', V: 'Victor', W: 'Whiskey', X: 'X-ray', Y: 'Yankee', Z: 'Zulu',
  '0': 'Zero', '1': 'One', '2': 'Two', '3': 'Three', '4': 'Four', '5': 'Five', '6': 'Six', '7': 'Seven', '8': 'Eight', '9': 'Nine',
};

/** Spell out letters and digits with the NATO phonetic alphabet; words are separated by a line break. */
export function toNato(text: string): string {
  return text
    .toUpperCase()
    .split(/\s+/)
    .filter(Boolean)
    .map((word) => [...word].map((c) => NATO[c]).filter(Boolean).join(' '))
    .filter(Boolean)
    .join('\n');
}

const A = 'A'.charCodeAt(0);
const a = 'a'.charCodeAt(0);

function shiftLetter(ch: string, shift: number): string {
  const code = ch.charCodeAt(0);
  if (code >= A && code < A + 26) return String.fromCharCode(A + ((((code - A + shift) % 26) + 26) % 26));
  if (code >= a && code < a + 26) return String.fromCharCode(a + ((((code - a + shift) % 26) + 26) % 26));
  return ch;
}

/** Shift each letter by `shift` places (13 is ROT13); other characters are untouched. */
export const caesar = (text: string, shift: number): string => [...text].map((c) => shiftLetter(c, shift)).join('');

/** Replace each letter with its mirror in the alphabet (A↔Z). */
export function atbash(text: string): string {
  return [...text]
    .map((c) => {
      const code = c.charCodeAt(0);
      if (code >= A && code < A + 26) return String.fromCharCode(A + 25 - (code - A));
      if (code >= a && code < a + 26) return String.fromCharCode(a + 25 - (code - a));
      return c;
    })
    .join('');
}

/** Vigenère with a letter key; the key advances only on letters. Null when the key has no letters. */
export function vigenere(text: string, key: string, decrypt = false): string | null {
  const shifts = [...key.toUpperCase()].filter((c) => c >= 'A' && c <= 'Z').map((c) => c.charCodeAt(0) - A);
  if (shifts.length === 0) return null;
  let i = 0;
  return [...text]
    .map((c) => {
      if (!/[A-Za-z]/.test(c)) return c;
      const s = shifts[i++ % shifts.length] as number;
      return shiftLetter(c, decrypt ? -s : s);
    })
    .join('');
}
