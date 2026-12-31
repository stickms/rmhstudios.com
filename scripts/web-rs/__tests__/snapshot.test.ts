/**
 * `web-rs/data` against the sources it was taken from, with no build: every coin and price, and the data of the pages
 * React draws. The keys only `bridge.ts` can work out are left to `snapshot.ts --check`.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { GAME_SCORE_RULES } from '@/lib/game/registry';
import { SHOP_ITEMS } from '@/lib/shop/catalog';
import { resolveEquippedCosmetics } from '@/lib/shop/equipped';
import { arcadeLists } from '../arcade-lists';
import { pageData } from '../data';
import { playLists } from '../play-lists';
import { DATA, EXCLUDED, KEPT, snapshot } from '../snapshot';

const committed = (key: string) => JSON.parse(readFileSync(join(DATA, `${key}.json`), 'utf8'));

/** `Intl` writes these, so another Node may write them differently: `--check` holds them to the build's. */
function withoutIntl(key: string, value: Record<string, unknown>) {
  const names: Record<string, string> = {
    'data.credits': 'numbers',
    'data.profile-settings': 'months',
    'api.play': 'timeZones',
  };
  return Object.fromEntries(Object.entries(value).filter(([name]) => name !== names[key]));
}

const same = (key: string, value: unknown) => {
  const file = committed(key);
  if (Array.isArray(file)) expect(file, key).toEqual(value);
  else expect(withoutIntl(key, file), key).toEqual(withoutIntl(key, value as Record<string, unknown>));
};

describe('web-rs/data', () => {
  it('lists no key as both kept and excluded', () => {
    expect(Object.keys(KEPT).filter((key) => key in EXCLUDED)).toEqual([]);
  });

  it('refuses a key that neither list names', () => {
    expect(() => snapshot({ unheardOf: 1 })).toThrow('unheardOf');
  });

  it('has the coins, prices and rules of the catalogues', () => {
    const fresh = snapshot({
      api: {
        shop: SHOP_ITEMS,
        cosmetics: Object.fromEntries(SHOP_ITEMS.map((item) => [item.id, resolveEquippedCosmetics([item.id])])),
        scoreRules: GAME_SCORE_RULES,
        achievements: ACHIEVEMENTS,
        arcade: arcadeLists(),
        play: playLists(),
      },
    });
    for (const [key, value] of Object.entries(fresh)) same(key, value);
  });

  it('has what the pages take from the React app', () => {
    const data = pageData({});
    // The widgets' addresses are the build's.
    const fresh = snapshot({ data });
    expect(Object.keys(fresh).sort()).toEqual(
      Object.keys(KEPT)
        .filter((key) => key.startsWith('data.'))
        .sort(),
    );
    for (const [key, value] of Object.entries(fresh)) same(key, value);
  });
});
