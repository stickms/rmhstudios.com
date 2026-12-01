/** Take a URL apart, edit its query string as rows, and put it back together. */

export interface UrlParts {
  href: string;
  protocol: string;
  username: string;
  password: string;
  hostname: string;
  port: string;
  pathname: string;
  hash: string;
  origin: string;
}

export interface QueryParam {
  key: string;
  value: string;
}

export type UrlParse = { ok: true; parts: UrlParts; params: QueryParam[] } | { ok: false };

/** Parse a URL; text with no scheme (`example.com/a?b=1`) is read as https. */
export function parseUrl(input: string): UrlParse {
  const text = input.trim();
  if (!text) return { ok: false };
  const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(text) && !/^[^/]*:\d+(\/|$)/.test(text) ? text : `https://${text}`;
  try {
    const url = new URL(withScheme);
    return {
      ok: true,
      parts: {
        href: url.href,
        protocol: url.protocol,
        username: decodeURIComponent(url.username),
        password: decodeURIComponent(url.password),
        hostname: url.hostname,
        port: url.port,
        pathname: url.pathname,
        hash: url.hash,
        origin: url.origin === 'null' ? '' : url.origin,
      },
      params: [...url.searchParams].map(([key, value]) => ({ key, value })),
    };
  } catch {
    return { ok: false };
  }
}

/** The URL with its query replaced by `params` (empty list removes the `?`). */
export function withParams(href: string, params: readonly QueryParam[]): string {
  const url = new URL(href);
  url.search = '';
  for (const { key, value } of params) if (key !== '' || value !== '') url.searchParams.append(key, value);
  return url.href;
}
