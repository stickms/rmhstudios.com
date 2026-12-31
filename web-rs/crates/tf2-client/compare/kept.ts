/** Settings as anybody could have them, and the text they are kept as. */
import { defaultSettings, loadSettings, saveSettings, type GameSettings } from '@/lib/tf2-game/client/settings';
import type { Dice } from './dice';

export const GAMES = ['tf2', 'hl2', 'portal', 'csgo'] as const;
const HOSTILE: unknown[] = [
  null,
  0,
  -1,
  1e9,
  0.5,
  2,
  16,
  3.7,
  true,
  false,
  '',
  'low',
  'on',
  'off',
  'dot',
  'crosshair4',
  'rgb(1 2 3)',
  'rgb(1 2 3);x',
  'url(x)',
  [],
  {},
  ['KeyA', 5, '<b>', 'KeyB', 'KeyC'],
  [''],
  ['ü'],
];

/** A record with some of its values another's. */
function harmed(d: Dice, of: unknown): unknown {
  if (d.chance(0.12)) return d.pick(HOSTILE);
  if (!of || typeof of !== 'object' || Array.isArray(of)) return of;
  const out: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(of)) if (!d.chance(0.08)) out[key] = harmed(d, value);
  if (d.chance(0.2)) out[d.pick(['hack', 'jump', 'menu', 'slot4', 'fov', 'sensitivity'])] = d.pick(HOSTILE);
  return out;
}

/** Settings anybody could have, and the text they are kept as. */
export function some(d: Dice, game: (typeof GAMES)[number]): { text: string; settings: GameSettings } {
  let text = JSON.stringify(harmed(d, defaultSettings(game)));
  if (d.chance(0.05)) text = text.slice(0, d.upTo(text.length));
  const storage = { getItem: () => text, setItem: () => undefined };
  return { text, settings: loadSettings(game, storage) };
}
export function written(game: (typeof GAMES)[number], settings: GameSettings): string {
  let text = '';
  saveSettings(game, settings, {
    getItem: () => null,
    setItem: (_, value) => (text = value),
  });
  return text;
}
