/**
 * The identity registry of the two hubs: one entry per destination, in the order each hub lists them.
 *
 * Nothing colour-related lives here: a destination's ground, ink and accent are the scoped group
 * `[data-chip='<chip>']` in `app/styles/hub-chips.css` (copied from that site's own palette;
 * `components/hubs/__tests__/hubs.test.tsx` reads that file and fails a chip under 4.5:1), and its wordmark is an
 * outline in `wordmarks/outlines.gen.ts`. `chip` is the only key between them.
 *
 * Brand names are not translated: they are the names on the wordmarks. Everything else on the pages is `t()`.
 * Keep in step with `lib/verticals.ts`, which lists the same destinations for the sitemap and the menus (a test compares).
 */

export const VENTURE_TABS = [
  'rmh-capital',
  'rmh-datacenter',
  'rmh-pmc',
  'rmh-research',
  'adaptive-intelligence',
  'deeplink',
  'elections',
] as const;
export type VentureTab = (typeof VENTURE_TABS)[number];

export const SERVICE_TABS = ['homes', 'rmhladder', 'rideshare', 'restaurant', 'cars', 'fashion'] as const;
export type ServiceTab = (typeof SERVICE_TABS)[number];
export type ServiceId = ServiceTab | 'medschools' | 'rmexchange';

export type ChipId =
  | 'capital'
  | 'adaptive'
  | 'datacenter'
  | 'deeplink'
  | 'pmc'
  | 'elections'
  | 'research'
  | 'homes'
  | 'ladder'
  | 'rideshare'
  | 'rebar'
  | 'med'
  | 'cars'
  | 'fashion'
  | 'exchange';

export interface VentureEntry {
  /** The `?tab=` value, and the fragment the folder answers to. */
  id: VentureTab;
  chip: ChipId;
  href: string;
  /** The wordmark's text. */
  name: string;
}

/**
 * The drawer's order is the alternation rule (a light folder beside a dark one, so neighbours never merge), not a
 * ranking: Capital (paper), Datacenter (graphite), Adaptive (chart paper), Deeplink (lapis), Research (offprint),
 * PMC (black), Elections (newsprint).
 */
export const VENTURES: readonly VentureEntry[] = [
  { id: 'rmh-capital', chip: 'capital', href: '/rmh-capital', name: 'RMH Capital' },
  { id: 'rmh-datacenter', chip: 'datacenter', href: '/rmh-datacenter', name: 'RMH Datacenter' },
  { id: 'adaptive-intelligence', chip: 'adaptive', href: '/adaptive-intelligence', name: 'Adaptive Intelligence' },
  { id: 'deeplink', chip: 'deeplink', href: '/deeplink', name: 'RMH Deeplink' },
  { id: 'rmh-research', chip: 'research', href: '/rmh-research', name: 'RMH Research' },
  { id: 'rmh-pmc', chip: 'pmc', href: '/rmh-pmc', name: 'RMH PMC' },
  { id: 'elections', chip: 'elections', href: '/elections', name: 'RMH Elections' },
];

export interface ServiceEntry {
  /** The `?tab=` value (`medschools` and `rmexchange` have none), and the fragment the entry answers to. */
  id: ServiceId;
  chip: ChipId;
  href: string;
  name: string;
}

export const SERVICES: readonly ServiceEntry[] = [
  { id: 'homes', chip: 'homes', href: '/homes', name: 'RMHHomes' },
  { id: 'rmhladder', chip: 'ladder', href: '/rmhladder', name: 'RMHLadder' },
  { id: 'rideshare', chip: 'rideshare', href: '/rmh-cars/rideshare', name: 'RMH Rideshare' },
  { id: 'restaurant', chip: 'rebar', href: '/rebar-rutabaga', name: 'Rebar & Rutabaga' },
  { id: 'medschools', chip: 'med', href: '/med', name: 'RMH Med Schools' },
  { id: 'cars', chip: 'cars', href: '/rmh-cars', name: 'RMH Cars' },
  { id: 'fashion', chip: 'fashion', href: '/rmh-fashion', name: 'RMH Fashion' },
  // The play-money exchange (owner, 2026-12-15: "keep it in services"; it left the sidebar and the globe that day).
  // Last: it is the one listing in play money, and its dark folder follows Fashion's light one.
  { id: 'rmexchange', chip: 'exchange', href: '/rmexchange', name: 'RMexcHange' },
];

/**
 * The family each wordmark is drawn in, named in the chip's swatch strip. A brand fact, not translated. Where a wordmark
 * mixes two faces, the name's face is the one named.
 */
export const CHIP_FACE: Record<ChipId, string> = {
  capital: 'Mona Sans',
  adaptive: 'Fraunces',
  datacenter: 'IBM Plex Mono',
  deeplink: 'IM Fell English',
  pmc: 'Archivo',
  elections: 'Libre Franklin',
  research: 'Playfair Display',
  homes: 'Familjen Grotesk',
  ladder: 'IBM Plex Sans Condensed',
  rideshare: 'DM Mono',
  rebar: 'Bagel Fat One',
  med: 'DM Sans',
  cars: 'Marcellus SC',
  fashion: 'Instrument Serif',
  exchange: 'DM Sans',
};
