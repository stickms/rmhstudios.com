/**
 * Home's "What's new" card: the shared (client + server) shape and the pure merge. Server half:
 * ./home-updates.server.ts. The card: components/home/HomeUpdates.tsx.
 *
 * Owner, 2026-12-15: "dont have a 'game-release' hero instead we'll add a new announcements-type card for that (make
 * sure it auto updates with website changes and patch notes, game/app releases, etc". Every source writes itself:
 *
 *   patch       published release notes, most of them written by deploy.sh once per merged pull request
 *               (scripts/gen-patch-notes.mjs), the rest by an admin
 *   game, app   the catalog entries a deployed commit added (the note's `catalogIds`)
 *   announcement the live sitewide announcement (the "What's new" popup's post), and posts announced in the last weeks
 *
 * Isomorphic: no prisma, no zod (the home route's client chunk imports the types).
 */

export type HomeUpdateKind = 'patch' | 'game' | 'app' | 'announcement';

export interface HomeUpdate {
  /** Stable across loads: `note:<id>`, `release:<catalog id>`, `post:<id>`. */
  id: string;
  kind: HomeUpdateKind;
  title: string;
  /** One line under the title, when there are no bullets. */
  line: string | null;
  /** A patch note's bullets; only the newest patch note keeps them (at most MAX_BULLETS). */
  bullets: string[];
  /** ISO timestamp the item is dated by. */
  date: string;
  /** Same-origin path. */
  href: string;
  /** The live sitewide announcement: pinned first. */
  live?: boolean;
  /** ISO timestamp after which a live announcement is gone. */
  until?: string;
  /** A release's icon (a small square picture), when the catalog has one. */
  iconPath?: string;
}

export interface HomeUpdates {
  items: HomeUpdate[];
}

/** Cache tag: release-note writes and announcement saves invalidate it (lib/home-updates.server.ts). */
export const HOME_UPDATES_TAG = 'home-updates';
/** The card shows this many items at most. */
export const HOME_UPDATES_LIMIT = 4;
/** Patch notes are frequent (one per deploy): at most this many, so releases and announcements keep a place. */
export const MAX_PATCH_ITEMS = 2;
export const MAX_BULLETS = 3;
/** Where every patch note is listed in full. */
export const PATCH_NOTES_HREF = '/site-history#changes';

/**
 * The card's items: a live announcement first, then everything else newest first, at most MAX_PATCH_ITEMS patch notes,
 * no id twice, `limit` in all. Only the first patch note keeps its bullets (three at most; a later one shows its first
 * bullet as its line), so the card's height stays close to constant from one deploy to the next. Expired live
 * announcements are dropped (`now`).
 */
export function mergeUpdates(
  candidates: readonly HomeUpdate[],
  { limit = HOME_UPDATES_LIMIT, now = Date.now() }: { limit?: number; now?: number } = {},
): HomeUpdate[] {
  const seen = new Set<string>();
  // Live items first, so the live copy of an announced post wins over its plain one.
  const ordered = [...candidates.filter((c) => c.live), ...candidates.filter((c) => !c.live)];
  const usable = ordered.filter((item) => {
    if (seen.has(item.id)) return false;
    seen.add(item.id);
    if (item.until && Date.parse(item.until) <= now) return false;
    return Number.isFinite(Date.parse(item.date));
  });
  const live = usable.filter((i) => i.live).slice(0, 1);
  const rest = usable.filter((i) => !i.live).sort((a, b) => Date.parse(b.date) - Date.parse(a.date));
  const out: HomeUpdate[] = [...live];
  let patches = 0;
  for (const item of rest) {
    if (out.length >= limit) break;
    if (item.kind === 'patch') {
      if (patches >= MAX_PATCH_ITEMS) continue;
      out.push(
        patches === 0
          ? { ...item, bullets: item.bullets.slice(0, MAX_BULLETS) }
          : { ...item, bullets: [], line: item.line ?? item.bullets[0] ?? null },
      );
      patches++;
      continue;
    }
    out.push({ ...item, bullets: [] });
  }
  return out.slice(0, limit);
}
