/**
 * A member's weekly watches: list, add, switch the email, remove, and the account export. Every query names the watch
 * by (member, id) or (member, picks), which is the ownership check. Naming the picks costs nothing: each is a single
 * OpenAlex record, free and kept a week (`pickInfo`).
 */
import { prisma } from '@/lib/prisma.server';
import { parsePicks } from '../cosci/topic';
import { pickInfo } from '../scholar/topics.server';
import type { WatchView } from '../watches.contract';
import { isWatchNames, WATCH_LIMIT, watchKey, type WatchName } from './watch';

const VIEW_SELECT = { id: true, picks: true, names: true, email: true, lastRunAt: true, createdAt: true } as const;

interface Row {
  id: string;
  picks: string;
  names: unknown;
  email: boolean;
  lastRunAt: Date | null;
  createdAt: Date;
}

function view(r: Row): WatchView {
  return {
    id: r.id,
    picks: r.picks,
    // A row always holds a snapshot written here; a malformed one shows its ids rather than failing the list.
    names: isWatchNames(r.names) ? r.names : (parsePicks(r.picks) ?? []).map((p) => ({ ...p, name: p.id })),
    email: r.email,
    lastRunAt: r.lastRunAt?.toISOString() ?? null,
    createdAt: r.createdAt.toISOString(),
  };
}

export async function listWatches(userId: string): Promise<WatchView[]> {
  const rows = await prisma.researchWatch.findMany({
    where: { userId },
    orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
    take: WATCH_LIMIT,
    select: VIEW_SELECT,
  });
  return rows.map(view);
}

export type AddResult = { ok: true; watch: WatchView } | { ok: false; reason: 'invalid' | 'not-found' | 'limit' };

/**
 * Watch a set of picks, named from OpenAlex. Watching a set already watched turns its email back on and keeps its
 * memory of papers sent. A `SourceError` from OpenAlex is thrown for the route to answer.
 */
export async function addWatch(userId: string, pick: string): Promise<AddResult> {
  const refs = parsePicks(pick);
  if (!refs || refs.length === 0) return { ok: false, reason: 'invalid' };
  const key = watchKey(refs);

  const existing = await prisma.researchWatch.findUnique({ where: { userId_picks: { userId, picks: key } }, select: VIEW_SELECT });
  if (existing) {
    if (existing.email) return { ok: true, watch: view(existing) };
    const on = await prisma.researchWatch.update({ where: { id: existing.id }, data: { email: true }, select: VIEW_SELECT });
    return { ok: true, watch: view(on) };
  }
  if ((await prisma.researchWatch.count({ where: { userId } })) >= WATCH_LIMIT) return { ok: false, reason: 'limit' };

  const named = await Promise.all(refs.map((r) => pickInfo(r)));
  if (named.some((n) => n == null)) return { ok: false, reason: 'not-found' };
  // Kept in the canonical order, so the list and the email read the same whichever order they were picked in.
  const names: WatchName[] = named
    .filter((n): n is NonNullable<typeof n> => n != null)
    .map((n) => ({ kind: n.kind, id: n.id, name: n.name.slice(0, 200) }))
    .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));

  // A second request for the same set, racing this one, lands on the unique index and returns that row.
  const row = await prisma.researchWatch.upsert({
    where: { userId_picks: { userId, picks: key } },
    create: { userId, picks: key, names: names as unknown as object },
    update: { email: true },
    select: VIEW_SELECT,
  });
  return { ok: true, watch: view(row) };
}

export async function setWatchEmail(userId: string, id: string, email: boolean): Promise<WatchView | null> {
  const res = await prisma.researchWatch.updateMany({ where: { id, userId }, data: { email } });
  if (res.count === 0) return null;
  const row = await prisma.researchWatch.findFirst({ where: { id, userId }, select: VIEW_SELECT });
  return row ? view(row) : null;
}

export async function removeWatch(userId: string, id: string): Promise<boolean> {
  const res = await prisma.researchWatch.deleteMany({ where: { id, userId } });
  return res.count > 0;
}

export interface WatchExportRow {
  picks: string;
  names: WatchName[];
  email: boolean;
  createdAt: string;
  lastRunAt: string | null;
  /** The papers already emailed for the watch, newest first. */
  sentIds: string[];
}

/** The account export: what the member watches, whether the email is on, and what it sent. No row ids, no user id. */
export async function exportWatchesForAccount(userId: string): Promise<WatchExportRow[]> {
  const rows = await prisma.researchWatch.findMany({
    where: { userId },
    take: WATCH_LIMIT,
    orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
    select: { ...VIEW_SELECT, sentIds: true },
  });
  return rows.map(({ sentIds, ...r }) => {
    const v = view(r);
    return { picks: v.picks, names: v.names, email: v.email, createdAt: v.createdAt, lastRunAt: v.lastRunAt, sentIds };
  });
}
