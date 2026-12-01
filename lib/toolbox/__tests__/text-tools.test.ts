import { describe, expect, it } from 'vitest';
import { DEFAULT_CLEAN, cleanText, type CleanOptions } from '@/lib/toolbox/text-clean';
import { FAKE_FIELDS, fakeRecords, lorem, loremSentence, rngFor } from '@/lib/toolbox/lorem';
import { countSyllables, countText, easeBand, readability } from '@/lib/toolbox/readability';
import { slugify, titleCase } from '@/lib/toolbox/slug';
import { atbash, caesar, fromMorse, toMorse, toNato, vigenere } from '@/lib/toolbox/ciphers';
import { categoryOf, charFromCode, inspectCodePoints, normalizeText, textSizes } from '@/lib/toolbox/unicode';
import { keywordDensity, tokenize } from '@/lib/toolbox/keywords';

const clean = (text: string, over: Partial<CleanOptions>) => {
  const r = cleanText(text, { ...DEFAULT_CLEAN, ...over });
  if (!r.ok) throw new Error('regex');
  return r;
};

describe('cleanText', () => {
  it('trims, removes blank lines, dedupes and sorts', () => {
    const text = '  banana \n\napple\nBanana\napple\n  cherry';
    expect(clean(text, { removeBlank: true }).text).toBe('banana\napple\nBanana\napple\ncherry');
    expect(clean(text, { removeBlank: true, dedupe: true }).text).toBe('banana\napple\nBanana\ncherry');
    expect(clean(text, { removeBlank: true, dedupe: true, dedupeIgnoreCase: true, sort: 'az' }).text).toBe('apple\nbanana\ncherry');
    expect(clean(text, { removeBlank: true, sort: 'za' }).text.split('\n')[0]).toBe('cherry');
  });

  it('sorts numerically and by length, and reverses', () => {
    expect(clean('10\n9\n100\n1', { sort: 'natural' }).text).toBe('1\n9\n10\n100');
    expect(clean('ccc\na\nbb', { sort: 'length' }).text).toBe('a\nbb\nccc');
    expect(clean('a\nb\nc', { sort: 'reverse' }).text).toBe('c\nb\na');
  });

  it('collapses blank runs and spaces', () => {
    expect(clean('a\n\n\n\nb', { collapseBlank: true }).text).toBe('a\n\nb');
    expect(clean('a    b \t c', { collapseSpaces: true }).text).toBe('a b c');
  });

  it('finds and replaces as plain text or as a regex, per line', () => {
    expect(clean('a.b\na.b', { find: '.', replace: '-' }).text).toBe('a-b\na-b');
    expect(clean('x1\ny22', { find: '(\\w)(\\d+)', replace: '$2$1', findIsRegex: true }).text).toBe('1x\n22y');
    expect(clean('Foo foo', { find: 'foo', replace: 'bar', findIgnoreCase: true }).text).toBe('bar bar');
    expect(clean('a$b', { find: '$', replace: '$&' }).text).toBe('a$&b');
    expect(cleanText('x', { ...DEFAULT_CLEAN, find: '(', findIsRegex: true })).toEqual({ ok: false, reason: 'regex' });
  });

  it('numbers lines and wraps them, and reports what was removed', () => {
    const r = clean('a\nb\n\nc', { removeBlank: true, numberLines: true, prefix: '[', suffix: ']' });
    expect(r.text).toBe('1. [a]\n2. [b]\n3. [c]');
    expect(r.removed).toBe(1);
  });
});

describe('lorem and fake data', () => {
  it('is repeatable with a seed and differs between seeds', () => {
    expect(lorem('paragraphs', 2, false, rngFor(7))).toBe(lorem('paragraphs', 2, false, rngFor(7)));
    expect(lorem('paragraphs', 2, false, rngFor(7))).not.toBe(lorem('paragraphs', 2, false, rngFor(8)));
  });

  it('counts what it is asked for', () => {
    expect(lorem('words', 12, false, rngFor(1)).split(' ')).toHaveLength(12);
    expect(lorem('paragraphs', 3, false, rngFor(1)).split('\n\n')).toHaveLength(3);
    expect(lorem('sentences', 4, false, rngFor(1)).match(/\./g)).toHaveLength(4);
    expect(loremSentence(rngFor(3))).toMatch(/^[A-Z][^.]+\.$/);
  });

  it('can open with the classic line', () => {
    expect(lorem('words', 8, true, rngFor(1)).startsWith('lorem ipsum dolor sit amet ')).toBe(true);
    expect(lorem('paragraphs', 1, true, rngFor(1)).startsWith('Lorem ipsum dolor sit amet')).toBe(true);
    expect(lorem('words', 2, true, rngFor(1))).toBe('lorem ipsum');
  });

  it('makes records with the chosen fields', () => {
    const rows = fakeRecords(5, FAKE_FIELDS, rngFor(42));
    expect(rows).toHaveLength(5);
    expect(Object.keys(rows[0]!)).toEqual([...FAKE_FIELDS]);
    expect(rows[0]!.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(rows[0]!.email).toMatch(/^[a-z.]+\d{2}@example\.(com|org|net)$/);
    expect(rows[0]!.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(fakeRecords(3, ['firstName'], rngFor(1))).toEqual(fakeRecords(3, ['firstName'], rngFor(1)));
    expect(fakeRecords(0, ['id'])).toHaveLength(1);
  });
});

describe('readability', () => {
  it('counts syllables sensibly', () => {
    expect(countSyllables('cat')).toBe(1);
    expect(countSyllables('table')).toBe(2);
    expect(countSyllables('readability')).toBeGreaterThanOrEqual(4);
    expect(countSyllables('the')).toBe(1);
    expect(countSyllables('123')).toBe(0);
  });

  it('counts words and sentences', () => {
    expect(countText('The cat sat. The dog ran! Why?')).toMatchObject({ sentences: 3, words: 7 });
    expect(countText('no end punctuation').sentences).toBe(1);
    expect(countText('').sentences).toBe(0);
  });

  it('scores simple text easier than dense text', () => {
    const easy = readability(countText('The cat sat on the mat. The dog ran to the park. We had fun in the sun.'))!;
    const hard = readability(countText('Notwithstanding considerable epistemological disagreements, interdisciplinary investigators systematically reconsidered methodological presuppositions.'))!;
    expect(easy.fleschReadingEase).toBeGreaterThan(90);
    expect(hard.fleschReadingEase).toBeLessThan(10);
    expect(easy.averageGrade).toBeLessThan(hard.averageGrade);
    expect(readability(countText(''))).toBeNull();
    expect(easeBand(95)).toBe('very-easy');
    expect(easeBand(10)).toBe('very-hard');
  });
});

describe('slug and title case', () => {
  it('makes URL-safe slugs', () => {
    expect(slugify("Hello, World! It's Ünïcödé — ça va?")).toBe('hello-world-its-unicode-ca-va');
    expect(slugify('Straße & Æsop', { separator: '_', maxLength: 0, lowercase: true })).toBe('strasse_aesop');
    expect(slugify('Keep Case', { separator: '-', maxLength: 0, lowercase: false })).toBe('Keep-Case');
    expect(slugify('日本語 text')).toBe('日本語-text');
    expect(slugify('  ---  ')).toBe('');
  });

  it('cuts to a length at a word edge', () => {
    expect(slugify('the quick brown fox jumps over', { separator: '-', maxLength: 17, lowercase: true })).toBe('the-quick-brown');
    expect(slugify('abcdefghij', { separator: '-', maxLength: 4, lowercase: true })).toBe('abcd');
  });

  it('writes the three title styles', () => {
    expect(titleCase('the lord of the rings: a tale of two cities', 'ap')).toBe('The Lord of the Rings: A Tale of Two Cities');
    expect(titleCase('what to do when it is over', 'ap')).toBe('What to Do When It Is Over');
    expect(titleCase('the lord of the rings', 'all')).toBe('The Lord Of The Rings');
    expect(titleCase('well-known facts. second one! third', 'sentence')).toBe('Well-known facts. Second one! Third');
    expect(titleCase('a state-of-the-art tool', 'ap')).toBe('A State-of-the-Art Tool');
  });
});

describe('ciphers', () => {
  it('round-trips Morse', () => {
    expect(toMorse('SOS 2026')).toBe('... --- ... / ..--- ----- ..--- -....');
    expect(fromMorse('... --- ... / ..--- ----- ..--- -....')).toBe('SOS 2026');
    expect(fromMorse('·−·· ·')).toBe('LE');
    expect(fromMorse('.-.-.-.-.-.-.-')).toBeNull();
    expect(toMorse('hi?')).toBe('.... .. ..--..');
  });

  it('spells the NATO alphabet', () => {
    expect(toNato('Ab 7')).toBe('Alfa Bravo\nSeven');
  });

  it('shifts letters, keeping case and other characters', () => {
    expect(caesar('Hello, World!', 13)).toBe('Uryyb, Jbeyq!');
    expect(caesar(caesar('Hello', 5), -5)).toBe('Hello');
    expect(caesar('abc', 26)).toBe('abc');
    expect(atbash('Hello')).toBe('Svool');
    expect(atbash(atbash('Round Trip'))).toBe('Round Trip');
  });

  it('does Vigenère with the textbook example', () => {
    expect(vigenere('ATTACKATDAWN', 'LEMON')).toBe('LXFOPVEFRNHR');
    expect(vigenere('LXFOPVEFRNHR', 'LEMON', true)).toBe('ATTACKATDAWN');
    expect(vigenere('Hi there', 'k e y')).toBe(vigenere('Hi there', 'KEY'));
    expect(vigenere('x', '123')).toBeNull();
  });
});

describe('unicode', () => {
  it('describes code points', () => {
    const { items } = inspectCodePoints('Aé😀');
    expect(items.map((i) => i.hex)).toEqual(['U+0041', 'U+00E9', 'U+1F600']);
    expect(items[1]).toMatchObject({ utf8: 'C3 A9', utf16: '00E9', entity: '&#233;', category: 'letter' });
    expect(items[2]).toMatchObject({ utf8: 'F0 9F 98 80', utf16: 'D83D DE00' });
    expect(categoryOf('5')).toBe('number');
    expect(categoryOf('!')).toBe('punctuation');
    expect(categoryOf('€')).toBe('symbol');
    expect(categoryOf(' ')).toBe('separator');
    expect(categoryOf('́')).toBe('mark');
  });

  it('truncates long input and measures text four ways', () => {
    expect(inspectCodePoints('abcdef', 3)).toMatchObject({ truncated: true, total: 6 });
    expect(textSizes('é😀')).toEqual({ codePoints: 3, graphemes: 2, utf8Bytes: 7, utf16Units: 4 });
  });

  it('normalises and reads code notation', () => {
    expect(normalizeText('é', 'NFC')).toBe('é');
    expect(normalizeText('é', 'NFD')).toHaveLength(2);
    expect(normalizeText('ﬁ', 'NFKC')).toBe('fi');
    expect(charFromCode('U+1F600')).toBe('😀');
    expect(charFromCode('&#233;')).toBe('é');
    expect(charFromCode('0x41')).toBe('A');
    expect(charFromCode('D800')).toBeNull();
    expect(charFromCode('110000')).toBeNull();
    expect(charFromCode('zz')).toBeNull();
  });
});

describe('keywords', () => {
  const text = 'The quick brown fox jumps over the lazy dog. The quick fox is quick. Foxes and dogs run, but the quick fox wins.';
  const base = { size: 1 as const, ignoreStopWords: true, minLength: 3, top: 10 };

  it('tokenizes words with apostrophes and hyphens', () => {
    expect(tokenize("Don't stop-motion ’til 42")).toEqual(["don't", 'stop-motion', 'til', '42']);
  });

  it('ranks words and reports density', () => {
    const r = keywordDensity(text, base);
    expect(r.rows[0]).toMatchObject({ phrase: 'quick', count: 4 });
    expect(r.rows[1]).toMatchObject({ phrase: 'fox', count: 3 });
    expect(r.rows.some((row) => row.phrase === 'the')).toBe(false);
    expect(r.totalWords).toBe(23);
    const sum = r.rows.reduce((n, row) => n + row.density, 0);
    expect(sum).toBeCloseTo(100, 5);
  });

  it('counts phrases, and keeps stop words when asked', () => {
    expect(keywordDensity(text, { ...base, size: 2 }).rows[0]).toMatchObject({ phrase: 'quick fox', count: 2 });
    expect(keywordDensity(text, { ...base, ignoreStopWords: false }).rows).toContainEqual(expect.objectContaining({ phrase: 'the', count: 4 }));
    expect(keywordDensity('', base)).toEqual({ rows: [], totalWords: 0, unique: 0 });
  });
});
