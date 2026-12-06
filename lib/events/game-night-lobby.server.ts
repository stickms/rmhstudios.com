/**
 * The live lobby code of a member game night (s17-10; the rules are in `game-night.ts`).
 *
 * The host or an accepted co-host posts a code for the game that is on ("Open lobby") while that game's slot runs,
 * and may clear it at any time. A code is stored with the date it belongs to (`meta.lobbyOccurrence`), so it stops
 * being shown when that night ends and the next post starts from an empty set. Going and invited members see it on the
 * card; who may see it is decided where the card is built (`lib/events.server.ts`).
 */
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { sanitizeLobbyCode } from '@/lib/lobby-link';
import { GAME_NIGHT_KIND } from '@/lib/calendar/event-model';
import { canManageEvent } from '@/lib/events/cohosts.server';
import { overridesFor } from '@/lib/events/occurrences.server';
import { gameSlotAt, liveOccurrence, memberNightMeta, withLobbyCode } from '@/lib/events/game-night';
import type { ErrorCode } from '@/lib/errors/codes';

export type LobbyResult =
  { ok: true; value: { gameId: string; code: string | null } } | { ok: false; code: ErrorCode; status: number };

const refuse = (code: ErrorCode, status: number) => ({ ok: false as const, code, status });

export const lobbyLockName = (eventId: string): string => `event-lobby:${eventId}`;

/** The rows a lobby code can be posted on: a member's own game night, never a platform one or a draft. */
const memberNight: Prisma.EventWhereInput = {
  kind: GAME_NIGHT_KIND,
  owner: { in: ['COMMUNITY', 'USER'] },
  visibility: { not: 'DRAFT' },
};

/**
 * Post `code` for `gameId` (or clear it with `null`). Only the host and accepted co-hosts may; a code can be posted only
 * for the game whose slot is running now, in a night that is on.
 */
export async function postLobbyCode(input: {
  eventId: string;
  actorId: string;
  gameId: string;
  code: string | null;
  now?: Date;
}): Promise<LobbyResult> {
  const now = input.now ?? new Date();
  const event = await prisma.event.findFirst({
    where: { id: input.eventId, ...memberNight },
    select: {
      id: true,
      hostId: true,
      canceledAt: true,
      startsAt: true,
      endsAt: true,
      recurrence: true,
      recurUntil: true,
      recurTz: true,
    },
  });
  if (!event || !(await canManageEvent(event, input.actorId))) return refuse('NOT_FOUND', 404);
  if (event.canceledAt) return refuse('GONE', 410);

  const clean = input.code === null ? null : sanitizeLobbyCode(input.code);
  if (input.code !== null && !clean) return refuse('INVALID_INPUT', 400);

  const overrides = await overridesFor(event.id);
  const night = liveOccurrence(event, overrides, now);

  return prisma.$transaction(async (tx): Promise<LobbyResult> => {
    await lockKey(tx, lobbyLockName(event.id));
    const fresh = await tx.event.findUnique({ where: { id: event.id }, select: { meta: true } });
    if (!fresh) return refuse('NOT_FOUND', 404);
    const meta = memberNightMeta(fresh.meta);
    if (!meta.games.includes(input.gameId)) return refuse('INVALID_INPUT', 400);

    if (clean === null) {
      // Clearing never needs the night to be on: an old code can always be taken down.
      const next = night
        ? withLobbyCode(meta, night.occurrenceAt, input.gameId, null)
        : { ...meta, lobbyCodes: {}, lobbyOccurrence: null };
      await tx.event.update({ where: { id: event.id }, data: { meta: next } });
      return { ok: true, value: { gameId: input.gameId, code: null } };
    }

    const slot = night ? gameSlotAt(meta, night, now) : null;
    if (!night || !slot || slot.gameId !== input.gameId) return refuse('GAME_NIGHT_NOT_LIVE', 409);
    await tx.event.update({
      where: { id: event.id },
      data: { meta: withLobbyCode(meta, night.occurrenceAt, input.gameId, clean) },
    });
    return { ok: true, value: { gameId: input.gameId, code: clean } };
  });
}
