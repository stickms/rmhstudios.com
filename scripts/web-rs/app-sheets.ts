/**
 * The stylesheets of the pages that are drawn outside the site's frame (web-rs/crates/{ladder,homes,cars}), in the order
 * React links them. Each entry is a built sheet's name and a string only that one of its namesakes holds. A page's
 * `route` names its entry here.
 */
export type Sheet = [name: string, holds: string];

const TIER: Sheet = ['app-tier', ''];
const SHARED: Sheet = ['index', '.vibe-app{'];

export const HOMES_SHEETS: Sheet[] = [TIER, ['homes', '@font-face'], ['homes', '.hm-root']];
export const LADDER_SHEETS: Sheet[] = [
  TIER,
  ['rmhladder', '@font-face'],
  ['rmhladder', '.lx-root'],
];
export const CARS_SHEETS: Sheet[] = [
  TIER,
  ['rmh-cars', '@font-face'],
  ['venture-fx', ''],
  ['rmh-cars', '.rmhc-root'],
];

export const APP_SHEETS: Record<string, Sheet[]> = {
  '/strategies': [TIER, SHARED],
  // Each page: the layout's sheets, its own, then what is shared.
  '/homes/': [...HOMES_SHEETS, ['index', '.ix{'], SHARED, ['anchored-menu', ''], ['maplibre', '']],
  '/homes/listing': [
    ...HOMES_SHEETS,
    ['listing', '.hm-p-listing'],
    ['index', '.ix{'],
    SHARED,
    ['maplibre', ''],
  ],
  '/homes/submit': [...HOMES_SHEETS, ['submit', '.sg{'], SHARED, ['anchored-menu', '']],
  '/homes/manage': [...HOMES_SHEETS, ['manage', '.hm-p-manage'], SHARED],
  '/homes/rent-split': [...HOMES_SHEETS, ['rent-split', ''], SHARED],
  '/homes/compare': [...HOMES_SHEETS, ['compare', '.cs-'], SHARED, ['anchored-menu', '']],
  '/rmhladder/pipeline': [...LADDER_SHEETS, ['rack', '.lxp-rack'], SHARED],
  '/rmhladder/offers': [...LADDER_SHEETS, ['posters', '.lxp-offers'], SHARED],
  '/rmhladder/insights': [...LADDER_SHEETS, SHARED],
  '/rmhladder/referrals': [...LADDER_SHEETS, ['holes', '.lxp-holes'], SHARED],
  // Also alerts, resume, companies, health and review: none has a sheet of its own.
  '/rmhladder/settings': [...LADDER_SHEETS, SHARED],
  '/rmhladder/': [...LADDER_SHEETS, ['index', '.lxp-board'], SHARED],
  '/rmh-cars/ride': [...CARS_SHEETS, ['ride', ''], SHARED, ['anchored-menu', ''], ['maplibre', '']],
  '/rmh-cars/drive': [...CARS_SHEETS, ['ride', ''], ['drive', ''], SHARED, ['maplibre', '']],
  '/rmhladder/how-it-works': [...LADDER_SHEETS, ['how', '.lxp-report'], SHARED],
  '/rmhladder/rungs': [...LADDER_SHEETS, ['rungs', '.lxp-topo'], SHARED],
  '/rmhladder/faq': [...LADDER_SHEETS, ['faq', '.lxp-exam'], SHARED],
  '/rmhladder/jobs': [...LADDER_SHEETS, ['ledger', '.lxp-ledger'], SHARED],
  '/rmhladder/jobs/:jobId': [...LADDER_SHEETS, ['document', '.lxp-doc'], SHARED],
  '/rmhcode': [TIER, SHARED],
  '/rmhcode/auth': [TIER, SHARED],
  '/replays/:id': [TIER, SHARED],
  '/embed/replay/:id': [TIER, SHARED],
  '/embed/post/:id': [['site-tier', ''], SHARED],
  '/ref/:code': [['site-tier', ''], SHARED],
  // Pages of their own look (web-rs/crates/odds).
  '/design': [TIER, SHARED],
  '/black-lives-matter': [TIER, SHARED, ['security', '']],
  '/sohumbum': [TIER, ['sohumbum', ''], SHARED],
  '/sohumtracker': [TIER, ['sohumtracker', ''], SHARED],
};
