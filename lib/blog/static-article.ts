/**
 * When a Log may be served as a static article: the page with no app, plus a small island that hydrates only the article
 * (docs/article-islands-spike.md has the measurement: about 134 KB of JavaScript instead of about 354 KB).
 *
 * It is a decision about ONE request, made by the loader, and every condition protects something that the island or the
 * edge cache cannot give:
 *
 *  - `enabled`: the STATIC_ARTICLES=1 switch. Off by default, so shipping this changes nothing until it is turned on.
 *  - no cookies that change the render: a session (the app's signed-in shell, follow controls and composer need the app),
 *    `rmh-lang` (the island has no catalogs for another language), `rmh-fonts`, `rmh-data-saver`, `rmh-css`, and a
 *    `Save-Data` header. The same cookies make the edge cache bypass (deploy/apply-cloudflare-cache-rules.sh), so the page
 *    cached for everyone else is always the static one, never a variant with someone's settings in it.
 *  - the default language: a visitor whose browser asks for another one is served in it by the app, which the island
 *    cannot do on its own.
 *  - `adsConfigured` is false: an ad unit and the cookie banner that gates it need the app (docs/adsense.md). Turning ads
 *    on turns static articles off by itself, so it can never silently take their revenue away.
 *  - not an announcement: its discussion thread is interactive and has no island.
 *  - published: a draft or scheduled Log is an admin's, who is signed in anyway.
 *  - no `?p=` passage code: scrolling to and marking a linked passage is the app's job.
 *
 * The island may leave out the follow controls, the ad slot and the discussion because, for a request that passes all of
 * this, they render nothing: components/blog/ArticleContent.tsx.
 */

/** Cookies whose presence means this visitor's page is not the one every anonymous visitor gets. */
const PERSONAL_COOKIES = ['session_token', 'rmh-lang=', 'rmh-fonts=', 'rmh-data-saver=', 'rmh-css='] as const;

export interface StaticArticleRequest {
  enabled: boolean;
  /** The request's `Cookie` header. */
  cookie: string | null | undefined;
  /** The request's `Save-Data` header. */
  saveData: string | null | undefined;
  /** The locale the page will be rendered in. */
  locale: string;
  defaultLocale: string;
  /** A publisher id is configured (lib/ads/adsense.ts). */
  adsConfigured: boolean;
}

export interface StaticArticlePost {
  announcement?: boolean | null;
  status?: string | null;
}

export function decideStaticArticle(
  req: StaticArticleRequest,
  post: StaticArticlePost,
  search: { p?: string } = {},
): boolean {
  if (!req.enabled) return false;
  if (req.adsConfigured) return false;
  if (req.locale !== req.defaultLocale) return false;
  if ((req.saveData ?? '').trim().toLowerCase() === 'on') return false;
  const cookie = req.cookie ?? '';
  if (PERSONAL_COOKIES.some((c) => cookie.includes(c))) return false;
  if (post.announcement === true) return false;
  if (post.status && post.status !== 'published') return false;
  if (search.p) return false;
  return true;
}
