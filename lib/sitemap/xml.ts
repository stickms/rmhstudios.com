/**
 * The sitemap XML, and the names of its chunks.
 */
import type { SitemapEntry } from './routes';

/**
 * Hard ceiling from the sitemap protocol: 50,000 URLs (and 50MB uncompressed)
 * per file. We chunk at 40,000 so a section can grow ~25% between deploys
 * without a chunk silently overflowing and invalidating the whole file.
 */
export const SITEMAP_CHUNK_SIZE = 40_000;

// ──────────────────────────── XML rendering ────────────────────────────

function xmlEscape(value: string): string {
  return value.replace(
    /[<>&'"]/g,
    (c) =>
      ({
        '<': '&lt;',
        '>': '&gt;',
        '&': '&amp;',
        "'": '&apos;',
        '"': '&quot;',
      })[c]!,
  );
}

function isoDate(value: Date | string): string {
  return value instanceof Date ? value.toISOString() : value;
}

export const URLSET_OPEN =
  '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n';
export const URLSET_CLOSE = '\n</urlset>\n';

/** One `<url>` element. Shared by the string and the streaming renderer so they cannot drift. */
export function renderUrlEntry(entry: SitemapEntry, origin: string): string {
  const parts = [`    <loc>${xmlEscape(origin + entry.loc)}</loc>`];
  if (entry.lastmod) parts.push(`    <lastmod>${isoDate(entry.lastmod)}</lastmod>`);
  if (entry.changefreq) parts.push(`    <changefreq>${entry.changefreq}</changefreq>`);
  if (entry.priority !== undefined) {
    parts.push(`    <priority>${entry.priority.toFixed(1)}</priority>`);
  }
  for (const { hreflang, href } of entry.alternates ?? []) {
    parts.push(`    <xhtml:link rel="alternate" hreflang="${hreflang}" href="${xmlEscape(href)}"/>`);
  }
  return `  <url>\n${parts.join('\n')}\n  </url>`;
}

/** Render a `<urlset>`. `origin` is the absolute site root, no trailing slash. */
export function renderUrlset(entries: SitemapEntry[], origin: string): string {
  return URLSET_OPEN + entries.map((e) => renderUrlEntry(e, origin)).join('\n') + URLSET_CLOSE;
}

/** Render a `<sitemapindex>` pointing at child sitemaps. */
export function renderSitemapIndex(paths: string[], origin: string, lastmod: Date): string {
  const body = paths
    .map(
      (p) =>
        `  <sitemap>\n    <loc>${xmlEscape(origin + p)}</loc>\n    <lastmod>${lastmod.toISOString()}</lastmod>\n  </sitemap>`,
    )
    .join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${body}\n</sitemapindex>\n`;
}

/** `/sitemaps/users-2.xml` → `{ section: 'users', chunk: 2 }`. */
export function parseChunkName(name: string): {
  section: string;
  chunk: number;
} | null {
  const match = /^([a-z]+)(?:-(\d+))?\.xml$/.exec(name);
  if (!match) return null;
  const chunk = match[2] ? Number(match[2]) : 1;
  if (!Number.isInteger(chunk) || chunk < 1 || chunk > 1000) return null;
  return {
    section: match[1],
    chunk,
  };
}

/** The inverse: `('users', 2)` → `/sitemaps/users-2.xml`. */
export function chunkPath(section: string, chunk: number): string {
  return `/sitemaps/${section}${chunk > 1 ? `-${chunk}` : ''}.xml`;
}
