/**
 * Contracts for /api/themes (redesign audit C1, batch 3). Client-safe: request
 * types come from the zod schemas by `import type`. Failures carry the
 * server's `{ error }` code (`MEMBERS_ONLY`, `INSUFFICIENT_COINS`, …) as the
 * `HttpError` message.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { createThemeBody, publishThemeBody, shopQuery, updateThemeBody } from '@/lib/themes/themes-schema';
import type { AppliedUserTheme, UserThemeView } from '@/lib/themes/tokens';

export const listMyThemesApi = endpoint<{
  res: {
    themes: UserThemeView[];
  };
}>()({
  method: 'GET',
  path: '/api/themes',
});

/** The themes the account owns, for the theme picker of the Rust-drawn settings pages (`fetchOwnedThemes`). */
export const ownedThemesApi = endpoint<{
  res: {
    themes: UserThemeView[];
  };
}>()({
  method: 'GET',
  path: '/api/themes/owned',
});

/** One theme (a draft only for its author). 404 when unknown or not visible. */
export const getThemeApi = endpoint<{
  params: {
    id: string;
  };
  res: UserThemeView;
}>()({
  method: 'GET',
  path: '/api/themes/$id',
});

/** Creates a draft. */
export const createThemeApi = endpoint<{
  body: z.infer<typeof createThemeBody>;
  res: {
    id: string;
  };
}>()({
  method: 'POST',
  path: '/api/themes',
});

export const updateThemeApi = endpoint<{
  body: z.infer<typeof updateThemeBody>;
  res: {
    ok: true;
  };
}>()({
  method: 'PUT',
  path: '/api/themes/$id',
});

/** Published community themes. */
export const themeShopApi = endpoint<{
  query: z.infer<typeof shopQuery>;
  res: {
    themes: UserThemeView[];
  };
}>()({
  method: 'GET',
  path: '/api/themes/shop',
});

/**
 * Buy a published theme with coins. `expectedPrice` is the price the buyer was shown; a different current price
 * charges nothing and answers 409 with `code: 'PRICE_CHANGED'` and the current `price`.
 */
export const buyThemeApi = endpoint<{
  body: {
    expectedPrice: number;
  };
  res: {
    ok: true;
    balance: number;
  };
}>()({
  method: 'POST',
  path: '/api/themes/$id/buy',
});

/** Runs the contrast gate, then lists the theme. */
export const publishThemeApi = endpoint<{
  body: z.infer<typeof publishThemeBody>;
  res: {
    ok: true;
  };
}>()({
  method: 'POST',
  path: '/api/themes/$id/publish',
});

/**
 * A theme as a device caches it. The Rust-drawn pages ask for it when their cache was derived by an older
 * `themeCssVars`; the React app derives it itself (`refresh-applied.ts`).
 */
export const appliedThemeApi = endpoint<{
  params: {
    id: string;
  };
  res: AppliedUserTheme;
}>()({
  method: 'GET',
  path: '/api/themes/$id/applied',
});
