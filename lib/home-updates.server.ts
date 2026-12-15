/**
 * Home's "What's new" card: the server half (prisma, catalog, cache). Shared shape and merge: ./home-updates.ts.
 *
 * One cached read for every visitor (it holds nothing per viewer): published release notes (the patch notes deploy.sh
 * writes once per merged pull request, scripts/gen-patch-notes.mjs, and the admin's), the games and apps those
 * commits added, the live sitewide announcement and the posts announced in the last weeks. Tagged, so an admin's
 * release-note write and an announcement save drop it at once (`invalidateHomeUpdates`); the deploy's own write lands
 * from a separate process and shows within the TTL.
 */
import { prisma } from '@/lib/prisma.server';
import { cached, invalidateTag } from '@/lib/cached.server';
import { publishedLogWhere } from '@/lib/blog/publication';
import { parseNoteBody } from '@/lib/developer/release-notes';
import { getCurrentAnnouncement } from '@/lib/sitewide-announcement.server';
import { orFallback } from '@/lib/errors/settle';
import {
  HOME_UPDATES_TAG,
  PATCH_NOTES_HREF,
  mergeUpdates,
  type HomeUpdate,
  type HomeUpdates,
} from '@/lib/home-updates';

const HOME_UPDATES_KEY = 'home-updates:v1';
/** A deploy's note, written by another process, shows within this. */
const HOME_UPDATES_TTL = 120_000;
const DAY_MS = 24 * 60 * 60 * 1000;
/** An announced post stays on the card this long after it was announced (the live one as long as it is live). */
const ANNOUNCED_WINDOW_DAYS = 45;

type NoteRow = {
  id: string;
  title: string;
  body: string;
  publishedAt: Date | null;
  catalogIds: string[];
};

/** A published release note as a card item: its bullets, or its first paragraph as the line. */
export function noteToUpdate(row: NoteRow): HomeUpdate | null {
  if (!row.publishedAt) return null;
  const parts = parseNoteBody(row.body);
  const bullets = parts.filter((p) => p.kind === 'li').map((p) => p.text);
  const para = parts.find((p) => p.kind === 'p')?.text ?? null;
  return {
    id: `note:${row.id}`,
    kind: 'patch',
    title: row.title,
    line: bullets.length ? null : para,
    bullets,
    date: row.publishedAt.toISOString(),
    href: PATCH_NOTES_HREF,
  };
}

type CatalogEntry = {
  id: string;
  title: string;
  description: string;
  href: string;
  iconPath?: string;
  hidden?: boolean;
  unlisted?: boolean;
};

/**
 * The games and apps the notes' commits added, as release items dated by the note. An id the catalog no longer has,
 * or a hidden or unlisted entry, is left out; an off-site href too (the card links inside the site).
 */
export function releasesFromNotes(
  rows: readonly NoteRow[],
  catalog: { games: readonly CatalogEntry[]; apps: readonly CatalogEntry[] },
  icon: (entry: CatalogEntry) => string | undefined = () => undefined,
): HomeUpdate[] {
  const out: HomeUpdate[] = [];
  for (const row of rows) {
    if (!row.publishedAt) continue;
    for (const id of row.catalogIds) {
      const game = catalog.games.find((g) => g.id === id);
      const entry = game ?? catalog.apps.find((a) => a.id === id);
      if (!entry || entry.hidden || entry.unlisted || !entry.href.startsWith('/')) continue;
      out.push({
        id: `release:${entry.id}`,
        kind: game ? 'game' : 'app',
        title: entry.title,
        line: entry.description,
        bullets: [],
        date: row.publishedAt.toISOString(),
        href: entry.href,
        iconPath: icon(entry),
      });
    }
  }
  return out;
}

async function loadHomeUpdates(): Promise<HomeUpdates> {
  const now = new Date();
  const noteSelect = { id: true, title: true, body: true, publishedAt: true, catalogIds: true } as const;
  const [notes, releaseNotes, live, announced, catalog, { catalogIconPath }, { iconVariantUrl }] = await Promise.all([
    prisma.releaseNote.findMany({
      where: { publishedAt: { not: null, lte: now } },
      orderBy: { publishedAt: 'desc' },
      take: 4,
      select: noteSelect,
    }),
    prisma.releaseNote.findMany({
      where: { publishedAt: { not: null, lte: now }, catalogIds: { isEmpty: false } },
      orderBy: { publishedAt: 'desc' },
      take: 4,
      select: noteSelect,
    }),
    orFallback(getCurrentAnnouncement, null, { source: 'home-updates:announcement' }),
    prisma.blogPost.findMany({
      where: {
        announcement: true,
        announcedAt: { gte: new Date(now.getTime() - ANNOUNCED_WINDOW_DAYS * DAY_MS) },
        ...publishedLogWhere(now),
      },
      orderBy: { announcedAt: 'desc' },
      take: 2,
      select: { id: true, slug: true, title: true, description: true, announcedAt: true },
    }),
    import('@/lib/catalog'),
    import('@/lib/catalog/icons'),
    import('@/lib/images/icon-variants.gen'),
  ]);

  const candidates: HomeUpdate[] = [];
  if (live) {
    candidates.push({
      id: `post:${live.id}`,
      kind: 'announcement',
      title: live.title,
      line: live.description || null,
      bullets: [],
      date: live.announcedAt,
      href: `/blog/${live.slug}`,
      live: true,
      until: live.expiresAt,
    });
  }
  for (const post of announced) {
    if (!post.announcedAt) continue;
    candidates.push({
      id: `post:${post.id}`,
      kind: 'announcement',
      title: post.title,
      line: post.description || null,
      bullets: [],
      date: post.announcedAt.toISOString(),
      href: `/blog/${post.slug}`,
    });
  }
  for (const row of notes) {
    const item = noteToUpdate(row);
    if (item) candidates.push(item);
  }
  candidates.push(
    ...releasesFromNotes(releaseNotes, catalog, (entry) => {
      const path = catalogIconPath(entry);
      return path ? iconVariantUrl(path, 160) : undefined;
    }),
  );
  return { items: mergeUpdates(candidates, { now: now.getTime() }) };
}

/** The card's items (cached two minutes, the same for every visitor). */
export async function getHomeUpdates(): Promise<HomeUpdates> {
  const value = await cached<HomeUpdates>(HOME_UPDATES_KEY, HOME_UPDATES_TTL, loadHomeUpdates, {
    tags: [HOME_UPDATES_TAG],
  });
  // The cache can outlive a live announcement's end by up to the TTL: drop it on the way out.
  return { items: mergeUpdates(value.items) };
}

/** Drop the card's cache here and in every process: after a release note or an announcement changes. */
export async function invalidateHomeUpdates(): Promise<void> {
  await invalidateTag(HOME_UPDATES_TAG);
}
