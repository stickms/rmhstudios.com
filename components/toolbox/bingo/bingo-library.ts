/** What this device keeps for the bingo pages: sets made without an account, and the game in play on each set. */
import { readJson, removeKey, writeJson } from '@/lib/core/persist';
import { HttpError } from '@/lib/http';
import {
  BINGO_ID_ALPHABET,
  emptyPlay,
  parsePlay,
  parseSetup,
  sameSetup,
  savedSetup,
  type BingoPlay,
  type BingoSetup,
} from '@/lib/toolbox/bingo';
import type { BingoStore } from '@/lib/toolbox/bingo-sync';
import { customAlphabet } from '@/lib/toolbox/ids';

const SETS_KEY = 'rmh.toolbox.bingo.sets';
const GAMES_KEY = 'rmh.toolbox.bingo.games';
const DEVICE_MAX = 50;
const GAMES_MAX = 40;
/** The one draft, and the one set opened from a link, that the page kept before it kept sets. */
const OLD_KEYS = ['rmh.toolbox.bingo.draft', 'rmh.toolbox.bingo.link'];

const newDeviceId = customAlphabet(BINGO_ID_ALPHABET, 10);
/** A set on this device has an address too, which no other device can open. */
export const isDeviceSet = (id: string) => id.startsWith('device-');

export interface DeviceSet {
  id: string;
  setup: BingoSetup;
  updatedAt: number;
}
type Entries = Record<string, unknown>;

const record = (value: unknown): Entries | undefined =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Entries) : undefined;
const time = (value: unknown) => (typeof value === 'number' && Number.isFinite(value) ? value : 0);
const stored = (key: string) => readJson<Entries>(key, {}, { validate: record });

/** Last changed first. */
export function deviceSets(): DeviceSet[] {
  return Object.entries(stored(SETS_KEY))
    .filter(([id]) => isDeviceSet(id))
    .map(([id, value]) => {
      const entry = record(value) ?? {};
      return { id, setup: parseSetup(entry.setup), updatedAt: time(entry.at) };
    })
    .sort((a, b) => b.updatedAt - a.updatedAt);
}

function write(id: string, setup: BingoSetup, at = Date.now()): boolean {
  return writeJson(SETS_KEY, { ...stored(SETS_KEY), [id]: { setup, at } });
}

/** The new set's id, or null when this device is full or keeps nothing. */
export function addDeviceSet(setup: BingoSetup): string | null {
  if (Object.keys(stored(SETS_KEY)).length >= DEVICE_MAX) return null;
  const id = `device-${newDeviceId()}`;
  return write(id, savedSetup(setup)) ? id : null;
}

export function deleteDeviceSet(id: string): void {
  const { [id]: _gone, ...rest } = stored(SETS_KEY);
  writeJson(SETS_KEY, rest);
}

/** A set that is already here under another id is not added twice: an old link can be opened again and again. */
export function importDeviceSet(setup: BingoSetup): string | null {
  return deviceSets().find((set) => sameSetup(set.setup, setup))?.id ?? addDeviceSet(setup);
}

/** Bring in what the page kept before it kept sets: only work that is nowhere else. */
export function importOldDrafts(): void {
  for (const key of OLD_KEYS) {
    const old = readJson<Entries | null>(key, null, { validate: record });
    if (!old) continue;
    const setup = parseSetup(old.setup);
    const nowhereElse = JSON.stringify(setup) !== old.clean;
    if (nowhereElse && (setup.text.trim() || setup.title.trim())) importDeviceSet(setup);
    removeKey(key);
  }
}

/** A device set behind the interface an account's has, so the page does not tell them apart. */
export function deviceStore(id: string): BingoStore {
  return {
    read: async (since) => {
      const set = deviceSets().find((other) => other.id === id);
      if (!set) throw new HttpError(404);
      const version = String(set.updatedAt);
      if (version === since) return null;
      return {
        setup: set.setup,
        visibility: 'PRIVATE',
        role: 'owner',
        version,
        tag: version,
        owner: null,
        member: false,
        shared: false,
        hidden: false,
      };
    },
    save: async (setup, base) => {
      const set = deviceSets().find((other) => other.id === id);
      if (!set) throw new HttpError(404);
      // Another tab saved it.
      if (String(set.updatedAt) !== base) throw new HttpError(409);
      const at = Math.max(Date.now(), set.updatedAt + 1);
      if (!write(id, setup, at)) throw new HttpError(507);
      return String(at);
    },
  };
}

/* ── Games ────────────────────────────────────────────────────────────────────────────────────────────────────────── */

/** The game on one set: the calls and marks, and the card last looked at. */
export interface BingoGame {
  play: BingoPlay;
  index: number;
}

export function readGame(id: string): BingoGame {
  const entry = record(stored(GAMES_KEY)[id]);
  if (!entry) return { play: emptyPlay(''), index: 0 };
  const { index } = entry;
  return {
    play: parsePlay(entry.play),
    index: typeof index === 'number' && Number.isInteger(index) && index >= 0 ? index : 0,
  };
}

/** Keeps the games played last. */
export function writeGame(id: string, game: BingoGame): void {
  const others = Object.entries(stored(GAMES_KEY))
    .filter(([other]) => other !== id)
    .sort(([, a], [, b]) => time(record(b)?.at) - time(record(a)?.at))
    .slice(0, GAMES_MAX - 1);
  writeJson(GAMES_KEY, { ...Object.fromEntries(others), [id]: { ...game, at: Date.now() } });
}
