/**
 * Harbours and the ships between them (docs/harbours.md). A ship and what was said about it are one row. Every word
 * names the `rev` it answers and is an update on that `rev`, so of two that speak at once the database hears one.
 */
import { randomBytes } from 'node:crypto';
import type { z } from 'zod';
import type { InputJsonValue } from '@/lib/db/json';
import { db } from '@/lib/db.server';
import { HarbourRefusal } from '@/lib/harbours/caller.server';
import type { FriendHarbour, HarbourState, Voyage } from '@/lib/harbours/harbours.contract';
import { answerTo, PATIENCE_MS, SAIL_MS, type Side } from '@/lib/harbours/rules';
import {
  type answerVoyageBody,
  MAX_FRIENDS,
  MAX_HARBOURS,
  MAX_IN_WORLD,
  MAX_IN,
  MAX_OUT,
  type openHarbourBody,
  type sendVoyageBody,
} from '@/lib/harbours/schema';
import { nameOf, PERSON } from '@/lib/worlds/people.server';
import { makeJoinCode, readJoinCode, showJoinCode } from '@/lib/worlds/rules';

const freshCode = () => makeJoinCode(randomBytes(8));
/** One row for two harbours, whichever asks. */
const pair = (one: string, other: string) => (one < other ? { aId: one, bId: other } : { aId: other, bId: one });

/* ----------------------------------------------------------- whose it is */

/** Only the host of a hosted world speaks for it, and only while they are the host. Answers who owns the world. */
async function hostedBy(userId: string, worldId: string, epoch: number | undefined, game?: string): Promise<string> {
  const world = await db.hostedWorld.findUnique({
    where: { id: worldId },
    select: { ownerId: true, hostId: true, epoch: true, game: true },
  });
  if (!world || world.hostId !== userId || world.epoch !== epoch || (game && world.game !== game))
    throw new HarbourRefusal('not_host');
  return world.ownerId;
}

const HARBOUR = {
  id: true,
  game: true,
  ownerId: true,
  worldId: true,
  name: true,
  code: true,
} as const;

/** The harbour, for whoever may speak for it. To anybody else it is not there. */
async function mine(userId: string, id: string, epoch: number | undefined) {
  const row = await db.harbour.findUnique({ where: { id }, select: HARBOUR });
  if (!row) throw new HarbourRefusal('not_found');
  if (row.worldId) await hostedBy(userId, row.worldId, epoch);
  else if (row.ownerId !== userId) throw new HarbourRefusal('not_found');
  return row;
}

/* ------------------------------------------------------------- its state */

const OTHER = { select: { id: true, name: true } } as const;

/** Offers that nobody answered in a week, or whose other side is gone, turn round. Asked whenever somebody looks. */
async function turnRound(id: string, now: number): Promise<void> {
  await db.harbourVoyage.updateMany({
    where: {
      state: 'open',
      OR: [{ fromId: id }, { toId: id }],
      AND: [
        {
          OR: [{ saidAt: { lt: new Date(now - PATIENCE_MS) } }, { fromId: null }, { toId: null }],
        },
      ],
    },
    data: { state: 'home', dueAt: new Date(now), rev: { increment: 1 } },
  });
}

async function stateOf(id: string, now = Date.now()): Promise<HarbourState> {
  await turnRound(id, now);
  const friend = {
    select: {
      id: true,
      name: true,
      about: true,
      seenAt: true,
      owner: { select: PERSON },
    },
  } as const;
  const [harbour, routes, rows] = await Promise.all([
    db.harbour.findUniqueOrThrow({
      where: { id },
      select: { id: true, name: true, code: true },
    }),
    // bounded: MAX_FRIENDS
    db.harbourRoute.findMany({
      where: { OR: [{ aId: id }, { bId: id }] },
      orderBy: { createdAt: 'asc' },
      select: { a: friend, b: friend },
    }),
    // bounded: MAX_OUT and MAX_IN
    db.harbourVoyage.findMany({
      where: {
        OR: [
          { fromId: id, fromLanded: false },
          { toId: id, toLanded: false },
        ],
      },
      orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
      select: {
        id: true,
        fromId: true,
        cargo: true,
        take: true,
        pay: true,
        state: true,
        turn: true,
        rev: true,
        dueAt: true,
        from: OTHER,
        to: OTHER,
      },
    }),
  ]);
  return {
    harbour: {
      id: harbour.id,
      name: harbour.name,
      code: showJoinCode(harbour.code),
    },
    friends: routes.map((route): FriendHarbour => {
      const other = route.a.id === id ? route.b : route.a;
      return {
        id: other.id,
        name: other.name,
        owner: nameOf(other.owner),
        about: other.about,
        away: Math.max(0, Math.round((now - other.seenAt.getTime()) / 1000)),
      };
    }),
    voyages: rows.map((row): Voyage => {
      const side: Side = row.fromId === id ? 'from' : 'to';
      const other = side === 'from' ? row.to : row.from;
      return {
        id: row.id,
        side,
        friend: other?.id ?? null,
        friendName: other?.name ?? '',
        cargo: row.cargo,
        take: row.take,
        pay: row.pay,
        state: row.state as Voyage['state'], // only written through the rules
        turn: row.turn as Voyage['turn'],
        rev: row.rev,
        wait: Math.max(0, Math.ceil((row.dueAt.getTime() - now) / 1000)),
      };
    }),
  };
}

/* ------------------------------------------------------ what a game says */

/** The harbour is there and its garden is open. Makes it the first time. Called again and again while people play. */
export async function openHarbour(
  userId: string,
  id: string,
  input: z.infer<typeof openHarbourBody>,
): Promise<HarbourState> {
  const about = input.about as InputJsonValue;
  const had = await db.harbour.findUnique({ where: { id }, select: HARBOUR });
  if (had) {
    if (had.game !== input.game || had.worldId !== (input.world ?? null)) throw new HarbourRefusal('not_found');
    await mine(userId, id, input.epoch);
    await db.harbour.update({
      where: { id },
      data: { name: input.name, about, seenAt: new Date() },
    });
    return stateOf(id);
  }
  const ownerId = input.world ? await hostedBy(userId, input.world, input.epoch, input.game) : userId;
  const before = input.after && input.after !== id ? await previous(userId, input.after, input) : null;
  await db.$transaction(async (tx) => {
    await tx.$executeRaw`SELECT pg_advisory_xact_lock(hashtextextended(${`harbours:${ownerId}`}, 0))`;
    if ((await tx.harbour.count({ where: { ownerId, game: input.game } })) >= MAX_HARBOURS)
      throw new HarbourRefusal('full', 'You have too many harbours already.');
    if (input.world && (await tx.harbour.count({ where: { worldId: input.world } })) >= MAX_IN_WORLD)
      throw new HarbourRefusal('full', 'This world has too many harbours already.');
    const { count } = await tx.harbour.createMany({
      data: [
        {
          id,
          game: input.game,
          ownerId,
          worldId: input.world ?? null,
          name: input.name,
          code: freshCode(),
          about,
        },
      ],
      skipDuplicates: true,
    });
    if (count === 0 || !before) return;
    // The next garden of the same crew. What was still being talked about is over, so that no friend pays an empty quay.
    await tx.harbourVoyage.updateMany({
      where: { state: 'open', OR: [{ fromId: before }, { toId: before }] },
      data: { state: 'home', dueAt: new Date(), rev: { increment: 1 } },
    });
    // Its friends are those of the one before.
    // bounded: MAX_FRIENDS
    const routes = await tx.harbourRoute.findMany({
      where: { OR: [{ aId: before }, { bId: before }] },
    });
    if (routes.length === 0) return;
    await tx.harbourRoute.deleteMany({
      where: { OR: [{ aId: before }, { bId: before }] },
    });
    await tx.harbourRoute.createMany({
      data: routes.map((route) => pair(id, route.aId === before ? route.bId : route.aId)),
      skipDuplicates: true,
    });
  });
  await mine(userId, id, input.epoch);
  return stateOf(id);
}

/** The harbour of the garden before, if it was the same crew's. */
async function previous(userId: string, id: string, input: { game: string; world?: string | undefined }) {
  const row = await db.harbour.findUnique({ where: { id }, select: HARBOUR });
  const same = row?.game === input.game && row.worldId === (input.world ?? null);
  return same && (row.worldId || row.ownerId === userId) ? id : null;
}

/** Whoever knows the code of a harbour may send ships there, and gets some from there. */
export async function befriend(userId: string, id: string, epoch: number | undefined, typed: string) {
  const own = await mine(userId, id, epoch);
  const code = readJoinCode(typed);
  const other = code ? await db.harbour.findUnique({ where: { code }, select: HARBOUR }) : null;
  if (!other || other.game !== own.game) throw new HarbourRefusal('no_harbour');
  if (other.id === id) throw new HarbourRefusal('bad_input', 'That is the code of this harbour.');
  const key = pair(id, other.id);
  if (
    await db.harbourRoute.findUnique({
      where: { aId_bId: key },
      select: { aId: true },
    })
  )
    return stateOf(id);
  for (const each of [id, other.id])
    if (
      (await db.harbourRoute.count({
        where: { OR: [{ aId: each }, { bId: each }] },
      })) >= MAX_FRIENDS
    )
      throw new HarbourRefusal(
        'full',
        each === id ? 'You have too many friends already.' : 'They have too many friends.',
      );
  await db.harbourRoute.createMany({ data: [key], skipDuplicates: true });
  return stateOf(id);
}

/** No ships between the two any more. The code changes, or the other could come straight back with it. */
export async function part(userId: string, id: string, epoch: number | undefined, friend: string) {
  await mine(userId, id, epoch);
  const { count } = await db.harbourRoute.deleteMany({
    where: pair(id, friend),
  });
  if (count > 0) {
    await db.harbour.update({ where: { id }, data: { code: freshCode() } });
    await db.harbourVoyage.updateMany({
      where: {
        state: 'open',
        OR: [
          { fromId: id, toId: friend },
          { fromId: friend, toId: id },
        ],
      },
      data: {
        state: 'home',
        dueAt: new Date(Date.now() + SAIL_MS),
        rev: { increment: 1 },
      },
    });
  }
  return stateOf(id);
}

export async function sendVoyage(userId: string, id: string, input: z.infer<typeof sendVoyageBody>) {
  await mine(userId, id, input.epoch);
  // Its answer was lost, and the game says it again.
  const had = await db.harbourVoyage.findUnique({
    where: { id: input.id },
    select: { fromId: true },
  });
  if (had) {
    if (had.fromId !== id) throw new HarbourRefusal('bad_input');
    return stateOf(id);
  }
  const now = Date.now();
  await db.$transaction(async (tx) => {
    // Both ends, always in the same order, so that no two senders wait for each other.
    for (const each of [id, input.to].sort())
      await tx.$executeRaw`SELECT pg_advisory_xact_lock(hashtextextended(${`harbour:${each}`}, 0))`;
    const key = pair(id, input.to);
    if (
      !(await tx.harbourRoute.findUnique({
        where: { aId_bId: key },
        select: { aId: true },
      }))
    )
      throw new HarbourRefusal('no_friend');
    if (
      (await tx.harbourVoyage.count({
        where: { fromId: id, fromLanded: false },
      })) >= MAX_OUT
    )
      throw new HarbourRefusal('full', 'All your ships are out.');
    if (
      (await tx.harbourVoyage.count({
        where: { toId: input.to, toLanded: false },
      })) >= MAX_IN
    )
      throw new HarbourRefusal('full', 'Their harbour is full of ships.');
    await tx.harbourVoyage.createMany({
      data: [
        {
          id: input.id,
          fromId: id,
          toId: input.to,
          cargo: input.cargo,
          take: input.cargo,
          pay: input.pay,
          dueAt: new Date(now + SAIL_MS),
        },
      ],
      skipDuplicates: true,
    });
  });
  return stateOf(id);
}

export async function answerVoyage(userId: string, id: string, input: z.infer<typeof answerVoyageBody>) {
  await mine(userId, id, input.epoch);
  const now = Date.now();
  await turnRound(id, now);
  const row = await db.harbourVoyage.findUnique({ where: { id: input.id } });
  if (!row || (row.fromId !== id && row.toId !== id)) throw new HarbourRefusal('not_found');
  const outcome = answerTo(row, row.fromId === id ? 'from' : 'to', input, now);
  if (outcome.do === 'refuse')
    throw new HarbourRefusal(outcome.code, outcome.code === 'full' ? 'Enough words. Agree, or let it go.' : undefined);
  if (outcome.do === 'set') {
    const { count } = await db.harbourVoyage.updateMany({
      where: { id: input.id, rev: input.rev, state: 'open' },
      data: { ...outcome.data, rev: input.rev + 1, saidAt: new Date(now) },
    });
    if (count === 0) throw new HarbourRefusal('moved_on');
  }
  return stateOf(id, now);
}

/** What was its own is ashore and in a save, so the site need not keep it. Once both have said so the voyage goes. */
export async function landed(userId: string, id: string, epoch: number | undefined, ids: string[]) {
  await mine(userId, id, epoch);
  const now = Date.now();
  const over = { id: { in: ids }, state: { not: 'open' } };
  await db.$transaction([
    db.harbourVoyage.updateMany({
      where: { ...over, fromId: id, dueAt: { lte: new Date(now) } },
      data: { fromLanded: true },
    }),
    db.harbourVoyage.updateMany({
      where: { ...over, toId: id },
      data: { toLanded: true },
    }),
    db.harbourVoyage.deleteMany({
      where: {
        id: { in: ids },
        AND: [{ OR: [{ fromLanded: true }, { fromId: null }] }, { OR: [{ toLanded: true }, { toId: null }] }],
      },
    }),
  ]);
  return stateOf(id, now);
}
