/**
 * The weekly watch run (PR4). A daily pg-boss cron (`jobs.server.ts`) calls `runWatches`, which serves every member
 * whose weekly slot has come round:
 *
 *   1. Each watched set of picks is listed once a day, newest first over the last three weeks, in the gate's `job`
 *      lane (1 credit), and kept for the day, so every member watching the same set shares the call. A run spends at
 *      most `WATCH_RUN_CREDITS`, and asks the gate first whether it may.
 *   2. Each member gets one email naming, for each watch with email on, the papers it has not sent before. A watch
 *      remembers what it sent (`sentIds`), so a paper OpenAlex indexes late arrives once, and never twice.
 *   3. `sendOnce` claims `research:<date>`, so a retried or double-fired job sends nothing twice. A watch's memory and
 *      `lastRunAt` move only after its email went out, or when there was nothing new to send.
 *
 * When the lane closes or the run's credits are spent, the members not yet served stay due and are served the next
 * day, oldest-served first. Nothing about a member reaches OpenAlex: only checked topic ids and keyword slugs do.
 */
import { cached } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import { sendOnce } from '@/lib/email/deliveries.server';
import { signUnsubToken } from '@/lib/email/unsubscribe';
import { SITE_URL } from '@/lib/seo';
import { WORK_ROW_SELECT, toWorkSummary, type RawWork } from '../scholar/openalex.server';
import { isWorkId, oaJob, oaJobStart } from '../cosci/openalex.server';
import { parsePicks, worksSort } from '../cosci/topic';
import {
  freshPapers,
  isWatchNames,
  memberDue,
  nextSent,
  paperOf,
  renderWatchEmail,
  WATCH_EMAIL_PER_WATCH,
  WATCH_ROWS,
  WATCH_RUN_CREDITS,
  watchFilter,
  type WatchPaper,
  type WatchSection,
} from './watch';

const DAY_MS = 86_400_000;

export interface WatchRunResult {
  /** Members with a watch whose email is on. */
  members: number;
  /** Of those, the ones whose weekly slot had come round. */
  due: number;
  sent: number;
  /** Served with nothing new to send. */
  empty: number;
  failed: number;
  /** Distinct watched sets listed (calls made or found kept today). */
  sets: number;
  /** Why the run stopped before serving everyone due, if it did. */
  stopped: 'gate' | 'credits' | 'source' | null;
}

interface WatchRow {
  id: string;
  userId: string;
  picks: string;
  names: unknown;
  lastRunAt: Date | null;
  sentIds: string[];
  user: { email: string | null };
}

class Stop extends Error {
  constructor(readonly why: 'credits' | 'source') {
    super(why);
  }
}

const ymd = (d: Date) => d.toISOString().slice(0, 10);

interface RawList {
  results?: RawWork[] | null;
}

/** One watched set's newest papers, kept for the day for every member who watches it. */
function listSet(picks: string, today: string, spend: () => void): Promise<WatchPaper[]> {
  return cached<WatchPaper[]>(`rr:cs:watch:v1:${picks}:${today}`, DAY_MS, async () => {
    const refs = parsePicks(picks);
    if (!refs || refs.length === 0) return [];
    spend();
    const raw = await oaJob<RawList>('/works', {
      filter: watchFilter(refs, today),
      sort: worksSort('newest'),
      'per-page': WATCH_ROWS,
      select: WORK_ROW_SELECT,
    });
    return (raw?.results ?? [])
      .map((r) => toWorkSummary(r))
      .filter((w) => isWorkId(w.id))
      .map(paperOf);
  });
}

export async function runWatches(now: Date = new Date()): Promise<WatchRunResult> {
  const result: WatchRunResult = { members: 0, due: 0, sent: 0, empty: 0, failed: 0, sets: 0, stopped: null };
  const rows: WatchRow[] = await prisma.researchWatch.findMany({
    where: {
      email: true,
      // A suspended or banned member gets no email.
      user: { OR: [{ bannedUntil: null }, { bannedUntil: { lte: now } }] },
    },
    orderBy: [{ userId: 'asc' }, { createdAt: 'asc' }],
    take: 20_000,
    select: { id: true, userId: true, picks: true, names: true, lastRunAt: true, sentIds: true, user: { select: { email: true } } },
  });

  const byMember = new Map<string, WatchRow[]>();
  for (const r of rows) {
    if (!r.user.email || !isWatchNames(r.names)) continue;
    byMember.set(r.userId, [...(byMember.get(r.userId) ?? []), r]);
  }
  result.members = byMember.size;

  // Served longest ago first, so a member a short run left out is first in line the next day.
  const last = (ws: WatchRow[]) => Math.max(0, ...ws.map((w) => w.lastRunAt?.getTime() ?? 0));
  const due = [...byMember.entries()]
    .filter(([, ws]) => memberDue(ws.map((w) => w.lastRunAt), now))
    .sort((a, b) => last(a[1]) - last(b[1]) || (a[0] < b[0] ? -1 : 1));
  result.due = due.length;
  if (due.length === 0) return result;

  const distinct = new Set(due.flatMap(([, ws]) => ws.map((w) => w.picks)));
  const gate = await oaJobStart(Math.min(distinct.size, WATCH_RUN_CREDITS));
  if (!gate.ok) {
    result.stopped = 'gate';
    return result;
  }

  const today = ymd(now);
  let spent = 0;
  const spend = () => {
    if (spent >= WATCH_RUN_CREDITS) throw new Stop('credits');
    spent++;
  };
  const listed = new Map<string, WatchPaper[]>();
  const papersFor = async (picks: string) => {
    const hit = listed.get(picks);
    if (hit) return hit;
    let papers: WatchPaper[];
    try {
      papers = await listSet(picks, today, spend);
    } catch (err) {
      if (err instanceof Stop) throw err;
      // The lane closed or OpenAlex failed: stop, and serve the rest tomorrow.
      console.error('[rmh-research watches] list failed:', err instanceof Error ? err.message : err);
      throw new Stop('source');
    }
    listed.set(picks, papers);
    result.sets = listed.size;
    return papers;
  };

  for (const [userId, watches] of due) {
    let fresh: { watch: WatchRow; papers: WatchPaper[] }[];
    try {
      fresh = [];
      for (const w of watches) fresh.push({ watch: w, papers: freshPapers(await papersFor(w.picks), w.sentIds) });
    } catch (err) {
      if (!(err instanceof Stop)) throw err;
      result.stopped = err.why;
      break;
    }

    const sections: WatchSection[] = fresh
      .filter((f) => f.papers.length > 0)
      .map((f) => ({
        names: isWatchNames(f.watch.names) ? f.watch.names : [],
        picks: f.watch.picks,
        papers: f.papers.slice(0, WATCH_EMAIL_PER_WATCH),
        more: Math.max(0, f.papers.length - WATCH_EMAIL_PER_WATCH),
      }));

    try {
      if (sections.length === 0) {
        await prisma.researchWatch.updateMany({ where: { id: { in: watches.map((w) => w.id) } }, data: { lastRunAt: now } });
        result.empty++;
        continue;
      }
      const unsubscribeUrl = `${SITE_URL}/api/email/unsubscribe?token=${encodeURIComponent(signUnsubToken(userId, undefined, 'research'))}&list=research`;
      const email = renderWatchEmail(sections, { siteUrl: SITE_URL, unsubscribeUrl, manageUrl: `${SITE_URL}/rmh-research/topics` });
      const outcome = await sendOnce({
        userId,
        kind: 'digest',
        dedupeKey: `research:${today}`,
        to: watches[0]!.user.email!,
        subject: email.subject,
        html: email.html,
        text: email.text,
        headers: { 'List-Unsubscribe': `<${unsubscribeUrl}>`, 'List-Unsubscribe-Post': 'List-Unsubscribe=One-Click' },
      });
      // 'duplicate' is today's email, already sent by an earlier attempt: record it as this one would have been.
      if (outcome === 'sent' || outcome === 'duplicate') {
        await prisma.$transaction(
          fresh.map((f) =>
            prisma.researchWatch.update({
              where: { id: f.watch.id },
              data: { lastRunAt: now, sentIds: nextSent(f.watch.sentIds, f.papers.map((p) => p.id)) },
            }),
          ),
        );
        if (outcome === 'sent') result.sent++;
      } else {
        result.failed++;
      }
    } catch (err) {
      result.failed++;
      console.error(`[rmh-research watches] email failed for ${userId}:`, err instanceof Error ? err.message : err);
    }
  }

  console.warn(`[rmh-research watches] run complete: ${JSON.stringify(result)}`);
  return result;
}
