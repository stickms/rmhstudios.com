/**
 * Worlds that players host in turn (docs/hosted-worlds.md): finding them, who may enter, and who hosts now.
 *
 * One rule carries the rest: a host is a number, `epoch`. Every write of a host is an update that names its epoch, so
 * the database decides between two who both think they host, and the loser hears `not_host`.
 */
import { randomBytes } from 'node:crypto';
import { isIP } from 'node:net';
import type { z } from 'zod';
import { db } from '@/lib/db.server';
import { checkRateLimit } from '@/lib/rate-limit.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { nameOf, PERSON } from '@/lib/worlds/people.server';
import { hashWorldPassword, isWorldPassword } from '@/lib/worlds/password.server';
import { isRunning, LEASE_MS, makeJoinCode, PASS_MS, readJoinCode, showJoinCode, turnOf } from '@/lib/worlds/rules';
import {
  type beatWorldBody,
  type changeWorldBody,
  type createWorldBody,
  type joinWorldBody,
  MAX_WORLDS,
  type worldsQuery,
} from '@/lib/worlds/schema';
import { crossingFor, guestTicket } from '@/lib/worlds/tickets.server';
import type { Join, World } from '@/lib/worlds/worlds.contract';

const WORLD = {
  id: true,
  game: true,
  ownerId: true,
  name: true,
  listed: true,
  code: true,
  passwordHash: true,
  passwordVersion: true,
  maxPlayers: true,
  epoch: true,
  hostId: true,
  hostKey: true,
  beatAt: true,
  leaseUntil: true,
  passTo: true,
  passUntil: true,
  playerIds: true,
  direct: true,
  version: true,
  build: true,
  playedSeconds: true,
  lastPlayedAt: true,
  createdAt: true,
  owner: { select: PERSON },
} as const;

async function findWorld(where: { id: string } | { code: string }) {
  return db.hostedWorld.findUnique({ where, select: WORLD });
}
type Row = NonNullable<Awaited<ReturnType<typeof findWorld>>>;

function show(row: Row, viewer: { userId: string | null; member: boolean }, now = Date.now()): World {
  const running = isRunning(row, now);
  const mine = row.ownerId === viewer.userId;
  return {
    id: row.id,
    name: row.name,
    owner: { id: row.owner.id, name: nameOf(row.owner), handle: row.owner.handle },
    visibility: row.listed ? 'public' : 'unlisted',
    locked: row.passwordHash !== null,
    running,
    players: running ? row.playerIds.length : 0,
    maxPlayers: row.maxPlayers,
    version: row.version,
    playedSeconds: row.playedSeconds,
    lastPlayedAt: row.lastPlayedAt?.toISOString() ?? null,
    createdAt: row.createdAt.toISOString(),
    mine,
    member: viewer.member,
    ...(mine || viewer.member ? { code: showJoinCode(row.code) } : {}),
  };
}

async function memberOf(worldId: string, userId: string) {
  return db.hostedWorldMember.findUnique({
    where: { worldId_userId: { worldId, userId } },
    select: { banned: true, passwordVersion: true },
  });
}

/** The world, for its owner alone. To anybody else it is not there. */
async function ownWorld(userId: string, id: string): Promise<Row> {
  const row = await findWorld({ id });
  if (!row || row.ownerId !== userId) throw new WorldRefusal('not_found');
  return row;
}

/* ---------------------------------------------------------------- finding */

const PAGE = 40;
/** A public world nobody has opened for so long leaves the list. It is still there for who knows it. */
const LISTED_DAYS = 60;

export async function listWorlds(userId: string | null, query: z.infer<typeof worldsQuery>) {
  const now = Date.now();
  const [ms, lastId] = (query.cursor ?? '').split('_');
  const before = ms && lastId && Number.isFinite(Number(ms)) ? new Date(Number(ms)) : null;
  const q = query.q?.trim();
  const rows = await db.hostedWorld.findMany({
    where: {
      game: query.game,
      listed: true,
      lastPlayedAt: { gt: new Date(now - LISTED_DAYS * 24 * 60 * 60 * 1000) },
      ...(q ? { name: { contains: q, mode: 'insensitive' as const } } : {}),
      ...(before
        ? { OR: [{ lastPlayedAt: { lt: before } }, { lastPlayedAt: before, id: { lt: lastId as string } }] }
        : {}),
    },
    // Every call of a host sets it, so running worlds come first.
    orderBy: [{ lastPlayedAt: 'desc' }, { id: 'desc' }],
    take: PAGE + 1,
    select: WORLD,
  });
  const page = rows.slice(0, PAGE);
  const last = page.at(-1);
  const members = userId
    ? // bounded: one page of worlds
      await db.hostedWorldMember.findMany({
        where: { userId, worldId: { in: page.map((row) => row.id) } },
        select: { worldId: true, banned: true },
      })
    : [];
  const mine = new Map(members.map((m) => [m.worldId, m.banned]));
  const worlds = page
    .filter((row) => mine.get(row.id) !== true)
    .map((row) => show(row, { userId, member: mine.has(row.id) }, now));
  return {
    worlds: [...worlds.filter((w) => w.running), ...worlds.filter((w) => !w.running)],
    nextCursor: rows.length > PAGE && last?.lastPlayedAt ? `${last.lastPlayedAt.getTime()}_${last.id}` : null,
  };
}

/** Own worlds, then those one has been in, the last visited first. */
export async function myWorlds(userId: string, game: string): Promise<World[]> {
  const [own, member] = await Promise.all([
    // bounded: MAX_WORLDS per person and game
    db.hostedWorld.findMany({ where: { game, ownerId: userId }, orderBy: { createdAt: 'desc' }, select: WORLD }),
    db.hostedWorldMember.findMany({
      where: { userId, banned: false, world: { game, ownerId: { not: userId } } },
      orderBy: { lastSeenAt: 'desc' },
      take: 60,
      select: { world: { select: WORLD } },
    }),
  ]);
  return [
    ...own.map((row) => show(row, { userId, member: true })),
    ...member.map((m) => show(m.world as Row, { userId, member: true })),
  ];
}

/** What stands behind a code. Whoever has the code sees the world, never where it runs. */
export async function worldByCode(userId: string | null, typed: string): Promise<World> {
  const code = readJoinCode(typed);
  const row = code ? await findWorld({ code }) : null;
  if (!row) throw new WorldRefusal('not_found');
  const member = userId ? await memberOf(row.id, userId) : null;
  return show(row, { userId, member: Boolean(member && !member.banned) });
}

/* --------------------------------------------------------------- the owner */

const freshCode = () => makeJoinCode(randomBytes(8));

export async function createWorld(userId: string, input: z.infer<typeof createWorldBody>): Promise<World> {
  if ((await db.hostedWorld.count({ where: { ownerId: userId, game: input.game } })) >= MAX_WORLDS)
    throw new WorldRefusal('too_many', `You have ${MAX_WORLDS} worlds already. Delete one first.`);
  const made = await db.hostedWorld.create({
    data: {
      game: input.game,
      ownerId: userId,
      name: input.name,
      listed: input.visibility === 'public',
      code: freshCode(),
      passwordHash: input.password ? await hashWorldPassword(input.password) : null,
      maxPlayers: input.maxPlayers,
    },
    select: { id: true },
  });
  return show(await ownWorld(userId, made.id), { userId, member: true });
}

export async function changeWorld(userId: string, id: string, input: z.infer<typeof changeWorldBody>): Promise<World> {
  await ownWorld(userId, id);
  await db.hostedWorld.update({
    where: { id },
    data: {
      ...(input.name === undefined ? {} : { name: input.name }),
      ...(input.visibility === undefined ? {} : { listed: input.visibility === 'public' }),
      ...(input.password === undefined ? {} : { passwordVersion: { increment: 1 } }),
      ...(input.password === null ? { passwordHash: null } : {}),
      ...(input.password ? { passwordHash: await hashWorldPassword(input.password) } : {}),
      ...(input.newCode ? { code: freshCode() } : {}),
    },
  });
  return show(await ownWorld(userId, id), { userId, member: true });
}

/** Shuts somebody out, or lets them back in. If they host just now, the world is free for the others at once. */
export async function banFromWorld(userId: string, id: string, input: { userId: string; banned: boolean }) {
  const world = await ownWorld(userId, id);
  if (input.userId === userId) throw new WorldRefusal('bad_input', 'It is your world.');
  if (!input.banned) {
    await db.hostedWorldMember.updateMany({ where: { worldId: id, userId: input.userId }, data: { banned: false } });
    return;
  }
  const { count } = await db.hostedWorldMember.updateMany({
    where: { worldId: id, userId: input.userId },
    data: { banned: true },
  });
  if (count === 0) throw new WorldRefusal('not_found', 'They have never been in this world.');
  if (world.hostId === input.userId) await endHosting(id, input.userId, null);
}

/* ------------------------------------------------------------- entering */

const TEN_MINUTES = 10 * 60_000;

/** Whether somebody may enter, by code, by the list, or because they have before. Makes them a member. */
async function admit(user: string, by: { id?: string; code?: string; password?: string; game?: string }): Promise<Row> {
  const code = by.code === undefined ? null : readJoinCode(by.code);
  const row = by.id ? await findWorld({ id: by.id }) : code ? await findWorld({ code }) : null;
  if (!row || (by.game && row.game !== by.game)) throw new WorldRefusal('not_found');
  if (row.ownerId === user) return row;

  const member = await memberOf(row.id, user);
  // An id alone opens only what is listed. Without this, a ban would also tell that the world exists.
  if (!code && !row.listed && !member) throw new WorldRefusal('not_found');
  if (member?.banned) throw new WorldRefusal('banned');
  if (row.passwordHash && member?.passwordVersion !== row.passwordVersion) {
    if (!by.password) throw new WorldRefusal('password_needed');
    // The true limits, without the site's generous factor: this is a guess at a secret.
    const tries = await checkRateLimit(`${user}:${row.id}`, {
      prefix: 'world-password',
      limit: 10,
      windowMs: TEN_MINUTES,
      applyMultiplier: false,
    });
    const all = await checkRateLimit(row.id, {
      prefix: 'world-password-all',
      limit: 200,
      windowMs: TEN_MINUTES,
      applyMultiplier: false,
    });
    if (!tries.allowed || !all.allowed) throw new WorldRefusal('too_many');
    if (!(await isWorldPassword(row.passwordHash, by.password))) throw new WorldRefusal('wrong_password');
  }
  const seen = { passwordVersion: row.passwordVersion, lastSeenAt: new Date() };
  await db.hostedWorldMember.upsert({
    where: { worldId_userId: { worldId: row.id, userId: user } },
    create: { worldId: row.id, userId: user, ...seen },
    update: seen,
  });
  return row;
}

/** Enter from the website: from then on the world is in the player's own list in the game. */
export async function enterWorld(
  userId: string,
  input: { code: string; password?: string | undefined },
): Promise<World> {
  const row = await admit(userId, { code: input.code, ...(input.password ? { password: input.password } : {}) });
  return show(row, { userId, member: true });
}

export async function joinWorld(userId: string, input: z.infer<typeof joinWorldBody>): Promise<Join> {
  const row = await admit(userId, {
    game: input.game,
    ...(input.id ? { id: input.id } : {}),
    ...(input.code ? { code: input.code } : {}),
    ...(input.password ? { password: input.password } : {}),
  });
  const viewer = { userId, member: true };
  const now = Date.now();
  const turn = turnOf(
    row,
    { userId, build: input.build, ...(input.lost === undefined ? {} : { lost: input.lost }) },
    now,
  );
  if (turn.do === 'refuse') throw new WorldRefusal(turn.code);
  if (turn.do === 'wait') return { role: 'wait', world: show(row, viewer, now), retryMs: turn.ms };
  if (turn.do === 'guest') {
    const user = await db.user.findUnique({ where: { id: userId }, select: PERSON });
    return {
      role: 'guest',
      world: show(row, viewer, now),
      epoch: row.epoch,
      ticket: guestTicket(
        { id: row.id, epoch: row.epoch, hostKey: row.hostKey ?? '' },
        { id: userId, name: nameOf(user) },
        now,
      ),
      crossing: crossingFor(row, userId, 'guest', now),
      direct: row.direct,
    };
  }

  const save = await db.hostedWorldSave.findFirst({
    where: { worldId: row.id },
    orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
    select: { format: true },
  });
  if (save?.format != null && save.format > input.format) throw new WorldRefusal('newer_save');
  const hostKey = randomBytes(32).toString('base64url');
  const taken = {
    epoch: row.epoch + 1,
    hostId: userId,
    hostKey,
    beatAt: new Date(now),
    leaseUntil: new Date(now + LEASE_MS),
    passTo: null,
    passUntil: null,
    playerIds: [userId],
    direct: [],
    version: input.version,
    build: input.build,
    format: input.format,
    lastPlayedAt: new Date(now),
  };
  // Two can ask in the same moment. The database gives it to one, the other asks again and finds a host.
  const { count } = await db.hostedWorld.updateMany({
    where: { id: row.id, epoch: row.epoch, ...stillAs(row) },
    data: taken,
  });
  if (count === 0) return { role: 'wait', world: show(row, viewer, now), retryMs: 300 };
  return {
    role: 'host',
    world: show({ ...row, ...taken }, viewer, now),
    epoch: taken.epoch,
    hostKey,
    hasSave: save !== null,
    crossing: crossingFor({ id: row.id, epoch: taken.epoch }, userId, 'host', now),
  };
}

/** The host may have called, or named another player, since the row was read. Then nobody takes its world. */
function stillAs(row: Row) {
  return { beatAt: row.beatAt, passTo: row.passTo, passUntil: row.passUntil };
}

/** A member no longer. The world leaves their list. A ban stays. */
export async function leaveWorld(userId: string, id: string): Promise<void> {
  await db.hostedWorldMember.deleteMany({ where: { worldId: id, userId, banned: false } });
}

/* -------------------------------------------------------------- the host */

export async function beatWorld(userId: string, id: string, input: z.infer<typeof beatWorldBody>): Promise<string[]> {
  const now = Date.now();
  // bounded: the players the host names, 64 at most
  const members = await db.hostedWorldMember.findMany({
    where: { worldId: id, userId: { in: input.players } },
    select: { userId: true, banned: true },
  });
  const banned = members.filter((m) => m.banned).map((m) => m.userId);
  const inside = new Set(members.filter((m) => !m.banned).map((m) => m.userId));
  const world = await db.hostedWorld.findUnique({ where: { id }, select: { ownerId: true } });
  if (world) inside.add(world.ownerId);
  // Only who has been let in counts, whatever the host says.
  const players = [userId, ...new Set(input.players.filter((p) => p !== userId && inside.has(p)))];
  const { count } = await db.hostedWorld.updateMany({
    where: { id, epoch: input.epoch, hostId: userId },
    data: {
      beatAt: new Date(now),
      leaseUntil: new Date(now + LEASE_MS),
      lastPlayedAt: new Date(now),
      playerIds: players,
      playedSeconds: Math.floor(input.seconds),
      ...(input.direct ? { direct: input.direct.filter(isAddress) } : {}),
    },
  });
  if (count === 0) throw new WorldRefusal('not_host');
  return banned;
}

/** `ip:port` or `[ip]:port`, and no port a service of the system listens on. */
export function isAddress(text: string): boolean {
  const match = /^(?:\[([^\]]+)\]|([^:]+)):(\d{1,5})$/.exec(text);
  if (!match) return false;
  const port = Number(match[3]);
  return port >= 1024 && port <= 65535 && isIP(match[1] ?? match[2] ?? '') === (match[1] ? 6 : 4);
}

/** Keeps the world for one player for a moment, who then hosts it. */
export async function passWorld(userId: string, id: string, input: { epoch: number; to: string }): Promise<void> {
  const world = await findWorld({ id });
  const member = input.to === world?.ownerId ? { banned: false } : await memberOf(id, input.to);
  if (!world || !member || member.banned || input.to === userId) throw new WorldRefusal('bad_input');
  const now = Date.now();
  const { count } = await db.hostedWorld.updateMany({
    where: { id, epoch: input.epoch, hostId: userId },
    data: { passTo: input.to, passUntil: new Date(now + PASS_MS) },
  });
  if (count === 0) throw new WorldRefusal('not_host');
}

/** The host has gone and nobody took over. The next to come hosts. */
export async function restWorld(userId: string, id: string, epoch: number): Promise<void> {
  if (!(await endHosting(id, userId, epoch))) throw new WorldRefusal('not_host');
}

async function endHosting(id: string, hostId: string, epoch: number | null): Promise<boolean> {
  const { count } = await db.hostedWorld.updateMany({
    where: { id, hostId, ...(epoch === null ? {} : { epoch }) },
    data: {
      hostId: null,
      hostKey: null,
      leaseUntil: null,
      passTo: null,
      passUntil: null,
      playerIds: [],
      direct: [],
    },
  });
  return count > 0;
}
