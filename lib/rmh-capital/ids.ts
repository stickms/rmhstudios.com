/**
 * RMH Capital's checked-in id lists: the allow-lists for its three `$param`
 * routes (`/rmh-capital/businesses/$id`, `/deals/$id`, `/insights/$slug`) and
 * the lists the sitemap reads. The words live with the UI in
 * `components/rmh-capital/content/*`; the English head copy in `./meta.ts`,
 * which the routes import lazily so none of it lands in the entry bundle.
 *
 * Keep this file tiny: the routes' `beforeLoad` imports it statically.
 */

export const BUSINESS_IDS = [
  'investment-banking',
  'markets',
  'corporate-banking',
  'venture-capital',
  'management-consulting',
  'private-equity',
] as const;
export type BusinessId = (typeof BUSINESS_IDS)[number];

export const DEAL_IDS = ['rmh-pmc', 'rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota'] as const;
export type DealId = (typeof DEAL_IDS)[number];

/** The two application pages under Careers (`/careers/apply/$track`), one per door. */
export const APPLY_TRACKS = ['students', 'experienced'] as const;
export type ApplyTrack = (typeof APPLY_TRACKS)[number];

export const INSIGHT_SLUGS = [
  'letter-to-partners-2026',
  'letter-to-partners-2025',
  'capital-cycle-2026',
  'founder-led-targets',
  'single-client-view',
  'integrated-platform',
  'mid-market-liquidity',
  'accelerator-to-ipo',
  'affordable-housing-cycle',
  'volcker-basel-nimble',
  'real-time-risk',
  'equity-window',
  'relationship-not-transaction',
  'patience-premium',
  'founders-first-call',
] as const;
export type InsightSlug = (typeof INSIGHT_SLUGS)[number];

function oneOf<T extends string>(list: readonly T[], value: string): value is T {
  return (list as readonly string[]).includes(value);
}

export const isBusinessId = (v: string): v is BusinessId => oneOf(BUSINESS_IDS, v);
export const isDealId = (v: string): v is DealId => oneOf(DEAL_IDS, v);
export const isApplyTrack = (v: string): v is ApplyTrack => oneOf(APPLY_TRACKS, v);
export const isInsightSlug = (v: string): v is InsightSlug => oneOf(INSIGHT_SLUGS, v);
