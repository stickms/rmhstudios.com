/**
 * A link card's title without the site's name repeated around it. Pages often title themselves "Site · Headline ·
 * Site" or "Headline | Site"; the card already names the host above the title, so the name is dropped from either end
 * when it matches the site name or the host's own name ("github" for github.com). A title that is nothing but the
 * name is kept as it is. Client-safe.
 */
const SEPARATED = /(\s+[·|\-–—:]\s+)/;

function bareHost(host: string): string {
  const parts = host.toLowerCase().replace(/^www\./, '').split('.');
  return parts.length > 1 ? parts[parts.length - 2]! : parts[0]!;
}

export function tidyLinkTitle(title: string, siteName: string | null | undefined, host: string | null | undefined): string {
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
