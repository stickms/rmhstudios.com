/**
 * The party journal: the database half (server-only; sprint 17, feature 02).
 *
 * A party's game master writes dated entries and every current member reads them. The rules, each held by a test:
 *
 * - **Only the game master writes.** A member who is not the game master is refused with FORBIDDEN, anyone else with a
 *   404 (whatever the reason: not in the party, removed, banned, blocked either way with the game master).
 * - **Every read re-checks the seat**, through `partyAccess` and the membership row, so a removed player loses the
 *   journal on their next request.
 * - **A taken-down entry** (`moderatedAt`) is not read for the players at all (the stamp is part of the query, so a later
 *   filter cannot be forgotten); the game master gets the row back with `removed` set and no text.
 * - **The 500-entry cap and the one pinned entry** are checked in a transaction that first takes
 *   `lockKey(tx, 'party-journal:<partyId>')`, so two writes at once cannot both pass.
 * - **One unread notice per party.** A new entry tells every other member with the keyed notice `party-journal-entry`;
 *   a second entry before the first is read refreshes that row (`dedupeUnread`). Editing never notifies.
 * - **Reports.** A member may report an entry (`journalReadableBy`); a takedown stamps `moderatedAt`, and a removal
 *   review clears it (`removal-restore.server.ts`).
 */
import type { Prisma } from '@prisma/client';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { ERROR_CODES, refusalBody, type ErrorCode } from '@/lib/errors/codes';
import { reachableRecipients } from '@/lib/games/thread-notices.server';
import { createNotification } from '@/lib/notifications.server';
import { notice } from '@/lib/notifications/notice-keys';
import { prisma } from '@/lib/prisma.server';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import { decodeCursor, encodeCursor, JOURNAL_MAX_ENTRIES, JOURNAL_PAGE, type JournalSortKey } from './journal';
import type { JournalEntry, JournalList } from './journal.contract';
import { partyAccess } from './party-access.server';
import { PARTY_MAX_MEMBERS, PARTY_MAX_RUN } from './party-limits';

export type Refused = { ok: false; code: ErrorCode };
export type Done<T> = { ok: true; value: T };
const refuse = (code: ErrorCode): Refused => ({ ok: false, code });

/** The JSON a route answers with for a refusal code (its status comes from the catalogue). */
export function journalRefusal(code: ErrorCode): Response {
  const params = code === 'PARTY_JOURNAL_LIMIT' ? { max: JOURNAL_MAX_ENTRIES } : undefined;
  return Response.json(
    { ...refusalBody(code, params) },
    { status: ERROR_CODES[code].http, headers: { 'Cache-Control': 'private, no-store' } },
  );
}

/** The longest title carried in a notice. */
const NOTICE_TITLE_CHARS = 80;

const ENTRY_SELECT = {
  id: true,
  title: true,
  body: true,
  sessionOn: true,
  pinned: true,
  createdAt: true,
  updatedAt: true,
  moderatedAt: true,
} as const;

interface StoredEntry {
  id: string;
  title: string;
  body: string;
  sessionOn: string | null;
  pinned: boolean;
  createdAt: Date;
  updatedAt: Date;
  moderatedAt: Date | null;
}

/** One stored row as its reader sees it: a removed entry carries no text. Only the game master is ever given one. */
export function entryView(row: StoredEntry): JournalEntry {
  const removed = row.moderatedAt !== null;
  return {
    id: row.id,
    title: removed ? '' : row.title,
    body: removed ? '' : row.body,
    sessionOn: row.sessionOn,
    pinned: row.pinned,
    createdAt: row.createdAt.getTime(),
    updatedAt: row.updatedAt.getTime(),
    removed,
  };
}

const keyOf = (row: StoredEntry): JournalSortKey => ({
  sessionOn: row.sessionOn,
  createdAt: row.createdAt.getTime(),
  id: row.id,
});

/** The party the caller runs or plays in and may sit at (not banned, not blocked with its game master), or `null`. */
async function seatedParty(userId: string, partyId: string) {
  const party = await prisma.rmhCharacterParty.findFirst({
    where: { id: partyId, OR: [{ ownerId: userId }, { members: { some: { userId } } }] },
    select: { id: true, name: true, ownerId: true },
  });
  if (!party) return null;
  return (await partyAccess(userId, party)) ? party : null;
}

/** What a write needs: the game master's own party, or the refusal to answer with. */
async function gmParty(userId: string, partyId: string) {
  const party = await seatedParty(userId, partyId);
  if (!party) return refuse('NOT_FOUND');
  if (party.ownerId !== userId) return refuse('FORBIDDEN');
  return { ok: true as const, party };
}

/** Rows strictly after `cursor` in the list's order (newest session first, undated last, newest written, id). */
function afterWhere(cursor: JournalSortKey): Prisma.RmhCharacterPartyJournalEntryWhereInput {
  const at = new Date(cursor.createdAt);
  if (cursor.sessionOn === null) {
    return {
      OR: [
        { sessionOn: null, createdAt: { lt: at } },
        { sessionOn: null, createdAt: at, id: { lt: cursor.id } },
      ],
    };
  }
  return {
    OR: [
      { sessionOn: { lt: cursor.sessionOn } },
      { sessionOn: null },
      { sessionOn: cursor.sessionOn, createdAt: { lt: at } },
      { sessionOn: cursor.sessionOn, createdAt: at, id: { lt: cursor.id } },
    ],
  };
}

/* -------------------------------------------------------------------------- */
/* Reading                                                                    */
/* -------------------------------------------------------------------------- */

/**
 * A page of the journal for a current member, or `null` (a 404). The first page also carries the pinned entry, which
 * the list never repeats. A player never reads a taken-down entry; the game master reads it as `removed`.
 */
export async function listJournal(userId: string, partyId: string, after?: string): Promise<JournalList | null> {
  const party = await seatedParty(userId, partyId);
  if (!party) return null;
  const isGm = party.ownerId === userId;
  const cursor = after ? decodeCursor(after) : null;
  if (after && !cursor) return null;
  const visible: Prisma.RmhCharacterPartyJournalEntryWhereInput = {
    partyId,
    ...(isGm ? {} : { moderatedAt: null }),
  };
  const [pinned, rows] = await Promise.all([
    cursor
      ? Promise.resolve(null)
      : prisma.rmhCharacterPartyJournalEntry.findFirst({
          where: { ...visible, pinned: true },
          select: ENTRY_SELECT,
        }),
    prisma.rmhCharacterPartyJournalEntry.findMany({
      where: { ...visible, pinned: false, ...(cursor ? { AND: [afterWhere(cursor)] } : {}) },
      orderBy: [{ sessionOn: { sort: 'desc', nulls: 'last' } }, { createdAt: 'desc' }, { id: 'desc' }],
      take: JOURNAL_PAGE + 1,
      select: ENTRY_SELECT,
    }),
  ]);
  const page = rows.slice(0, JOURNAL_PAGE);
  const last = page[page.length - 1];
  return {
    pinned: pinned ? entryView(pinned) : null,
    entries: page.map(entryView),
    next: rows.length > JOURNAL_PAGE && last ? encodeCursor(keyOf(last)) : null,
    canWrite: isGm,
  };
}

/* -------------------------------------------------------------------------- */
/* Writing (the game master only)                                             */
/* -------------------------------------------------------------------------- */

export interface NewEntry {
  title: string;
  body: string;
  sessionOn?: string | null | undefined;
  pinned?: boolean | undefined;
}

/** Tell every other member there is a new entry: one unread notice per party. Never throws; the entry is committed. */
async function notifyNewEntry(party: { id: string; name: string; ownerId: string }, title: string): Promise<void> {
  try {
    const seats = await prisma.rmhCharacterPartyMember.findMany({
      where: { partyId: party.id },
      take: PARTY_MAX_MEMBERS,
      select: { userId: true },
    });
    const recipients = await reachableRecipients(
      party.ownerId,
      (Array.isArray(seats) ? seats : []).map((s) => s.userId),
    );
    // One after another: at most a party's seats, and parallel writes would only crowd the connection pool.
    for (const userId of recipients) {
      await createNotification({
        type: 'SYSTEM',
        userId,
        entityType: 'party_journal',
        entityId: party.id,
        preview: notice('party-journal-entry', { party: party.name, title: title.slice(0, NOTICE_TITLE_CHARS) }),
        link: `/rmhcharacters#p=${party.id}&journal`,
        dedupeUnread: true,
      });
    }
  } catch (err) {
    console.error('[party-journal] notifyNewEntry failed:', err);
  }
}

export async function createJournalEntry(
  userId: string,
  partyId: string,
  input: NewEntry,
): Promise<Refused | Done<JournalEntry>> {
  const seat = await gmParty(userId, partyId);
  if (!seat.ok) return seat;
  const row = await prisma.$transaction(async (tx) => {
    await lockKey(tx, `party-journal:${partyId}`);
    const count = await tx.rmhCharacterPartyJournalEntry.count({ where: { partyId } });
    if (count >= JOURNAL_MAX_ENTRIES) return null;
    if (input.pinned) {
      await tx.rmhCharacterPartyJournalEntry.updateMany({
        where: { partyId, pinned: true },
        data: { pinned: false },
      });
    }
    return tx.rmhCharacterPartyJournalEntry.create({
      data: {
        partyId,
        authorId: userId,
        title: input.title,
        body: input.body,
        sessionOn: input.sessionOn ?? null,
        pinned: input.pinned === true,
      },
      select: ENTRY_SELECT,
    });
  });
  if (!row) return refuse('PARTY_JOURNAL_LIMIT');
  await notifyNewEntry(seat.party, input.title);
  return { ok: true, value: entryView(row) };
}

export interface EntryPatch {
  title?: string | undefined;
  body?: string | undefined;
  sessionOn?: string | null | undefined;
  pinned?: boolean | undefined;
}

/**
 * Edit an entry. A removed entry cannot be edited (the same 404 as a missing one). Pinning clears the previous pin in
 * the same transaction. Editing never notifies.
 */
export async function updateJournalEntry(
  userId: string,
  partyId: string,
  entryId: string,
  patch: EntryPatch,
): Promise<Refused | Done<JournalEntry>> {
  const seat = await gmParty(userId, partyId);
  if (!seat.ok) return seat;
  const data: Prisma.RmhCharacterPartyJournalEntryUpdateManyMutationInput = {
    ...(patch.title !== undefined ? { title: patch.title } : {}),
    ...(patch.body !== undefined ? { body: patch.body } : {}),
    ...(patch.sessionOn !== undefined ? { sessionOn: patch.sessionOn } : {}),
    ...(patch.pinned !== undefined ? { pinned: patch.pinned } : {}),
  };
  const row = await prisma.$transaction(async (tx) => {
    await lockKey(tx, `party-journal:${partyId}`);
    // Compare-and-set on the stamp: an entry a moderator removed since the page loaded matches nothing.
    const done = await tx.rmhCharacterPartyJournalEntry.updateMany({
      where: { id: entryId, partyId, moderatedAt: null },
      data,
    });
    if (done.count !== 1) return null;
    if (patch.pinned === true) {
      await tx.rmhCharacterPartyJournalEntry.updateMany({
        where: { partyId, pinned: true, id: { not: entryId } },
        data: { pinned: false },
      });
    }
    return tx.rmhCharacterPartyJournalEntry.findFirst({ where: { id: entryId, partyId }, select: ENTRY_SELECT });
  });
  return row ? { ok: true, value: entryView(row) } : refuse('NOT_FOUND');
}

/** Delete an entry (a removed one too: that frees its place under the cap). */
export async function deleteJournalEntry(
  userId: string,
  partyId: string,
  entryId: string,
): Promise<Refused | Done<true>> {
  const seat = await gmParty(userId, partyId);
  if (!seat.ok) return seat;
  const done = await prisma.rmhCharacterPartyJournalEntry.deleteMany({ where: { id: entryId, partyId } });
  return done.count === 1 ? { ok: true, value: true } : refuse('NOT_FOUND');
}

/* -------------------------------------------------------------------------- */
/* Reports and takedowns                                                      */
/* -------------------------------------------------------------------------- */

/** The game master whose entry a report is about, or `null` for a missing entry or one already removed. */
export async function journalReportAuthor(entryId: string): Promise<string | null> {
  const row = await prisma.rmhCharacterPartyJournalEntry.findUnique({
    where: { id: entryId },
    select: { authorId: true, moderatedAt: true },
  });
  return row && !row.moderatedAt ? row.authorId : null;
}

/** Whether `userId` may read this entry now: a current member of its party who may sit at the table. */
export async function journalReadableBy(entryId: string, userId: string): Promise<boolean> {
  const row = await prisma.rmhCharacterPartyJournalEntry.findUnique({
    where: { id: entryId },
    select: { partyId: true, moderatedAt: true },
  });
  if (!row || row.moderatedAt) return false;
  return (await seatedParty(userId, row.partyId)) !== null;
}

/** A moderator's removal; idempotent (an entry already removed keeps its first stamp). Returns whether this call did it. */
export async function takeDownJournalEntry(entryId: string, now: Date = new Date()): Promise<boolean> {
  const done = await prisma.rmhCharacterPartyJournalEntry.updateMany({
    where: { id: entryId, moderatedAt: null },
    data: { moderatedAt: now },
  });
  return done.count === 1;
}

/** What a moderator reads in the queue, keyed by entry id, whatever the entry's state. */
export async function journalPreviews(entryIds: readonly string[]): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  if (entryIds.length === 0) return out;
  const rows = await prisma.rmhCharacterPartyJournalEntry.findMany({
    where: { id: { in: [...entryIds] } },
    take: entryIds.length,
    select: {
      id: true,
      title: true,
      body: true,
      party: { select: { name: true } },
      author: { select: userDisplaySelect },
    },
  });
  for (const r of rows) {
    const author = resolveUser(r.author).name ?? 'Unknown';
    out.set(r.id, `Party journal entry "${r.title}" in "${r.party.name}" by ${author}: ${r.body}`);
  }
  return out;
}

export interface JournalTarget {
  id: string;
  title: string;
  href: string;
}

/**
 * What the reporter sees of their own report: the entries they may still read (a current member of the party, entry
 * not removed, game master not one they blocked). Anything else reads "no longer available".
 */
export async function journalTargets(
  viewerId: string,
  entryIds: readonly string[],
  hiddenAuthors: readonly string[],
): Promise<JournalTarget[]> {
  if (entryIds.length === 0) return [];
  const rows = await prisma.rmhCharacterPartyJournalEntry.findMany({
    where: {
      id: { in: [...entryIds] },
      moderatedAt: null,
      authorId: { notIn: [...hiddenAuthors] },
      party: { OR: [{ ownerId: viewerId }, { members: { some: { userId: viewerId } } }] },
    },
    take: entryIds.length,
    select: { id: true, title: true, partyId: true },
  });
  return rows.map((r) => ({ id: r.id, title: r.title, href: `/rmhcharacters#p=${r.partyId}&journal` }));
}

/* -------------------------------------------------------------------------- */
/* The account export                                                         */
/* -------------------------------------------------------------------------- */

/** The member's own entries for the account export: title, body, day and the party's name. */
export async function exportPartyJournal(userId: string) {
  const rows = await prisma.rmhCharacterPartyJournalEntry.findMany({
    where: { authorId: userId },
    orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
    take: JOURNAL_MAX_ENTRIES * PARTY_MAX_RUN,
    select: {
      title: true,
      body: true,
      sessionOn: true,
      pinned: true,
      createdAt: true,
      party: { select: { name: true } },
    },
  });
  return rows.map((r) => ({
    partyName: r.party.name,
    title: r.title,
    body: r.body,
    sessionOn: r.sessionOn,
    pinned: r.pinned,
    created: r.createdAt.toISOString(),
  }));
}
