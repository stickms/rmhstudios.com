import type { ChipId } from './identities';

/**
 * The hub menu's data: for each destination, its site root and its main pages, in the order the menu lists them. The
 * labels are `t()` calls in HubMenu.tsx under the key `hub-menu-<chip>-<id>` (spelled out there, because the extractor
 * cannot see a computed key). The first page is the one the second picture card links to.
 */
export interface MenuPage {
  id: string;
  href: string;
}

export interface MenuDestination {
  /** The destination's site root: every page lives under it. */
  root: string;
  pages: readonly MenuPage[];
}

const pages = (root: string, list: ReadonlyArray<readonly [id: string, path: string]>): MenuDestination => ({
  root,
  pages: list.map(([id, path]) => ({ id, href: path })),
});

export const MENU_DESTINATIONS: Readonly<Record<ChipId, MenuDestination>> = {
  capital: pages('/rmh-capital', [
    ['businesses', '/rmh-capital/businesses'],
    ['deals', '/rmh-capital/deals'],
    ['platform', '/rmh-capital/platform'],
    ['insights', '/rmh-capital/insights'],
    ['careers', '/rmh-capital/careers'],
  ]),
  datacenter: pages('/rmh-datacenter', [
    ['facilities', '/rmh-datacenter/facilities'],
    ['power', '/rmh-datacenter/power'],
    ['network', '/rmh-datacenter/network'],
    ['platform', '/rmh-datacenter/platform'],
    ['tour', '/rmh-datacenter/tour'],
  ]),
  adaptive: pages('/adaptive-intelligence', [
    ['emulator', '/adaptive-intelligence/emulator'],
    ['models', '/adaptive-intelligence/models'],
    ['simulations', '/adaptive-intelligence/simulations'],
    ['compute', '/adaptive-intelligence/compute'],
    ['ledger', '/adaptive-intelligence/ledger'],
  ]),
  deeplink: pages('/deeplink', [
    ['co-scientist', '/deeplink/co-scientist'],
    ['capabilities', '/deeplink/capabilities'],
    ['atlas', '/deeplink/atlas'],
    ['instrument', '/deeplink/instrument'],
    ['methods', '/deeplink/methods'],
  ]),
  research: pages('/rmh-research', [
    ['search', '/rmh-research/search'],
    ['fields', '/rmh-research/fields'],
    ['authors', '/rmh-research/authors'],
    ['r-index', '/rmh-research/r-index'],
    ['psychology', '/rmh-research/psychology'],
  ]),
  pmc: pages('/rmh-pmc', [
    ['capabilities', '/rmh-pmc/capabilities'],
    ['operations', '/rmh-pmc/operations'],
    ['careers', '/rmh-pmc/careers'],
    ['command', '/rmh-pmc/command'],
    ['contact', '/rmh-pmc/contact'],
  ]),
  elections: pages('/elections', [
    ['map', '/elections/map'],
    ['races', '/elections/races'],
    ['forecast', '/elections/forecast'],
    ['leagues', '/elections/leagues'],
    ['calendar', '/elections/calendar'],
  ]),
  homes: pages('/homes', [
    ['browse', '/homes'],
    ['compare', '/homes/compare'],
    ['rent-split', '/homes/rent-split'],
    ['submit', '/homes/submit'],
  ]),
  ladder: pages('/rmhladder', [
    ['how-it-works', '/rmhladder/how-it-works'],
    ['rungs', '/rmhladder/rungs'],
    ['jobs', '/rmhladder/jobs'],
    ['faq', '/rmhladder/faq'],
  ]),
  // Rideshare lives inside the RMH Cars site, so its root is that site's.
  rideshare: pages('/rmh-cars', [
    ['rideshare', '/rmh-cars/rideshare'],
    ['fares', '/rmh-cars/fares'],
    ['safety', '/rmh-cars/safety'],
    ['ride', '/rmh-cars/ride'],
  ]),
  rebar: pages('/rebar-rutabaga', [
    ['menu', '/rebar-rutabaga/menu'],
    ['kitchen', '/rebar-rutabaga/kitchen'],
    ['cellar', '/rebar-rutabaga/cellar'],
    ['reservations', '/rebar-rutabaga/reservations'],
    ['visit', '/rebar-rutabaga/visit'],
  ]),
  med: pages('/med', [
    ['schools', '/med'],
    ['tracker', '/med/tracker'],
    ['practice', '/med/practice'],
    ['live', '/med/live'],
    ['ask', '/med/ask'],
  ]),
  cars: pages('/rmh-cars', [
    ['models', '/rmh-cars/models'],
    ['fares', '/rmh-cars/fares'],
    ['ownership', '/rmh-cars/ownership'],
    ['heritage', '/rmh-cars/heritage'],
    ['safety', '/rmh-cars/safety'],
  ]),
  fashion: pages('/rmh-fashion', [
    ['maison', '/rmh-fashion/maison'],
    ['collections', '/rmh-fashion/collections'],
    ['atelier', '/rmh-fashion/atelier'],
    ['studio', '/rmh-fashion/studio'],
    ['lookbook', '/rmh-fashion/lookbook'],
  ]),
  // The exchange's own pages (features/rmexchange/ui/RmExchangeLayout.tsx RMX_PAGES); Account is the viewer's own and
  // is left out.
  exchange: pages('/rmexchange', [
    ['trade', '/rmexchange'],
    ['leaderboard', '/rmexchange/leaderboard'],
    ['street', '/rmexchange/street'],
    ['api', '/rmexchange/api'],
  ]),
};
