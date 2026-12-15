import { describe, expect, it } from 'vitest';
import {
  BUILD_LIMITS,
  buildItemIds,
  buildToText,
  decodeShareCode,
  encodeShareCode,
  gameBuildToDraft,
  normalizeBuild,
  parseImportInput,
  type BuildDraft,
} from '../build';

const draft: BuildDraft = {
  heroId: 15,
  name: 'Spirit Bebop',
  description: 'Hook, then bomb.\n\nSell the boots late. Ünïcödé ok',
  phases: [
    {
      name: 'Lane',
      note: null,
      items: [
        { itemId: 11, note: null },
        { itemId: 12, note: 'If needed' },
      ],
    },
    { name: 'Late', note: 'Pick one', items: [{ itemId: 13, note: null }] },
  ],
  abilityOrder: [1, 2, 1, 3],
};

describe('normalizeBuild', () => {
  it('keeps a clean build as it is', () => {
    expect(normalizeBuild(draft)).toEqual({ ok: true, draft });
  });

  it('names the first problem', () => {
    expect(normalizeBuild({ ...draft, heroId: 0 })).toEqual({ ok: false, problem: 'hero' });
    expect(normalizeBuild({ ...draft, name: '  \n ' })).toEqual({ ok: false, problem: 'name' });
    expect(normalizeBuild({ ...draft, phases: [{ name: 'x', items: [] }] })).toEqual({ ok: false, problem: 'items' });
    expect(normalizeBuild('nope')).toEqual({ ok: false, problem: 'hero' });
  });

  it('drops empty phases, repeats, unknown items and stray abilities, and caps text', () => {
    const r = normalizeBuild(
      {
        heroId: 15,
        name: `  ${'x'.repeat(200)}\u0007 `,
        description: 'a\r\n\r\n\r\n\r\nb',
        phases: [
          { name: 'Empty', items: [] },
          {
            name: 'Lane',
            items: [{ itemId: 11 }, { itemId: 11 }, { itemId: 99 }, { itemId: -1 }, { itemId: 12, note: 5 }],
          },
        ],
        abilityOrder: [1, 7, 2, 'x'],
      },
      { knownItems: new Set([11, 12]), knownAbilities: new Set([1, 2]) },
    );
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    expect(r.draft.name).toHaveLength(BUILD_LIMITS.name);
    expect(r.draft.description).toBe('a\n\nb');
    expect(r.draft.phases).toEqual([
      {
        name: 'Lane',
        note: null,
        items: [
          { itemId: 11, note: null },
          { itemId: 12, note: null },
        ],
      },
    ]);
    expect(r.draft.abilityOrder).toEqual([1, 2]);
  });

  it('caps phases and items', () => {
    const many = Array.from({ length: 12 }, (_, i) => ({
      name: `P${i}`,
      items: Array.from({ length: 40 }, (_, j) => ({ itemId: i * 100 + j + 1 })),
    }));
    const r = normalizeBuild({ heroId: 1, name: 'n', phases: many });
    expect(r.ok && r.draft.phases.length).toBe(BUILD_LIMITS.phases);
    expect(r.ok && r.draft.phases[0]!.items.length).toBe(BUILD_LIMITS.itemsPerPhase);
  });
});

describe('share code', () => {
  it('round-trips a build, notes and non-Latin text included', () => {
    const code = encodeShareCode(draft);
    expect(code.startsWith('DLB1.')).toBe(true);
    expect(code).toMatch(/^DLB1\.[A-Za-z0-9_-]+$/);
    expect(normalizeBuild(decodeShareCode(code))).toEqual({ ok: true, draft });
  });

  it('refuses anything that is not a code', () => {
    expect(decodeShareCode('hello')).toBeNull();
    expect(decodeShareCode('DLB1.***')).toBeNull();
    expect(decodeShareCode(`DLB1.${'A'.repeat(30_000)}`)).toBeNull();
    expect(decodeShareCode('DLB1.bm90IGpzb24')).toBeNull();
  });
});

describe('gameBuildToDraft', () => {
  const entry = {
    hero_build: {
      hero_id: 15,
      hero_build_id: 192645,
      author_account_id: 84801726,
      version: 22,
      name: 'spirit - pctt',
      description: 'pctt123.tv',
      details: {
        mod_categories: [
          {
            name: 'Lane',
            description: '',
            mods: [
              { ability_id: 11, annotation: null },
              { ability_id: 12, annotation: 'If needed' },
            ],
          },
          { name: 'Empty', mods: [] },
        ],
        ability_order: {
          currency_changes: [
            { ability_id: 1, currency_type: 2, delta: -1 },
            { ability_id: 2, currency_type: 1, delta: -1 },
          ],
        },
      },
    },
    num_favorites: 3,
  };

  it('reads the phases, the ability order and the ids', () => {
    expect(gameBuildToDraft(entry)).toEqual({
      gameBuildId: 192645,
      gameVersion: 22,
      authorAccountId: 84801726,
      draft: {
        heroId: 15,
        name: 'spirit - pctt',
        description: 'pctt123.tv',
        phases: [
          {
            name: 'Lane',
            note: null,
            items: [
              { itemId: 11, note: null },
              { itemId: 12, note: 'If needed' },
            ],
          },
        ],
        abilityOrder: [1, 2],
      },
    });
  });

  it('refuses a build with no items or no ids', () => {
    expect(gameBuildToDraft({ hero_build: { hero_id: 1, hero_build_id: 2, details: {} } })).toBeNull();
    expect(gameBuildToDraft({})).toBeNull();
  });
});

describe('parseImportInput', () => {
  it.each([
    ['192645', { kind: 'game', buildId: 192645 }],
    ['ID 192645', { kind: 'game', buildId: 192645 }],
    ['Build ID: 192645', { kind: 'game', buildId: 192645 }],
    ['#192645', { kind: 'game', buildId: 192645 }],
    ['https://rmhstudios.com/deadlock/b/abc123xyz', { kind: 'site', slug: 'abc123xyz' }],
    ['/deadlock/b/abc123xyz?x=1', { kind: 'site', slug: 'abc123xyz' }],
    ['DLB1.eyJ9', { kind: 'code', code: 'DLB1.eyJ9' }],
  ])('%s', (input, out) => {
    expect(parseImportInput(input)).toEqual(out);
  });

  it.each(['', 'hello', '99999999999', '12 34', '/deadlock/b/AB'])('refuses %j', (input) => {
    expect(parseImportInput(input)).toBeNull();
  });
});

describe('buildItemIds and buildToText', () => {
  it('lists each item once', () => {
    expect(
      buildItemIds({ phases: [...draft.phases, { name: 'x', note: null, items: [{ itemId: 11, note: null }] }] }),
    ).toEqual([11, 12, 13]);
  });

  it('writes a line a phase and the ability slots', () => {
    const text = buildToText(
      draft,
      {
        hero: 'Bebop',
        item: (id) => `Item ${id}`,
        abilitySlot: (id) => (id <= 4 ? id : null),
        phase: (i) => `Phase ${i + 1}`,
        abilityLine: 'Abilities',
      },
      'https://x/deadlock/b/abc123',
    );
    expect(text).toBe(
      'Bebop: Spirit Bebop\nLane: Item 11, Item 12 (If needed)\nLate: Item 13\nAbilities: 1 2 1 3\nhttps://x/deadlock/b/abc123',
    );
  });
});
