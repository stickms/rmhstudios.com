/**
 * Weekly watches (PR4): the pure part. A member watches a set of OpenAlex keywords or topics (the picks of
 * /rmh-research/topics); once a week the run lists each watched set's newest papers and emails each member the ones
 * they have not been sent. Client-safe: no database, no server imports. The server halves are `watches.server.ts` (the
 * member's list) and `run.server.ts` (the weekly run).
 *
 * The email is English, as every email the site sends is today: the templates carry no locale yet.
 */
import { MAX_PICKS, worksFilter } from '../cosci/topic';
import type { TopicPickRef } from '../topics.contract';
import type { WorkSummary } from '../scholar/types';

const DAY_MS = 86_400_000;

/** A member keeps at most this many watches. */
export const WATCH_LIMIT = 10;
/** The run asks for papers published in the last three weeks, so a paper OpenAlex indexes a fortnight late still comes. */
export const WATCH_WINDOW_DAYS = 21;
/** One list call per watched set, newest first. */
export const WATCH_ROWS = 25;
/** One email names at most this many papers for each watch, and links to the rest. */
export const WATCH_EMAIL_PER_WATCH = 5;
/** A watch remembers this many papers it has sent, newest first. */
export const WATCH_SENT_KEEP = 200;
/**
 * A member is served again once their last run is this old. The cron runs daily at a fixed hour; half a day of slack
 * keeps a job that started a few minutes late from pushing the member to the next day.
 */
export const WATCH_GAP_MS = 6.5 * DAY_MS;
/** The most list calls one daily run spends (distinct watched sets), within the job lane's own share. */
export const WATCH_RUN_CREDITS = 60;

/** A pick as the member chose it, with the name OpenAlex displayed then. */
export interface WatchName extends TopicPickRef {
  name: string;
}

/** A paper as the email names it. */
export interface WatchPaper {
  id: string;
  title: string;
  byline: string;
  venue: string | null;
  /** ISO date. */
  date: string | null;
}

/** The picks in their canonical order, comma-separated: the watch's key and the topics page's `pick=`. */
export function watchKey(picks: readonly TopicPickRef[]): string {
  return [...new Set(picks.map((p) => p.id))].sort().join(',');
}

/** Whether `names` is a well-formed snapshot of one to three picks. */
export function isWatchNames(value: unknown): value is WatchName[] {
  return (
    Array.isArray(value) &&
    value.length >= 1 &&
    value.length <= MAX_PICKS &&
    value.every(
      (n) =>
        n != null &&
        typeof n === 'object' &&
        (n.kind === 'keyword' || n.kind === 'topic') &&
        typeof n.id === 'string' &&
        typeof n.name === 'string',
    )
  );
}

function daysBefore(todayUtc: string, days: number): string {
  return new Date(Date.parse(`${todayUtc}T00:00:00Z`) - days * DAY_MS).toISOString().slice(0, 10);
}

/** The run's list filter: every pick, no paratext, published in the window and not dated ahead of today. */
export function watchFilter(picks: readonly TopicPickRef[], todayUtc: string): string {
  return `${worksFilter(picks, 'newest', todayUtc)},from_publication_date:${daysBefore(todayUtc, WATCH_WINDOW_DAYS)}`;
}

/**
 * Whether a member's weekly slot has come round: none of their watches has been served yet, or the latest serving is
 * at least {@link WATCH_GAP_MS} old. Taking the latest keeps one email a week however many watches the member adds:
 * a watch made two days after an email waits for the member's next slot.
 */
export function memberDue(lastRuns: readonly (Date | null)[], now: Date): boolean {
  const times = lastRuns.filter((d): d is Date => d != null).map((d) => d.getTime());
  if (times.length === 0) return true;
  return now.getTime() - Math.max(...times) >= WATCH_GAP_MS;
}

/** The papers in `rows` (newest first) this watch has not sent before. */
export function freshPapers(rows: readonly WatchPaper[], sent: readonly string[]): WatchPaper[] {
  const seen = new Set(sent);
  return rows.filter((r) => !seen.has(r.id));
}

/** The watch's memory after sending `now`: those first, then what it had, each once, at most {@link WATCH_SENT_KEEP}. */
export function nextSent(prev: readonly string[], now: readonly string[]): string[] {
  return [...new Set([...now, ...prev])].slice(0, WATCH_SENT_KEEP);
}

/** `A. Greif, B. Ro et al.`: the first two names, and "et al." for more. */
export function bylineOf(work: Pick<WorkSummary, 'authors' | 'moreAuthors'>): string {
  const names = work.authors.map((a) => a.name.trim()).filter(Boolean);
  if (names.length === 0) return '';
  const head = names.slice(0, 2).join(', ');
  return names.length > 2 || work.moreAuthors ? `${head} et al.` : head;
}

export function paperOf(work: WorkSummary): WatchPaper {
  return { id: work.id, title: work.title, byline: bylineOf(work), venue: work.venue, date: work.date };
}

/** One watch's part of an email. */
export interface WatchSection {
  names: readonly WatchName[];
  /** The watch key, for the link to its full list. */
  picks: string;
  /** The papers to name, newest first, at most {@link WATCH_EMAIL_PER_WATCH}. */
  papers: readonly WatchPaper[];
  /** New papers beyond those named. */
  more: number;
}

export interface WatchEmail {
  subject: string;
  html: string;
  text: string;
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** `2026-12-09` as `9 Dec 2026`. */
export function dayLabel(iso: string | null): string | null {
  const m = iso ? /^(\d{4})-(\d{2})-(\d{2})/.exec(iso) : null;
  if (!m) return null;
  const month = MONTHS[Number(m[2]) - 1];
  return month ? `${Number(m[3])} ${month} ${m[1]}` : null;
}

function esc(value: string): string {
  return value.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c] ?? c);
}

function clip(value: string, max: number): string {
  return value.length <= max ? value : `${value.slice(0, max - 1).trimEnd()}…`;
}

export function sectionTitle(names: readonly WatchName[]): string {
  return names.map((n) => n.name).join(' and ');
}

function metaLine(p: WatchPaper): string {
  return [p.byline, p.venue, dayLabel(p.date)].filter((x): x is string => !!x).join(' · ');
}

/**
 * The weekly email: for each watch with something new, its newest papers and a link to the rest. Inline styles only
 * (mail clients ignore stylesheets and tokens), in the site's ink and ground, set in a serif.
 */
export function renderWatchEmail(
  sections: readonly WatchSection[],
  opts: { siteUrl: string; unsubscribeUrl: string; manageUrl: string },
): WatchEmail {
  const total = sections.reduce((n, s) => n + s.papers.length + s.more, 0);
  const only = sections.length === 1 ? sections[0] : undefined;
  const subject =
    total === 1 && only
      ? `A new paper on ${clip(sectionTitle(only.names), 70)}`
      : only
        ? `${total} new papers on ${clip(sectionTitle(only.names), 60)}`
        : `${total} new papers on ${sections.length} topics you watch`;

  const paperUrl = (p: WatchPaper) => `${opts.siteUrl}/rmh-research/paper/${encodeURIComponent(p.id)}`;
  const listUrl = (s: WatchSection) => `${opts.siteUrl}/rmh-research/topics?pick=${encodeURIComponent(s.picks)}&order=newest`;
  const ink = '#131311';
  const ink2 = '#4d4d47';
  const hair = '#d8d5cb';
  const serif = "Georgia,'Times New Roman',serif";

  const sectionHtml = (s: WatchSection) =>
    `<tr><td style="padding:28px 0 6px;border-top:3px solid ${ink}">` +
    `<div style="font-family:${serif};font-size:13px;color:${ink2};margin:0 0 4px">${esc(s.names.map((n) => (n.kind === 'topic' ? 'Topic' : 'Keyword')).join(' and '))}</div>` +
    `<div style="font-family:${serif};font-size:20px;line-height:1.3;color:${ink};font-weight:600">${esc(sectionTitle(s.names))}</div>` +
    `</td></tr>` +
    s.papers
      .map(
        (p) =>
          `<tr><td style="padding:12px 0;border-bottom:1px solid ${hair}">` +
          `<a href="${esc(paperUrl(p))}" style="font-family:${serif};font-size:16px;line-height:1.4;color:${ink};text-decoration:underline">${esc(clip(p.title, 240))}</a>` +
          `<div style="font-family:${serif};font-size:13px;line-height:1.5;color:${ink2};margin-top:3px">${esc(metaLine(p))}</div>` +
          `</td></tr>`,
      )
      .join('') +
    `<tr><td style="padding:12px 0 28px;font-family:${serif};font-size:14px">` +
    `<a href="${esc(listUrl(s))}" style="color:${ink}">${s.more > 0 ? `${s.more} more, and the whole list` : 'The whole list'}</a>` +
    `</td></tr>`;

  const html =
    `<!doctype html><html lang="en"><body style="margin:0;background:#f5f4ee">` +
    `<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f5f4ee"><tr><td align="center" style="padding:28px 16px">` +
    `<table role="presentation" width="560" cellpadding="0" cellspacing="0" style="max-width:560px">` +
    `<tr><td style="font-family:${serif};font-size:13px;letter-spacing:0.04em;color:${ink2};padding-bottom:6px">RMH Research</td></tr>` +
    `<tr><td style="font-family:${serif};font-size:28px;line-height:1.2;color:${ink};padding-bottom:6px">New papers on what you watch</td></tr>` +
    `<tr><td style="font-family:${serif};font-size:14px;line-height:1.5;color:${ink2};padding-bottom:12px">Published in the last three weeks and new to you, as OpenAlex files them.</td></tr>` +
    sections.map(sectionHtml).join('') +
    `<tr><td style="padding-top:32px;font-family:${serif};font-size:12px;line-height:1.6;color:${ink2}">` +
    `You get this once a week, only when something new matches what you watch. ` +
    `<a href="${esc(opts.manageUrl)}" style="color:${ink2}">Change what you watch</a> or ` +
    `<a href="${esc(opts.unsubscribeUrl)}" style="color:${ink2}">turn these emails off</a>.` +
    `</td></tr></table></td></tr></table></body></html>`;

  const text =
    `New papers on what you watch\n\n` +
    sections
      .map(
        (s) =>
          `${sectionTitle(s.names)}\n\n` +
          s.papers.map((p) => `${p.title}\n${metaLine(p)}\n${paperUrl(p)}`).join('\n\n') +
          `\n\n${s.more > 0 ? `${s.more} more, and the whole list` : 'The whole list'}: ${listUrl(s)}`,
      )
      .join('\n\n') +
    `\n\nChange what you watch: ${opts.manageUrl}\nTurn these emails off: ${opts.unsubscribeUrl}\n`;

  return { subject, html, text };
}
