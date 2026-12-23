import { describe, expect, it } from 'vitest';
import {
  BINGO_LIMITS,
  DEFAULT_SETUP,
  bingoPath,
  callLetter,
  callPool,
  cardLines,
  cardProgress,
  dealCards,
  dealKey,
  drawCall,
  estimateWidth,
  fitText,
  goalOf,
  hasFreeSquare,
  headerLetters,
  itemsNeeded,
  parseBingoItems,
  parsePlay,
  parseSetup,
  readBingoHash,
  storedSetup,
  type BingoCard,
  type BingoSetup,
} from '@/lib/toolbox/bingo';
import { BINGO_AI_LIMITS, BingoAiAnswerError, parseBingoAiAnswer } from '@/lib/toolbox/bingo-ai';
import { unpackSetup } from '@/lib/toolbox/bingo-link';
import { seededWords } from '@/lib/toolbox/random';

const words = (n: number) => Array.from({ length: n }, (_, i) => `word ${i + 1}`).join('\n');
const setup = (over: Partial<BingoSetup> = {}): BingoSetup => ({
  ...DEFAULT_SETUP,
  text: words(40),
  seed: 'abc',
  ...over,
});
const values = (card: BingoCard) => card.cells.flatMap((c) => (c.type === 'item' ? [c.value] : []));
const at = (card: BingoCard | undefined, i: number) => card?.cells[i];

describe('parseBingoItems', () => {
  it('reads one square a line and drops blanks and repeats', () => {
    expect(parseBingoItems(' Cat \n\ncat\nDog, big\n')).toEqual(['Cat', 'Dog, big']);
  });
  it('splits a single pasted line on commas or semicolons', () => {
    expect(parseBingoItems('a, b; c,,a')).toEqual(['a', 'b', 'c']);
    expect(parseBingoItems('just one')).toEqual(['just one']);
  });
  it('stops at the limit', () => {
    expect(parseBingoItems(words(BINGO_LIMITS.items + 20))).toHaveLength(BINGO_LIMITS.items);
  });
});

describe('word cards', () => {
  it('needs a full card of different squares, less the free centre', () => {
    expect(itemsNeeded(setup())).toBe(24);
    expect(itemsNeeded(setup({ free: false }))).toBe(25);
    expect(itemsNeeded(setup({ size: 4 }))).toBe(16);
    expect(itemsNeeded(setup({ size: 3 }))).toBe(8);
    expect(dealCards(setup({ text: words(23) }))).toEqual([]);
    expect(dealCards(setup({ text: words(24) }))).toHaveLength(10);
  });

  it.each([3, 4, 5] as const)('deals %i by %i cards with no repeat on a card and no two alike', (size) => {
    const cards = dealCards(setup({ size, cards: 200 }));
    expect(cards).toHaveLength(200);
    for (const card of cards) {
      expect(card.cells).toHaveLength(size * size);
      expect(new Set(values(card)).size).toBe(values(card).length);
      expect(at(card, Math.floor((size * size) / 2))?.type === 'free').toBe(size !== 4);
    }
    expect(new Set(cards.map((c) => JSON.stringify(c))).size).toBe(200);
  });

  it('is repeatable, and asking for more cards keeps the first ones', () => {
    expect(dealCards(setup({ cards: 5 }))).toEqual(dealCards(setup({ cards: 50 })).slice(0, 5));
    expect(dealCards(setup({ seed: 'other' }))).not.toEqual(dealCards(setup()));
  });

  it('puts every word on a fair share of cards', () => {
    const counts = new Map<string, number>();
    for (const card of dealCards(setup({ cards: 200 })))
      for (const v of values(card)) counts.set(v, (counts.get(v) ?? 0) + 1);
    // 200 cards x 24 squares / 40 words = 120 each.
    expect(counts.size).toBe(40);
    for (const n of counts.values()) expect(Math.abs(n - 120)).toBeLessThan(35);
  });
});

describe('number cards', () => {
  it('keeps 75-ball columns in their ranges', () => {
    for (const card of dealCards(setup({ kind: 'balls75', cards: 100 }))) {
      expect(new Set(values(card)).size).toBe(24);
      card.cells.forEach((cell, i) => {
        if (i === 12) expect(cell.type).toBe('free');
        else if (cell.type === 'item') expect(Math.floor((Number(cell.value) - 1) / 15)).toBe(i % 5);
      });
    }
    expect(at(dealCards(setup({ kind: 'balls75', free: false }))[0], 12)?.type).toBe('item');
  });

  it('makes valid 90-ball tickets', () => {
    for (const card of dealCards(setup({ kind: 'balls90', cards: 200 }))) {
      expect([card.rows, card.cols, values(card).length]).toEqual([3, 9, 15]);
      for (let r = 0; r < 3; r++)
        expect(card.cells.slice(r * 9, r * 9 + 9).filter((c) => c.type === 'item')).toHaveLength(5);
      for (let c = 0; c < 9; c++) {
        const column = [0, 1, 2].flatMap((r) => {
          const cell = card.cells[r * 9 + c];
          return cell?.type === 'item' ? [Number(cell.value)] : [];
        });
        expect(column.length).toBeGreaterThan(0);
        expect(column).toEqual([...column].sort((a, b) => a - b));
        for (const n of column) expect(Math.min(8, Math.floor(n / 10))).toBe(c);
      }
    }
  });

  it('calls the numbers of the game, with a letter for 75-ball', () => {
    expect(callPool({ kind: 'balls75', text: '' })).toHaveLength(75);
    expect(callPool({ kind: 'balls90', text: '' }).at(-1)).toBe('90');
    expect(['1', '15', '16', '45', '61', '75'].map((n) => callLetter('balls75', n)).join('')).toBe('BBINOO');
    expect(callLetter('balls90', '5')).toBe('');
  });
});

describe('dealKey', () => {
  it('changes only with what changes the cards', () => {
    const key = dealKey(setup());
    expect(dealKey(setup({ title: 'x', cards: 99, accent: '#000000', goal: 'full', freeText: 'y' }))).toBe(key);
    expect(dealKey(setup({ text: `${words(40)}\n\n` }))).toBe(key);
    expect(dealKey(setup({ size: 4 }))).not.toBe(key);
    expect(dealKey(setup({ seed: 'zzz' }))).not.toBe(key);
    expect(dealKey(setup({ kind: 'balls75' }))).toBe(dealKey(setup({ kind: 'balls75', text: 'other' })));
  });
});

describe('winning', () => {
  const card = dealCards(setup())[0]!;
  const ticket = dealCards(setup({ kind: 'balls90' }))[0]!;
  const mark = (cells: number[]) => (i: number) => cells.includes(i);

  it('counts rows, columns and diagonals on a square card, rows on a ticket', () => {
    expect(cardLines(card)).toHaveLength(12);
    expect(cardLines(ticket).map((l) => l.length)).toEqual([5, 5, 5]);
  });

  it('finds a line, using the free centre', () => {
    expect(cardProgress(card, 'line', mark([])).missing).toBe(4);
    expect(cardProgress(card, 'line', mark([10, 11, 13])).missing).toBe(1);
    expect(cardProgress(card, 'line', mark([10, 11, 13, 14]))).toEqual({ missing: 0, cells: [10, 11, 12, 13, 14] });
    expect(cardProgress(card, 'line', mark([0, 6, 18, 24])).cells).toEqual([0, 6, 12, 18, 24]);
    expect(cardProgress(card, 'line', mark([0, 1, 2, 3, 5, 9])).missing).toBeGreaterThan(0);
  });

  it('plays two lines, corners and full house', () => {
    expect(cardProgress(card, 'two-lines', mark([0, 1, 2, 3, 4])).missing).toBe(3);
    expect(cardProgress(card, 'two-lines', mark([0, 1, 2, 3, 4, 7, 17, 22])).missing).toBe(0);
    expect(cardProgress(card, 'corners', mark([0, 4, 20])).missing).toBe(1);
    expect(cardProgress(card, 'corners', mark([0, 4, 20, 24])).cells).toEqual([0, 4, 20, 24]);
    expect(cardProgress(card, 'full', () => true)).toMatchObject({ missing: 0 });
    expect(cardProgress(ticket, 'full', mark([])).missing).toBe(15);
    expect(cardProgress(ticket, 'full', () => true).cells).toHaveLength(15);
  });

  it('falls back to a line for a goal the card cannot have', () => {
    expect(goalOf({ kind: 'balls90', goal: 'corners' })).toBe('line');
    expect(goalOf({ kind: 'words', goal: 'corners' })).toBe('corners');
  });
});

describe('drawCall', () => {
  it('calls everything once, then nothing', () => {
    const pool = callPool({ kind: 'balls75', text: '' });
    const called: string[] = [];
    for (
      let next = drawCall(pool, called, seededWords(3));
      next !== null;
      next = drawCall(pool, called, seededWords(called.length))
    ) {
      called.push(next);
    }
    expect(called).toHaveLength(75);
    expect(new Set(called).size).toBe(75);
  });
});

describe('headerLetters', () => {
  it('splits only when there is one letter a column', () => {
    expect(headerLetters('BINGO', 5)).toEqual(['B', 'I', 'N', 'G', 'O']);
    expect(headerLetters('BINGO', 4)).toBeNull();
    expect(headerLetters('A BCD', 5)).toBeNull();
    expect(hasFreeSquare({ kind: 'words', size: 4, free: true })).toBe(false);
  });
});

describe('fitText', () => {
  it('sets short text large and long text smaller, without cutting words', () => {
    expect(fitText('7', { max: 0.44 }).size).toBe(0.44);
    const long = fitText('Somebody asks if everyone can see their screen');
    expect(long.size).toBeLessThan(0.23);
    expect(long.lines.join(' ')).toBe('Somebody asks if everyone can see their screen');
  });
  it('keeps every line inside the square', () => {
    for (const text of [
      'Honorificabilitudinitatibus',
      'a'.repeat(60),
      '長い日本語のマス目のテキスト',
      words(6).replaceAll('\n', ' '),
    ]) {
      const { size, lines } = fitText(text);
      for (const line of lines) expect(estimateWidth(line) * size).toBeLessThanOrEqual(0.88 + 1e-9);
      expect(lines.length * size * 1.15).toBeLessThanOrEqual(0.9);
    }
  });
  it('ends text that cannot fit with an ellipsis', () => {
    expect(fitText('many words here '.repeat(40)).lines.at(-1)).toMatch(/…$/);
  });
});

describe('saved and shared setups', () => {
  it('checks every field from outside', () => {
    expect(parseSetup(null)).toEqual(DEFAULT_SETUP);
    expect(
      parseSetup({ kind: 'x', size: 9, cards: 1e9, accent: 'red;}', seed: '../', goal: 1, title: 'T'.repeat(500) }),
    ).toEqual({
      ...DEFAULT_SETUP,
      cards: BINGO_LIMITS.cards,
      title: 'T'.repeat(BINGO_LIMITS.title),
    });
    expect(parsePlay({ key: 'k', called: ['1', 2], marks: { 0: [1, 99, 'a'], x: [1] } })).toEqual({
      key: 'k',
      called: ['1'],
      marks: { 0: [1] },
    });
  });

  it('comes back from what a saved set stores, with the same cards', () => {
    const full: BingoSetup = {
      ...DEFAULT_SETUP,
      title: 'Trip',
      text: Array.from({ length: 30 }, (_, i) => `Square ${i}`).join('\n'),
      freeText: 'Snacks',
      goal: 'full',
      seed: 'abcd2345',
    };
    for (const setup of [full, { ...full, size: 3 as const, free: false, freeText: '' }]) {
      expect(parseSetup({ ...storedSetup(setup), title: setup.title })).toEqual(setup);
    }
  });

  it('stores only what its kind uses and the defaults do not say', () => {
    const typed = { ...DEFAULT_SETUP, title: 'Trip', text: 'Cow\ncow\n\nTrain', freeText: 'Hi', seed: 'abcd2345' };
    expect(storedSetup(typed)).toEqual({ seed: 'abcd2345', text: 'Cow\nTrain', freeText: 'Hi' });
    expect(storedSetup({ ...typed, size: 4 })).toEqual({ seed: 'abcd2345', text: 'Cow\nTrain', size: 4 });
    expect(storedSetup({ ...typed, kind: 'balls90' })).toEqual({ kind: 'balls90', seed: 'abcd2345' });
  });

  it('keeps the defaults that saved sets were stored against', () => {
    // A set saved without a setting reads it from here, so a change would alter sets members already made.
    expect(DEFAULT_SETUP).toMatchObject({
      kind: 'words',
      header: 'BINGO',
      text: '',
      size: 5,
      free: true,
      freeText: '',
      cards: 10,
      accent: '#b33507',
      goal: 'line',
    });
  });

  it('gives a set, and each card of it, an address', () => {
    expect(bingoPath('k3m9x2wqpa')).toBe('/tools/bingo/k3m9x2wqpa');
    expect(bingoPath('k3m9x2wqpa', 6)).toBe('/tools/bingo/k3m9x2wqpa?card=7');
  });

  it('reads links from before a set had a page, and from before sets were saved', () => {
    expect(readBingoHash('#k3m9x2wqpa-7')).toEqual({ id: 'k3m9x2wqpa', packed: false, card: 6 });
    expect(readBingoHash('#k3m9x2wqpa')).toEqual({ id: 'k3m9x2wqpa', packed: false, card: null });
    expect(readBingoHash('#section')).toBeNull();
    expect(readBingoHash('#set=abc&card=3')).toEqual({ id: 'abc', packed: true, card: 2 });
    const old =
      'JY6xDsIwDER_BZk1QyFUSB1ZEAtdGLs4iYGoUSqlQSAQ_96zut09n8_-0RhzoI7eUwkzGaqxJoHvU9ikmEegp3CQAna6XM-9ZuRTYXnIbsgeYI5f7FhD9yIQtbxk1bc1iYhn7e92jSH2XrLirbO2bY6YPiZOADgoWieiL7HzYW8PLf0X';
    expect(unpackSetup(old)).toEqual({
      ...DEFAULT_SETUP,
      title: 'Old link',
      text: 'a\nb\nc',
      size: 3,
      seed: 'abcd2345',
    });
    for (const rubbish of ['not!base64', 'AAAA', '']) expect(unpackSetup(rubbish)).toBeNull();
  });
});

describe('parseBingoAiAnswer', () => {
  it('cleans, dedupes and caps the squares', () => {
    const answer = parseBingoAiAnswer(
      {
        title: ' "Road\ntrip" ',
        items: [
          '1. Red car',
          'red CAR',
          '- Toll booth',
          7,
          '',
          'x'.repeat(BINGO_AI_LIMITS.item + 1),
          'Cow',
          'Sheep',
          '3 cows',
        ],
      },
      4,
      ['COW'],
    );
    expect(answer).toEqual({ title: 'Road trip', items: ['Red car', 'Toll booth', 'Sheep', '3 cows'] });
  });
  it('rejects an answer with nothing to use', () => {
    for (const bad of [null, {}, { items: 'a' }, { items: [] }, { items: ['cow'] }]) {
      expect(() => parseBingoAiAnswer(bad, 10, ['Cow'])).toThrow(BingoAiAnswerError);
    }
  });
});
