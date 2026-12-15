import { describe, expect, it } from 'vitest';
import { heroAliases, itemNameIndex, plainAnswer, readQuestion, readReply, trimHistory } from '../advisor';

const HEROES = [
  { id: 1, name: 'Infernus' },
  { id: 2, name: 'Seven' },
  { id: 6, name: 'Abrams' },
  { id: 13, name: 'Haze' },
  { id: 15, name: 'Bebop' },
  { id: 17, name: 'Grey Talon' },
  { id: 18, name: 'Mo & Krill' },
  { id: 4, name: 'Lady Geist' },
  { id: 52, name: 'Mirage' },
];

describe('heroAliases', () => {
  it('knows full names and the words only one hero has', () => {
    const a = heroAliases(HEROES);
    expect(a.get('grey talon')).toBe(17);
    expect(a.get('talon')).toBe(17);
    expect(a.get('mo and krill')).toBe(18);
    expect(a.get('krill')).toBe(18);
    expect(a.get('geist')).toBe(4);
    expect(a.has('mo')).toBe(false);
  });
});

describe('readQuestion', () => {
  it.each([
    ['Best build for Haze against Seven and Infernus', null, 13, [2, 1]],
    ['bebop vs haze', null, 15, [13]],
    ['What counters Lady Geist?', null, null, [4]],
    ['How do I beat Seven as Haze', null, 13, [2]],
    ['Items for Mo & Krill into talon', null, 18, [17]],
    ['what should I buy against mirage', 15, 15, [52]],
    ['give me a spirit build', 6, 6, []],
    ['give me a spirit build', null, null, []],
  ])('%s', (q, picked, subject, enemies) => {
    expect(readQuestion(q, HEROES, picked)).toEqual({ subject, enemies });
  });

  it('does not find a hero inside another word', () => {
    expect(readQuestion('sevenfold hazelnut', HEROES, null)).toEqual({ subject: null, enemies: [] });
  });
});

describe('readReply', () => {
  const ctx = {
    itemsByName: itemNameIndex([
      { id: 11, name: 'Basic Magazine' },
      { id: 12, name: 'Extra Spirit' },
      { id: 13, name: 'Curse' },
    ]),
    abilityBySlot: new Map([
      [1, 101],
      [2, 102],
      [3, 103],
      [4, 104],
    ]),
    subject: 15,
  };

  it('reads the answer and a build, dropping items the game does not have', () => {
    const raw =
      '```json\n' +
      JSON.stringify({
        answer: '**Go spirit.** Buy Curse vs Haze.',
        build: {
          name: 'Spirit Bebop',
          phases: [
            { name: 'Lane', items: ['Extra Spirit', { item: 'basic magazine', note: 'early' }, 'Made Up Item'] },
            { name: 'Empty', items: ['Nope'] },
            { name: 'Late', items: [{ item: 'Curse' }] },
          ],
          abilityOrder: [1, 2, 9, 1, 4],
        },
      }) +
      '\n```';
    const r = readReply(raw, ctx);
    expect(r.answer).toBe('Go spirit. Buy Curse vs Haze.');
    expect(r.build).toEqual({
      heroId: 15,
      name: 'Spirit Bebop',
      description: 'Go spirit. Buy Curse vs Haze.',
      phases: [
        {
          name: 'Lane',
          note: null,
          items: [
            { itemId: 12, note: null },
            { itemId: 11, note: 'early' },
          ],
        },
        { name: 'Late', note: null, items: [{ itemId: 13, note: null }] },
      ],
      abilityOrder: [101, 102, 101, 104],
    });
  });

  it('takes a reply that is not JSON as the answer, with no build', () => {
    expect(readReply('Just buy Curse.', ctx)).toEqual({ answer: 'Just buy Curse.', build: null });
  });

  it('has no build when no item survives or there is no hero', () => {
    const raw = JSON.stringify({ answer: 'x', build: { name: 'b', phases: [{ name: 'p', items: ['Fake'] }] } });
    expect(readReply(raw, ctx).build).toBeNull();
    expect(
      readReply(JSON.stringify({ answer: 'x', build: { phases: [] } }), { ...ctx, subject: null }).build,
    ).toBeNull();
  });
});

describe('plainAnswer and trimHistory', () => {
  it('flattens markup the page does not draw', () => {
    expect(plainAnswer('### Head\n* one\n| a | b |\n[link](http://x) `code`')).toBe('## Head\n- one\n\nlink code');
  });

  it('keeps the last turns, capped', () => {
    const turns = Array.from({ length: 10 }, (_, i) => ({ role: 'user' as const, content: `${i}`.repeat(2000) }));
    const out = trimHistory(turns);
    expect(out).toHaveLength(6);
    expect(out[0]!.content.startsWith('4')).toBe(true);
    expect(out[0]!.content).toHaveLength(1200);
    expect(trimHistory([{ role: 'system' as never, content: 'x' }])).toEqual([]);
  });
});
