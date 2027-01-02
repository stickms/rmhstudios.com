/**
 * What the Vite build makes for the sites only Rust draws (`roots.ts`): the stylesheets each page links, in order, and the
 * faces it preloads, by `Page::route`. A site's own entry holds for every page under it. `vite.config.ts` has them
 * built, and `scripts/web-rs/bridge.ts` tells the Rust server their names.
 */
export const RUST_ONLY_SHEETS: Record<string, { sheets?: string[]; fonts?: string[] }> = {
  '/rmh-pmc': {
    sheets: ['app/fonts/rmh-pmc.css', 'components/rmh-pmc/rmh-pmc.css'],
    fonts: ['app/fonts/vendor/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2'],
  },
  '/rmh-pmc/capabilities/$id': {},
  '/rmh-pmc/capabilities/': {},
  '/rmh-pmc/careers': {},
  '/rmh-pmc/command': {},
  '/rmh-pmc/contact': {},
  '/rmh-pmc/': {},
  '/rmh-pmc/newsroom/$slug': {},
  '/rmh-pmc/operations': {},
  '/rmh-capital': {
    sheets: ['app/fonts/rmh-capital.css', 'components/rmh-capital/rmh-capital.css'],
    fonts: ['app/fonts/vendor/@fontsource-variable/mona-sans/files/mona-sans-latin-wdth-normal.woff2'],
  },
  '/rmh-capital/businesses/$id': {},
  '/rmh-capital/businesses/': {},
  '/rmh-capital/careers': {},
  '/rmh-capital/careers_/apply/$track': {},
  '/rmh-capital/contact': {},
  '/rmh-capital/deals/$id': {},
  '/rmh-capital/deals/': {},
  '/rmh-capital/firm': {},
  '/rmh-capital/history': {},
  '/rmh-capital/': {},
  '/rmh-capital/insights/$slug': {},
  '/rmh-capital/insights/': {},
  '/rmh-capital/platform': {},
  '/rmh-capital/team': {},
  '/rmh-datacenter': {
    sheets: [
      'app/fonts/dc-chrome.css',
      'app/fonts/dc-display.css',
      'app/fonts/dc-text.css',
      'components/rmh-datacenter/theme.css',
    ],
    fonts: [
      'app/fonts/vendor/@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2',
      'app/fonts/vendor/@fontsource-variable/anybody/files/anybody-latin-wdth-normal.woff2',
      'app/fonts/vendor/@fontsource/atkinson-hyperlegible/files/atkinson-hyperlegible-latin-400-normal.woff2',
    ],
  },
  '/rmh-datacenter/contact': {
    sheets: ['components/rmh-datacenter/pages/contact.css'],
  },
  '/rmh-datacenter/cooling': {
    sheets: ['components/rmh-datacenter/pages/cooling.css'],
  },
  '/rmh-datacenter/facilities/$campus': {
    sheets: ['components/rmh-datacenter/pages/campus.css'],
  },
  '/rmh-datacenter/facilities/': {
    sheets: ['components/rmh-datacenter/pages/facilities.css'],
  },
  '/rmh-datacenter/': {
    sheets: ['components/rmh-datacenter/pages/index.css'],
  },
  '/rmh-datacenter/network': {
    sheets: ['components/rmh-datacenter/pages/network.css'],
  },
  '/rmh-datacenter/platform': {
    sheets: ['components/rmh-datacenter/pages/platform.css'],
  },
  '/rmh-datacenter/power': {
    sheets: ['components/rmh-datacenter/pages/power.css'],
  },
  '/rmh-datacenter/sla': {
    sheets: ['components/rmh-datacenter/pages/sla.css'],
  },
  '/rmh-datacenter/sustainability': {
    sheets: ['components/rmh-datacenter/pages/sustainability.css'],
  },
  '/rmh-datacenter/tour': {
    sheets: ['components/rmh-datacenter/pages/tour.css'],
  },
};
