/**
 * Who is looking at the page, and what they chose, resolved from their session on the server: for the root route
 * (app/routes/__root.tsx) and for the pages Rust draws (GET /api/viewer).
 */
import { accountAppearanceSeed, type AppearanceSeed } from '@/lib/appearance/account-seed';
import { appearanceSyncOff } from '@/lib/appearance/fonts';
import type { AccountFontsRow } from '@/lib/appearance/fonts-request';
import { appearanceSeedKey } from '@/lib/appearance/seed-cache.server';
import { cachedNullable } from '@/lib/cached.server';
import { db } from '@/lib/db.server';
import { orFallback, withTimeout } from '@/lib/errors/settle';
import { loadLayoutSeed, type LayoutSeed } from '@/lib/preferences/layout-seed.server';

const APPEARANCE_SEED_TIMEOUT_MS = 400;

/** The session's user as Better Auth types it. The rest of the fields come from `customSession` (lib/auth.ts). */
interface SessionUser {
  id: string;
  name?: string | null;
  email?: string | null;
  image?: string | null;
}

export interface Viewer {
  user: {
    id: string;
    name: string | null;
    email: string | null;
    image: string | null;
    handle: string | null;
    username: string | null;
    isAdmin: boolean;
    isVerified: boolean;
    tier: string | null;
  } | null;
  resolved: boolean;
  appearanceSeed: AppearanceSeed | null;
  accountFonts: AccountFontsRow | null;
  layoutSeed: LayoutSeed | null;
}

/** Throws when the database does. */
export async function loadViewer(u: SessionUser | null | undefined, cookieHeader: string | null): Promise<Viewer> {
  // `resolved: true` = we asked and got an answer, whatever it was.
  if (!u) return { user: null, resolved: true, appearanceSeed: null, accountFonts: null, layoutSeed: null };
  // Appearance sync is per device (owner, 2026-11-23): with it off, this device neither takes the account's theme
  // nor its fonts, so neither the seed nor the account's font columns reach the page.
  const syncOff = appearanceSyncOff(cookieHeader);
  // The account's saved appearance, merged with the account-sync's own rules
  // and expressed as the localStorage writes the theme step reads — see
  // lib/appearance/account-seed.ts. One indexed lookup on a session we have
  // already resolved; a failure here degrades to the idle sync rather than
  // taking the user lookup down with it.
  // perf: this ran an uncached query on every signed-in render. Cache the row
  // for 5 min (invalidated by the appearance PUT in
  // lib/preferences/api/preferences.appearance.server.ts, so a save is never stale), and
  // give it its OWN short timeout: a slow query drops only the seed, never the
  // user (the loader keeps running and still warms the cache). The loader
  // throws on DB failure so an error is not cached as "no row".
  // The member's sidebar arrangement and Toolbox pins, so the sidebar is drawn as they left it on the first paint
  // (lib/preferences/layout-seed.server.ts). Same rules as the appearance row: cached, invalidated by its PUT, and
  // a slow lookup only drops the seed (the client then applies the saved layout after load, as before).
  const layoutSeedLookup = withTimeout(
    orFallback(loadLayoutSeed(u.id), null, { source: 'root:layout-seed' }),
    APPEARANCE_SEED_TIMEOUT_MS,
    null as LayoutSeed | null,
  );
  const appearanceRow = await withTimeout(
    orFallback(
      cachedNullable(appearanceSeedKey(u.id), 300_000, () =>
        db.appearancePreference.findUnique({
          where: { userId: u.id },
          select: {
            style: true,
            fontScale: true,
            density: true,
            readableFont: true,
            colorVision: true,
            jellyMotion: true,
            fontMain: true,
            fontReading: true,
            fontMono: true,
          },
        }),
      ),
      null,
      { source: 'root:appearance-seed' },
    ),
    APPEARANCE_SEED_TIMEOUT_MS,
    null,
  );
  const layoutSeed = await layoutSeedLookup;
  return {
    layoutSeed,
    appearanceSeed: appearanceRow && !syncOff ? accountAppearanceSeed(appearanceRow) : null,
    accountFonts: (appearanceRow && !syncOff
      ? { fontMain: appearanceRow.fontMain, fontReading: appearanceRow.fontReading, fontMono: appearanceRow.fontMono }
      : null) as AccountFontsRow | null,
    user: {
      id: u.id,
      name: u.name ?? null,
      email: u.email ?? null,
      image: u.image ?? null,
      handle: (u as { handle?: string | null }).handle ?? null,
      username: (u as { username?: string | null }).username ?? null,
      isAdmin: (u as { isAdmin?: boolean }).isAdmin ?? false,
      isVerified: (u as { isVerified?: boolean }).isVerified ?? false,
      // Entitlement, resolved server-side by the `customSession` plugin. It
      // is here so the FIRST client render already knows what this account
      // paid for, which matters most for what a membership switches OFF:
      // `hooks/useAdsEnabled` treats a signed-in user with no tier as unknown
      // and shows no ad, so without this field a member's every hard load
      // either flashed an ad (before) or held one back from a free account
      // until the client session landed (after). Persisted alongside the rest
      // of the snapshot by `components/Providers`.
      tier: (u as { tier?: string | null }).tier ?? null,
    },
    resolved: true,
  };
}
