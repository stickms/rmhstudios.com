/** Signed notes that let two players and the crossing trust each other without asking the site (docs/hosted-worlds.md). */
import { createHash, createHmac } from 'node:crypto';
import type { Crossing } from '@/lib/worlds/worlds.contract';

export function signNote(payload: object, key: string): string {
  const text = Buffer.from(JSON.stringify(payload)).toString('base64url');
  return `${text}.${createHmac('sha256', key).update(text).digest('base64url')}`;
}

/** The same person in every world, for the game's records. */
export function whoOf(userId: string): string {
  return createHash('sha256').update(`world-player:${userId}`).digest('hex').slice(0, 16);
}

/** A guest knocks at once. A slow line and a second try fit in. */
const GUEST_SECONDS = 120;
/** A host gets a new note with every beat. A game from before that shows its first one for as long as it hosts. */
const HOST_SECONDS = 7 * 24 * 60 * 60;

export function guestTicket(
  world: { id: string; epoch: number; hostKey: string },
  user: { id: string; name: string },
  now: number,
): string {
  const x = Math.floor(now / 1000) + GUEST_SECONDS;
  return signNote(
    { w: world.id, e: world.epoch, u: user.id, i: whoOf(user.id), n: user.name.slice(0, 40), x },
    world.hostKey,
  );
}

/** The label the crossing's key is derived under. Same string as in deploy.sh, which gives the crossing its key. */
const CROSSING_LABEL = 'rmhstudios crossing v1';

export function crossingKey(env: Record<string, string | undefined> = process.env): string | null {
  const { CROSSING_SECRET: own, BETTER_AUTH_SECRET: secret } = env;
  return own || (secret ? createHmac('sha256', secret).update(CROSSING_LABEL).digest('hex') : null);
}

/** Where the crossing is, with the note that opens it. Null where none is set up. */
export function crossingFor(
  world: { id: string; epoch: number },
  userId: string,
  role: 'host' | 'guest',
  now: number,
): Crossing | null {
  const secret = crossingKey();
  const host = process.env.CROSSING_HOST;
  if (!secret || !host) return null;
  const x = Math.floor(now / 1000) + (role === 'host' ? HOST_SECONDS : GUEST_SECONDS);
  return {
    host,
    port: Number(process.env.CROSSING_PORT) || 24600,
    token: signNote({ w: world.id, e: world.epoch, u: userId, r: role, x }, secret),
  };
}
