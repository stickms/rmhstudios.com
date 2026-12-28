import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { isKnownWord, isMultiSyllableRhyme, isValidRhyme, loadRootWords } from '../dictionary-loader';

describe('Rhyme Time word list', () => {
  it('is what the script makes from the dictionary', () => {
    execFileSync('node_modules/.bin/tsx', ['scripts/gen-rhyme-words.ts', '--check'], { stdio: 'pipe' });
  }, 60_000);

  it('finds every word in it, the first and the last included', () => {
    const words = readFileSync('data/rmhbox/rhyme-time/rhymes.txt', 'latin1').trimEnd().split('\n');
    expect(words.length).toBeGreaterThan(100_000);
    const missed = words.filter((line) => !isKnownWord(line.slice(0, line.indexOf(' '))));
    expect(missed).toEqual([]);
  });

  it('knows no other word', () => {
    for (const word of ['', 'a a', 'aaaaaa', 'zzzzzz', 'qwrt', 'tostring', '__proto__']) {
      expect(isKnownWord(word), word).toBe(false);
      expect(isValidRhyme(word, 'tree'), word).toBe(false);
    }
  });

  it('rhymes by sound, whatever the spelling or the stress', () => {
    expect(isValidRhyme('blue', 'shoe')).toBe(true);
    expect(isValidRhyme('through', 'shoe')).toBe(true);
    expect(isValidRhyme('cough', 'though')).toBe(false);
    // Two ways of saying "read" and "live".
    for (const word of ['bed', 'need']) expect(isValidRhyme(word, 'read'), word).toBe(true);
    for (const word of ['give', 'five']) expect(isValidRhyme(word, 'live'), word).toBe(true);
  });

  it('never takes the root word itself, and takes a hyphenated word by its last part', () => {
    expect(isValidRhyme('tree', 'tree')).toBe(false);
    expect(isValidRhyme('well-being', 'seeing')).toBe(true);
    expect(isValidRhyme('being-well', 'seeing')).toBe(false);
  });

  it('counts syllables', () => {
    expect(isMultiSyllableRhyme('degree', 1)).toBe(true);
    expect(isMultiSyllableRhyme('sea', 1)).toBe(false);
    expect(isMultiSyllableRhyme('well-being', 2)).toBe(true);
  });

  it('has every root word, with something to rhyme', () => {
    const words = loadRootWords();
    expect(words.length).toBeGreaterThan(50);
    expect(words.filter((w) => w.syllableCount < 1 || !isKnownWord(w.word))).toEqual([]);
  });
});
