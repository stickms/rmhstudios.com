/**
 * A Steam app's news feed from `ISteamNews/GetNewsForApp`, which needs no key. Server-only; the body parser is
 * `./news.ts`. Requests go only to `api.steampowered.com`, and every part of the URL is a number or a fixed word.
 */
import { orFallback } from '@/lib/errors/settle';
import type { SteamNewsItem } from './news';

const NEWS_URL = 'https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/';
/** Identifies the client without saying who runs it. */
const USER_AGENT = 'rmh-steam/1.0';

export class SteamNewsError extends Error {
  constructor(
    message: string,
    readonly status: number | null,
  ) {
    super(message);
    this.name = 'SteamNewsError';
  }
}

type Row = Record<string, unknown>;
const str = (v: unknown): string => (typeof v === 'string' ? v : '');

/**
 * The app's latest `count` posts (at most 100) from its own announcements feed, newest first, bodies whole. Press
 * coverage Steam mixes into the default feed is left out.
 */
export async function getAppNews(appId: number, count = 30, timeoutMs = 15_000): Promise<SteamNewsItem[]> {
  if (!Number.isInteger(appId) || appId <= 0) throw new SteamNewsError('bad app id', null);
  const url = new URL(NEWS_URL);
  url.searchParams.set('appid', String(appId));
  url.searchParams.set('count', String(Math.min(100, Math.max(1, Math.floor(count)))));
  url.searchParams.set('maxlength', '0');
  url.searchParams.set('feeds', 'steam_community_announcements');
  url.searchParams.set('format', 'json');
  let res: Response;
  try {
    res = await fetch(url, {
      headers: { 'User-Agent': USER_AGENT, Accept: 'application/json' },
      signal: AbortSignal.timeout(timeoutMs),
    });
  } catch (err) {
    throw new SteamNewsError(`steam news unreachable: ${(err as Error).name}`, null);
  }
  if (!res.ok) {
    if (res.body) await orFallback(res.body.cancel(), undefined, { source: 'steam:news-cancel' });
    throw new SteamNewsError(`steam news ${res.status}`, res.status);
  }
  const body = (await res.json()) as { appnews?: { newsitems?: unknown } };
  const items = Array.isArray(body.appnews?.newsitems) ? (body.appnews.newsitems as Row[]) : [];
  return items
    .filter((r) => r && typeof r === 'object' && str(r.gid) && str(r.title))
    .map((r) => ({
      id: str(r.gid),
      title: str(r.title).trim(),
      date: typeof r.date === 'number' ? r.date : 0,
      url: `https://store.steampowered.com/news/app/${appId}/view/${encodeURIComponent(str(r.gid))}`,
      tags: Array.isArray(r.tags) ? r.tags.filter((t): t is string => typeof t === 'string') : [],
      contents: str(r.contents),
    }))
    .sort((a, b) => b.date - a.date);
}
