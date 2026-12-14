/**
 * A link card's title without the site's name repeated around it. Pages often title themselves "Site · Headline ·
 * Site" or "Headline | Site"; the card already names the host above the title, so the name is dropped from either end
 * when it matches the site name or the host's own name ("github" for github.com). A title that is nothing but the
 * name is kept as it is. Client-safe.
 */
const SEPARATED = /(\s+[·|\-–—:]\s+)/;

function bareHost(host: string): string {
  const parts = host
    .toLowerCase()
    .replace(/^www\./, '')
    .split('.');
  return parts.length > 1 ? parts[parts.length - 2]! : parts[0]!;
}

export function tidyLinkTitle(
  title: string,
  siteName: string | null | undefined,
  host: string | null | undefined,
): string {
  const names = new Set(
    [siteName, host ? bareHost(host) : null]
      .filter((n): n is string => !!n && n.trim().length > 0)
      .map((n) => n.trim().toLowerCase()),
  );
  // [part, separator, part, separator, part]
  let tokens = title.split(SEPARATED);
  if (names.size === 0 || tokens.length < 3) return title;
  const isName = (p: string | undefined) => !!p && names.has(p.trim().toLowerCase());
  while (tokens.length >= 3 && isName(tokens[tokens.length - 1])) tokens = tokens.slice(0, -2);
  while (tokens.length >= 3 && isName(tokens[0])) tokens = tokens.slice(2);
  return tokens.join('').trim();
}

/**
 * A readable title for a link whose page could not be read (a refusal, a script shell, a wall): the last part of its
 * path, unslugged ("/news/nothing-ear-review-0ic54tl" → "Nothing ear review"). A trailing id-like token (letters and
 * digits mixed, six or more) is dropped, and so is a file extension. `null` when the path says nothing (the site's
 * front page), so the card shows only the host. Client-safe.
 */
export function titleFromUrl(raw: string): string | null {
  let path: string;
  try {
    path = new URL(raw).pathname;
  } catch {
    return null;
  }
  const segment = path.split('/').filter(Boolean).pop();
  if (!segment) return null;
  let text: string;
  try {
    text = decodeURIComponent(segment);
  } catch {
    text = segment;
  }
  const words = text
    .replace(/\.[a-z0-9]{2,5}$/i, '')
    .split(/[-_+\s]+/)
    .filter(Boolean);
  const last = words[words.length - 1];
  if (words.length > 1 && last && last.length >= 6 && /\d/.test(last) && /[a-z]/i.test(last)) words.pop();
  if (words.length === 0) return null;
  // A lone opaque id ("dQw4w9WgXcQ", "1234567") says nothing either.
  if (words.length === 1 && /\d/.test(words[0]!) && !/^\d{4}$/.test(words[0]!)) return null;
  const joined = words.join(' ');
  return joined.charAt(0).toUpperCase() + joined.slice(1);
}
