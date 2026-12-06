/**
 * A member's weekly game night (s17-10), the pure half. Client-safe: no Prisma, no server imports.
 *
 * A member game night is an `Event` of kind 'game-night' (owner USER or COMMUNITY) that repeats weekly in its host's
 * zone. Its `meta` is `{ games, minutesPerGame, lobbyCodes }`, the shape the platform's own nights use, plus
 * `lobbyOccurrence`: the date the posted codes belong to. A code is shown only while that date is the live one, so
 * codes clear when the occurrence ends without a job to clear them.
 */
import { applyOverrides, OVERRIDE_MARGIN_MS, type OccurrenceOverride } from '@/lib/events/occurrences';
import { durationMs, startsBetween, type EventTimeRow } from '@/lib/calendar/event-model';

export const MIN_NIGHT_GAMES = 2;
export const MAX_NIGHT_GAMES = 12;
export const MIN_MINUTES_PER_GAME = 5;
export const MAX_MINUTES_PER_GAME = 120;

const MIN_MS = 60_000;

// A type alias, not an interface, so it is assignable to Prisma's JSON input.
export type MemberNightMeta = {
  games: string[];
  minutesPerGame: number;
  lobbyCodes: Record<string, string>;
  /** The original start (ISO) of the date `lobbyCodes` belong to; null when none were posted. */
  lobbyOccurrence: string | null;
};

/** Read an Event's `meta` as a member game night, tolerating junk. */
export function memberNightMeta(meta: unknown): MemberNightMeta {
  const m = meta && typeof meta === 'object' ? (meta as Record<string, unknown>) : {};
  const games = Array.isArray(m.games) ? m.games.filter((g): g is string => typeof g === 'string') : [];
  const minutesPerGame = typeof m.minutesPerGame === 'number' && m.minutesPerGame > 0 ? m.minutesPerGame : 30;
  const lobbyCodes: Record<string, string> = {};
  if (m.lobbyCodes && typeof m.lobbyCodes === 'object') {
    for (const [k, v] of Object.entries(m.lobbyCodes as Record<string, unknown>)) {
      if (typeof v === 'string') lobbyCodes[k] = v;
    }
  }
  const lobbyOccurrence = typeof m.lobbyOccurrence === 'string' ? m.lobbyOccurrence : null;
  return { games, minutesPerGame, lobbyCodes, lobbyOccurrence };
}

/** The length of a night that plays every game once. */
export const defaultNightMinutes = (gameCount: number, minutesPerGame: number): number => gameCount * minutesPerGame;

export interface LiveNight {
  /** The date as the rule computes it: what the posted codes are keyed by. */
  occurrenceAt: Date;
  startsAt: Date;
  endsAt: Date;
}

/** The date of the night that is on at `now`, with skipped dates gone and moved ones where they now are; null when none. */
export function liveOccurrence(
  row: Pick<EventTimeRow, 'startsAt' | 'endsAt' | 'recurrence' | 'recurUntil' | 'recurTz'>,
  overrides: readonly OccurrenceOverride[],
  now: Date,
): LiveNight | null {
  const span = durationMs(row);
  if (span <= 0) return null;
  const margin = overrides.length > 0 ? OVERRIDE_MARGIN_MS : 0;
  const starts = startsBetween(row, new Date(now.getTime() - span - margin), new Date(now.getTime() + margin));
  const dated = applyOverrides(
    starts.map((startsAt) => ({ startsAt, endsAt: new Date(startsAt.getTime() + span) })),
    overrides,
  );
  for (const o of dated) {
    const end = o.endsAt ?? new Date(o.startsAt.getTime() + span);
    if (o.startsAt.getTime() <= now.getTime() && now.getTime() < end.getTime()) {
      return { occurrenceAt: o.originalAt, startsAt: o.startsAt, endsAt: end };
    }
  }
  return null;
}

export interface GameSlot {
  gameId: string;
  index: number;
  /** When this game's slot ends (the night's end for the last one). */
  endsAt: Date;
}

/** The game whose slot `now` falls in, the rotation the platform's nights use (`rotation` in lib/competitive/game-night.ts). */
export function gameSlotAt(
  meta: Pick<MemberNightMeta, 'games' | 'minutesPerGame'>,
  night: Pick<LiveNight, 'startsAt' | 'endsAt'>,
  now: Date,
): GameSlot | null {
  if (meta.games.length === 0) return null;
  const slotMs = Math.max(1, meta.minutesPerGame) * MIN_MS;
  const k = Math.max(0, Math.floor((now.getTime() - night.startsAt.getTime()) / slotMs));
  const index = k % meta.games.length;
  const gameId = meta.games[index];
  if (!gameId) return null;
  return {
    gameId,
    index,
    endsAt: new Date(Math.min(night.startsAt.getTime() + (k + 1) * slotMs, night.endsAt.getTime())),
  };
}

/** The code posted for `gameId` on the date `occurrenceAt`, or null: codes from another date are never shown. */
export function lobbyCodeFor(meta: MemberNightMeta, occurrenceAt: Date, gameId: string): string | null {
  if (meta.lobbyOccurrence !== occurrenceAt.toISOString()) return null;
  return meta.lobbyCodes[gameId] ?? null;
}

/** `meta` with `code` posted (or cleared, with null) for `gameId` on `occurrenceAt`; codes of an older date are dropped first. */
export function withLobbyCode(
  meta: MemberNightMeta,
  occurrenceAt: Date,
  gameId: string,
  code: string | null,
): MemberNightMeta {
  const key = occurrenceAt.toISOString();
  const codes = meta.lobbyOccurrence === key ? { ...meta.lobbyCodes } : {};
  if (code) codes[gameId] = code;
  else delete codes[gameId];
  return { ...meta, lobbyCodes: codes, lobbyOccurrence: Object.keys(codes).length > 0 ? key : null };
}

/** What an event card shows of a member game night. */
export interface EventGameNightDTO {
  games: string[];
  minutesPerGame: number;
  /** The game on right now; `lobbyCode` only for the host, co-hosts, people going and people invited. */
  live: { gameId: string; endsAt: string; lobbyCode: string | null } | null;
}

/** The card's view of a night for one viewer. `maySeeCode` is the host, co-host, going or invited rule. */
export function gameNightView(
  row: Pick<EventTimeRow, 'startsAt' | 'endsAt' | 'recurrence' | 'recurUntil' | 'recurTz'> & { meta: unknown },
  overrides: readonly OccurrenceOverride[],
  maySeeCode: boolean,
  now: Date,
): EventGameNightDTO {
  const meta = memberNightMeta(row.meta);
  const night = liveOccurrence(row, overrides, now);
  const slot = night ? gameSlotAt(meta, night, now) : null;
  return {
    games: meta.games,
    minutesPerGame: meta.minutesPerGame,
    live:
      night && slot
        ? {
            gameId: slot.gameId,
            endsAt: slot.endsAt.toISOString(),
            lobbyCode: maySeeCode ? lobbyCodeFor(meta, night.occurrenceAt, slot.gameId) : null,
          }
        : null,
  };
}
