/**
 * RMH Capital's checked-in id lists, which the sitemap reads: the addresses under `/rmh-capital/businesses/`, `/deals/`,
 * `/insights/` and `/careers/apply/` that `web-rs/crates/pages/company/src/brand_capital/` draws.
 */

export const BUSINESS_IDS = [
  'investment-banking',
  'markets',
  'corporate-banking',
  'venture-capital',
  'management-consulting',
  'private-equity',
] as const;

export const DEAL_IDS = ['rmh-pmc', 'rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota'] as const;

/** The two application pages under Careers (`/careers/apply/$track`), one per door. */
export const APPLY_TRACKS = ['students', 'experienced'] as const;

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
