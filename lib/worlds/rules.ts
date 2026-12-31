/** The rules of hosted worlds that need no database: who hosts, which saves stay, what a join code looks like. */

/** No 0, O, 1 or I: people read these out to each other. 32 letters, so a random byte has no favourites. */
const CODE_LETTERS = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
export const CODE_LENGTH = 8;

export function makeJoinCode(bytes: Uint8Array): string {
  let code = '';
  for (let i = 0; i < CODE_LENGTH; i++) code += CODE_LETTERS.charAt((bytes[i] ?? 0) % CODE_LETTERS.length);
  return code;
}

/** What somebody typed, or a whole invite link, as it is stored. Null when it cannot be a code. */
export function readJoinCode(typed: string): string | null {
  const last = typed.trim().split(/[?#]/)[0]?.split('/').filter(Boolean).at(-1) ?? '';
  const code = last.toUpperCase().replace(/[\s-]/g, '');
  return code.length === CODE_LENGTH && [...code].every((letter) => CODE_LETTERS.includes(letter)) ? code : null;
}

export function showJoinCode(code: string): string {
  return `${code.slice(0, 4)}-${code.slice(4)}`;
}

/** A host calls every 10 s. Three missed calls and its world is free. */
export const LEASE_MS = 30_000;
/** Guests that lost the host may have the world once it has missed one call. */
export const LOST_MS = 13_000;
export const PASS_MS = 30_000;

export interface HostState {
  epoch: number;
  hostId: string | null;
  beatAt: Date | null;
  leaseUntil: Date | null;
  passTo: string | null;
  passUntil: Date | null;
  playerIds: string[];
  maxPlayers: number;
  build: string | null;
}

export type Turn =
  | { do: 'host' }
  | { do: 'guest' }
  | { do: 'wait'; ms: number }
  | { do: 'refuse'; code: 'full' | 'other_build' };

export function isRunning(state: Pick<HostState, 'hostId' | 'leaseUntil'>, now: number): boolean {
  return state.hostId !== null && state.leaseUntil !== null && state.leaseUntil.getTime() > now;
}

/** What somebody who may enter becomes: the host, a guest of the host there is, or told to ask again shortly. */
export function turnOf(state: HostState, who: { userId: string; build: string; lost?: number }, now: number): Turn {
  if (state.passTo && state.passUntil && state.passUntil.getTime() > now)
    return state.passTo === who.userId ? { do: 'host' } : { do: 'wait', ms: 1000 };
  if (!isRunning(state, now)) return { do: 'host' };
  // Its host again, after a crash or on another machine. The new epoch ends whatever still runs under the old one.
  if (state.hostId === who.userId) return { do: 'host' };
  if (who.lost !== undefined && who.lost === state.epoch) {
    const silent = now - (state.beatAt?.getTime() ?? 0);
    return silent >= LOST_MS ? { do: 'host' } : { do: 'wait', ms: Math.min(1000, LOST_MS - silent) };
  }
  if (state.build !== who.build) return { do: 'refuse', code: 'other_build' };
  if (!state.playerIds.includes(who.userId) && state.playerIds.length >= state.maxPlayers)
    return { do: 'refuse', code: 'full' };
  return { do: 'guest' };
}

/** Why somebody who does not own a world may not have a copy of its save, or null: the same who could go in just now. */
export function copyRefusal(
  world: { passwordHash: string | null; passwordVersion: number },
  member: { banned: boolean; passwordVersion: number } | undefined,
): 'not_found' | 'banned' | 'password_needed' | null {
  if (!member) return 'not_found';
  if (member.banned) return 'banned';
  return world.passwordHash && member.passwordVersion !== world.passwordVersion ? 'password_needed' : null;
}

const MINUTE = 60_000;
/** The newest saves always stay. They are the ones a crash needs. */
const NEWEST = 3;
/** Up to so much for each world, whatever the ages say. */
export const MAX_WORLD_BYTES = 64 * 1024 * 1024;

/**
 * Which saves go. Besides the newest, the oldest of each span of time stays, and spans double: 10 minutes, 20, 40, up
 * to a month. So a host that writes rubbish every minute cannot push out yesterday's world.
 */
export function savesToDrop<S extends { createdAt: Date; size: number }>(saves: readonly S[], now: number): S[] {
  const newestFirst = [...saves].sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime());
  const keep = new Set(newestFirst.slice(0, NEWEST));
  const oldestOfSpan = new Map<number, S>();
  for (const save of newestFirst) {
    const age = Math.max(0, now - save.createdAt.getTime());
    const span = Math.min(13, Math.max(0, Math.ceil(Math.log2(Math.max(1, age / (10 * MINUTE))))));
    oldestOfSpan.set(span, save); // newest first, so the last one written here is the oldest
  }
  for (const save of oldestOfSpan.values()) keep.add(save);
  // Over the size limit the saves in the middle go first: whoever fills it up with big ones does so with new ones.
  let bytes = 0;
  const kept = newestFirst.filter((save) => keep.has(save));
  for (const save of [...kept.slice(0, 2), ...kept.slice(2).reverse()]) {
    bytes += save.size;
    if (bytes > MAX_WORLD_BYTES && save !== kept[0]) {
      keep.delete(save);
      bytes -= save.size;
    }
  }
  return newestFirst.filter((save) => !keep.has(save));
}
