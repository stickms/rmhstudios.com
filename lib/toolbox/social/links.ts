/**
 * Post links for the media downloader (`/tools/downloader`): every X, Instagram, TikTok and YouTube post in whatever was pasted,
 * once each. Pure and client-safe: the page parses what was pasted to list the posts, and the server parses the one
 * link it is sent again, so nothing but a post on one of these sites is ever looked up.
 */

export type SocialPlatform = 'x' | 'instagram' | 'tiktok' | 'youtube';

export interface SocialLink {
  platform: SocialPlatform;
  /** The post's id or shortcode. For a TikTok short link, the short code: the post is known once it is opened. */
  id: string;
  /** The post's own address, without tracking parameters. */
  url: string;
  /** A TikTok share link (`vm.tiktok.com/…`), which names no post until it is opened. */
  short?: boolean;
}

export interface FoundLinks {
  links: SocialLink[];
  /** Addresses on these sites that are not a post (a profile, a story), as written, so the page can say so. */
  unsupported: string[];
}

/** Sites that mirror a post for link previews at the same path; the post behind them is the one downloaded. */
const HOSTS: Record<string, SocialPlatform> = {
  'x.com': 'x',
  'twitter.com': 'x',
  'fxtwitter.com': 'x',
  'fixupx.com': 'x',
  'vxtwitter.com': 'x',
  'fixvx.com': 'x',
  'instagram.com': 'instagram',
  'instagr.am': 'instagram',
  'ddinstagram.com': 'instagram',
  'kkinstagram.com': 'instagram',
  'tiktok.com': 'tiktok',
  'vxtiktok.com': 'tiktok',
  'youtube.com': 'youtube',
  'youtube-nocookie.com': 'youtube',
  'youtu.be': 'youtube',
};

const HOST_PATTERN = Object.keys(HOSTS)
  .map((host) => host.replace('.', '\\.'))
  .join('|');
/** The character before must not be part of a longer name, so `netflix.com/…` is not read as `x.com/…`. */
const LINK = new RegExp(`(?<![\\w.@-])(?:https?://)?(?:[a-z0-9-]+\\.)*(?:${HOST_PATTERN})/[^\\s<>"'\`]+`, 'gi');

function platformOf(hostname: string): SocialPlatform | null {
  const host = hostname.toLowerCase();
  for (const [site, platform] of Object.entries(HOSTS)) {
    if (host === site || host.endsWith(`.${site}`)) return platform;
  }
  return null;
}

/** The post a single address names, or null when it is not a post on one of these sites. */
export function parseSocialLink(text: string): SocialLink | null {
  let url: URL;
  try {
    url = new URL(/^https?:\/\//i.test(text) ? text : `https://${text}`);
  } catch {
    return null;
  }
  const { pathname: path } = url;
  switch (platformOf(url.hostname)) {
    case 'x': {
      const id = /\/status(?:es)?\/(\d{1,20})(?!\d)/.exec(path)?.[1];
      return id ? { platform: 'x', id, url: `https://x.com/i/status/${id}` } : null;
    }
    case 'instagram': {
      // `/reels/audio/123` is a song's page, not a post.
      const id = /^(?:\/[\w.]+)?\/(?:p|reels?|tv)\/(?!audio(?:\/|$))([\w-]{5,64})(?:\/|$)/.exec(path)?.[1];
      return id ? { platform: 'instagram', id, url: `https://www.instagram.com/p/${id}/` } : null;
    }
    case 'tiktok': {
      const post = /^\/@([\w.-]*)\/(?:video|photo)\/(\d{6,25})(?!\d)/.exec(path);
      const id = post?.[2] ?? /^\/(?:v|embed(?:\/v\d)?|player\/v\d)\/(\d{6,25})(?!\d)/.exec(path)?.[1];
      if (id) return { platform: 'tiktok', id, url: tiktokUrl(id, post?.[1]) };
      const sharing = /^v[mt]\./i.test(url.hostname);
      const code = (sharing ? /^\/(\w{5,20})(?:\/|$)/ : /^\/t\/(\w{5,20})(?:\/|$)/).exec(path)?.[1];
      if (!code) return null;
      const host = sharing ? url.hostname.slice(0, 2).toLowerCase() + '.tiktok.com' : 'www.tiktok.com/t';
      return { platform: 'tiktok', id: code, url: `https://${host}/${code}/`, short: true };
    }
    case 'youtube': {
      const named = /^\/(?:shorts|live|embed|v)\/([\w-]{11})(?:\/|$)/.exec(path)?.[1];
      const short = /(?:^|\.)youtu\.be$/i.test(url.hostname) ? /^\/([\w-]{11})(?:\/|$)/.exec(path)?.[1] : undefined;
      const watched = path === '/watch' ? /^[\w-]{11}$/.exec(url.searchParams.get('v') ?? '')?.[0] : undefined;
      const id = named ?? short ?? watched;
      return id ? { platform: 'youtube', id, url: `https://www.youtube.com/watch?v=${id}` } : null;
    }
    default:
      return null;
  }
}

/** A TikTok post's page. TikTok reads the number only, and a photo post's data is on its `/video/` address. */
export function tiktokUrl(id: string, user = ''): string {
  return `https://www.tiktok.com/@${user || '_'}/video/${id}`;
}

export const linkKey = (link: SocialLink) => `${link.platform}:${link.id}`;

/** Every post named in `text`, in order and once each, however it is separated (or not: two links run together). */
export function findSocialLinks(text: string): FoundLinks {
  const links = new Map<string, SocialLink>();
  const unsupported = new Set<string>();
  for (const match of text.replace(/(?=https?:\/\/)/gi, ' ').matchAll(LINK)) {
    // Sentence punctuation after a link is not part of it.
    const raw = match[0].replace(/[.,;:!?)\]}]+$/, '');
    const link = parseSocialLink(raw);
    if (!link) unsupported.add(raw);
    else if (!links.has(linkKey(link))) links.set(linkKey(link), link);
  }
  return { links: [...links.values()], unsupported: [...unsupported] };
}
