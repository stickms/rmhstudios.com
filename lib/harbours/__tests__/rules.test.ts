import { describe, expect, it } from 'vitest';
import type { Goods } from '@/lib/harbours/harbours.contract';
import { answerTo, SAIL_MS, type Terms, type Word } from '@/lib/harbours/rules';
import { answerVoyageBody, MAX_WORDS, openHarbourBody, sendVoyageBody } from '@/lib/harbours/schema';

const NOW = 1_800_000_000_000;
const lying: Terms = {
  cargo: { plate: 100, gear: 20 },
  take: { plate: 100, gear: 20 },
  pay: { glass: 50 },
  state: 'open',
  turn: 'to',
  rev: 1,
  dueAt: new Date(NOW - 1),
};
const at = (over: Partial<Terms>): Terms => ({ ...lying, ...over });
const agree: Word = { rev: 1, say: 'agree' };
const end: Word = { rev: 1, say: 'end' };
const offer: Word = {
  rev: 1,
  say: 'offer',
  take: { plate: 60 },
  pay: { glass: 20 },
};

describe('what a word makes of a voyage', () => {
  it('is agreed by the one who was asked, and the ship sails home', () => {
    expect(answerTo(lying, 'to', agree, NOW)).toEqual({
      do: 'set',
      data: { state: 'agreed', dueAt: new Date(NOW + SAIL_MS) },
    });
    expect(answerTo(lying, 'from', agree, NOW)).toEqual({
      do: 'refuse',
      code: 'moved_on',
    });
  });

  it('goes to and fro, and never for more than the ship carries', () => {
    expect(answerTo(lying, 'to', offer, NOW)).toEqual({
      do: 'set',
      data: { take: { plate: 60 }, pay: { glass: 20 }, turn: 'from' },
    });
    expect(answerTo(at({ turn: 'from', rev: 2 }), 'from', { ...offer, rev: 2 }, NOW)).toMatchObject({
      data: { turn: 'to' },
    });
    for (const take of [{ plate: 101 }, { motor: 1 }] as Goods[])
      expect(answerTo(lying, 'to', { ...offer, take }, NOW)).toEqual({
        do: 'refuse',
        code: 'bad_input',
      });
    expect(answerTo(at({ rev: MAX_WORDS }), 'to', { ...offer, rev: MAX_WORDS }, NOW)).toEqual({
      do: 'refuse',
      code: 'full',
    });
  });

  it('answers only once the ship is there, but the sender calls it back at any time', () => {
    const sailing = at({ dueAt: new Date(NOW + 1000) });
    for (const word of [agree, offer, end])
      expect(answerTo(sailing, 'to', word, NOW)).toEqual({
        do: 'refuse',
        code: 'at_sea',
      });
    expect(answerTo(sailing, 'from', end, NOW)).toMatchObject({
      data: { state: 'home' },
    });
    expect(answerTo(at({ turn: 'from' }), 'to', end, NOW)).toMatchObject({
      data: { state: 'home' },
    });
  });

  it('counts a word once that was sent twice', () => {
    expect(answerTo(at({ state: 'agreed', rev: 2 }), 'to', agree, NOW)).toEqual({ do: 'said' });
    expect(answerTo(at({ state: 'home', rev: 2 }), 'from', end, NOW)).toEqual({
      do: 'said',
    });
    const said = at({
      take: { plate: 60 },
      pay: { glass: 20 },
      turn: 'from',
      rev: 2,
    });
    expect(answerTo(said, 'to', offer, NOW)).toEqual({ do: 'said' });
    expect(answerTo(said, 'to', { ...offer, pay: { glass: 21 } }, NOW)).toEqual({ do: 'refuse', code: 'moved_on' });
  });

  it('never lets anybody agree to terms they have not seen', () => {
    expect(answerTo(at({ rev: 3 }), 'to', agree, NOW)).toEqual({
      do: 'refuse',
      code: 'moved_on',
    });
    // It ended meanwhile, and not by their agreeing.
    expect(answerTo(at({ state: 'home', rev: 2 }), 'to', agree, NOW)).toEqual({
      do: 'refuse',
      code: 'moved_on',
    });
  });
});

describe('what the endpoints take in', () => {
  const id = 'a'.repeat(32);
  it('wants whole goods in whole numbers', () => {
    const send = (cargo: unknown, pay: unknown = {}) => sendVoyageBody.safeParse({ id, to: id, cargo, pay }).success;
    expect(send({ plate: 5 })).toBe(true);
    for (const bad of [{}, { plate: 0 }, { plate: 1.5 }, { plate: -4 }, { __proto: 3 }, { 'a b': 3 }])
      expect(send(bad)).toBe(false);
    expect(send(Object.fromEntries('abcdefghi'.split('').map((item) => [item, 1])))).toBe(false);
  });

  it('wants terms with an offer and with nothing else', () => {
    const say = (body: object) => answerVoyageBody.safeParse({ id, rev: 1, ...body }).success;
    expect(say({ say: 'offer', take: { plate: 1 }, pay: {} })).toBe(true);
    expect(say({ say: 'offer', take: { plate: 1 } })).toBe(false);
    expect(say({ say: 'agree', take: { plate: 1 }, pay: {} })).toBe(false);
  });

  it('wants the epoch of a hosted world, and few words', () => {
    const open = (body: object) =>
      openHarbourBody.safeParse({
        game: 'industrial-messiah',
        name: 'Eden',
        ...body,
      }).success;
    expect(open({})).toBe(true);
    expect(open({ world: 'w' })).toBe(false);
    expect(open({ world: 'w', epoch: 3 })).toBe(true);
    expect(open({ about: { knows: 'x'.repeat(5000) } })).toBe(false);
  });
});
