/**
 * The company's separately-branded arms, declared once (K2).
 *
 * ## Why this exists
 *
 * Eleven microsites shipped in six weeks, and each one arrived as a route, a
 * components directory, a hub-page tab, and a hand-added block of
 * `STATIC_ROUTES` entries in `lib/sitemap.ts`. Nothing tied those four together,
 * so the sitemap's coverage test — which is doing exactly its job — caught the
 * omission twice and was answered by hand twice:
 *
 *   3fcf074  "Classify /breaches in the sitemap, so main's own coverage test passes again"
 *   16c4308  "Fix CI: classify /sohumbum2 in the sitemap, ..."
 *
 * Two identical commits is a pattern; a third would be a habit. So a vertical
 * declares its pages ONCE, here, and the sitemap derives its entries. Adding
 * microsite #12 means adding a row, and the row is what makes it crawlable.
 *
 * Deliberately NOT a component kit. That is K1, and it is a bigger job — this
 * is only the registry the kit will later render from, which is worth having on
 * its own and is the cheap half.
 *
 * ## Client-safe
 *
 * `/services` and `/ventures` both render hub panels from their own arrays
 * today. Keeping this free of `.server` imports means those pages can be moved
 * onto it without a loader, which is the point of putting it here rather than
 * in `sitemap.ts` (which is client-safe too, but is about crawling rather than
 * about what the company is).
 */

/** Which hub a vertical is listed under. */
export type VerticalHub = 'services' | 'ventures';

/** How often a page of this kind actually changes. */
export type VerticalCadence = 'weekly' | 'monthly' | 'yearly';

export interface VerticalPage {
  /** Path segment under the vertical's base, or '' for its index. */
  segment: string;
  /**
   * How often this page's content really changes — a careers page turns over
   * weekly, a contact page effectively never. Wrong values here are how a
   * sitemap teaches a crawler to ignore it.
   */
  cadence: VerticalCadence;
}

export interface Vertical {
  /** Stable id, and the last segment of the route. */
  id: string;
  hub: VerticalHub;
  /** Absolute base path, no trailing slash. */
  base: string;
  /** English name. The hubs run their own labels through `t()`. */
  name: string;
  /**
   * Every crawlable page, index first. A page missing here is a page missing
   * from the sitemap, which is the single failure this registry prevents.
   */
  pages: readonly VerticalPage[];
  /**
   * True when the vertical is standalone HTML served by its own server route
   * (`.ts`) rather than a router page (`.tsx`). None is, at present: RMH Deeplink,
   * the last one, became a router microsite in December 2026.
   */
  serverRendered?: true;
}

export const VERTICALS: readonly Vertical[] = [
  // ── Services: the operating businesses ──
  {
    id: 'rebar-rutabaga',
    hub: 'services',
    base: '/rebar-rutabaga',
    name: 'Rebar & Rutabaga',
    // Listed under the Services hub, but its own site since the banquet rebuild
    // (2026-12): `/services/rebar-rutabaga` only redirects here. `monthly`
    // because a tasting menu changes with the season, not the week. The nine
    // course pages come from COURSE_IDS (lib/rebar-rutabaga/course-ids.ts).
    pages: [
      { segment: '', cadence: 'monthly' },
      { segment: 'menu', cadence: 'monthly' },
      { segment: 'house', cadence: 'yearly' },
      { segment: 'rooms', cadence: 'yearly' },
      { segment: 'kitchen', cadence: 'monthly' },
      { segment: 'cellar', cadence: 'monthly' },
      { segment: 'reservations', cadence: 'weekly' },
      { segment: 'private-dining', cadence: 'yearly' },
      { segment: 'visit', cadence: 'yearly' },
    ],
  },
  {
    id: 'rmh-cars',
    hub: 'services',
    base: '/rmh-cars',
    name: 'RMH Cars',
    // The Royal Mews: the fleet and the rideshare as one site. Its seven model
    // pages and five editorial pages come from `lib/rmh-cars/sitemap.ts`; the
    // rider and driver apps are behind sign-in and not crawled.
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      {
        segment: 'models',
        cadence: 'monthly',
      },
    ],
  },

  {
    id: 'rmh-fashion',
    hub: 'services',
    base: '/rmh-fashion',
    name: 'RMH Fashion',
    // Its own site since the 2026-12 rebuild (it was /services/fashion, which now 301s here). The collection
    // pages are parameterised; the sitemap lists them from COLLECTION_IDS (`DYNAMIC_ROUTES` in lib/sitemap.ts).
    pages: [
      { segment: '', cadence: 'monthly' },
      { segment: 'appointments', cadence: 'yearly' },
      { segment: 'atelier', cadence: 'yearly' },
      { segment: 'collections', cadence: 'monthly' },
      { segment: 'lookbook', cadence: 'monthly' },
      { segment: 'maison', cadence: 'yearly' },
      { segment: 'studio', cadence: 'monthly' },
    ],
  },

  // ── Ventures: separately-branded arms, each a small marketing site ──
  {
    id: 'rmh-capital',
    hub: 'ventures',
    base: '/rmh-capital',
    name: 'RMH Capital',
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      {
        segment: 'businesses',
        cadence: 'monthly',
      },
      {
        segment: 'careers',
        cadence: 'weekly',
      },
      {
        segment: 'contact',
        cadence: 'yearly',
      },
      {
        segment: 'deals',
        cadence: 'weekly',
      },
      {
        segment: 'firm',
        cadence: 'monthly',
      },
      {
        segment: 'insights',
        cadence: 'weekly',
      },
      {
        segment: 'platform',
        cadence: 'monthly',
      },
      {
        segment: 'history',
        cadence: 'yearly',
      },
      {
        segment: 'team',
        cadence: 'yearly',
      },
    ],
  },
  {
    id: 'rmh-datacenter',
    hub: 'ventures',
    base: '/rmh-datacenter',
    name: 'RMH Datacenter',
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      {
        segment: 'contact',
        cadence: 'yearly',
      },
      {
        segment: 'facilities',
        cadence: 'monthly',
      },
      {
        segment: 'network',
        cadence: 'monthly',
      },
      {
        segment: 'platform',
        cadence: 'monthly',
      },
      {
        segment: 'power',
        cadence: 'monthly',
      },
      {
        segment: 'cooling',
        cadence: 'monthly',
      },
      {
        segment: 'sustainability',
        cadence: 'monthly',
      },
      {
        segment: 'sla',
        cadence: 'yearly',
      },
      {
        segment: 'tour',
        cadence: 'yearly',
      },
    ],
  },
  {
    id: 'rmh-pmc',
    hub: 'ventures',
    base: '/rmh-pmc',
    name: 'RMH PMC',
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      {
        segment: 'capabilities',
        cadence: 'monthly',
      },
      {
        segment: 'command',
        cadence: 'monthly',
      },
      {
        segment: 'contact',
        cadence: 'yearly',
      },
      {
        segment: 'careers',
        cadence: 'weekly',
      },
      {
        segment: 'operations',
        cadence: 'weekly',
      },
      // `intelligence`, `operators` and `newsroom` only redirect (to
      // capabilities, careers and operations), so they are EXCLUDED_ROUTES in
      // lib/sitemap.ts, not pages.
    ],
  },
  {
    id: 'rmh-research',
    hub: 'ventures',
    base: '/rmh-research',
    name: 'RMH Research',
    // The field pages are parameterised and listed from the 26 OpenAlex fields
    // (`DYNAMIC_ROUTES` in lib/sitemap.ts). Papers and researchers are live
    // lookups across the whole index, so they are not listed.
    pages: [
      {
        segment: '',
        cadence: 'weekly',
      },
      {
        segment: 'search',
        cadence: 'weekly',
      },
      {
        segment: 'authors',
        cadence: 'weekly',
      },
      {
        segment: 'fields',
        cadence: 'weekly',
      },
      {
        segment: 'psychology',
        cadence: 'monthly',
      },
      {
        segment: 'r-index',
        cadence: 'yearly',
      },
      // The open indexes behind the site, their licences and their state today.
      {
        segment: 'sources',
        cadence: 'monthly',
      },
      // Who made the plates, faces and code on these pages, and their licences.
      {
        segment: 'credits',
        cadence: 'yearly',
      },
      // The reader for a PDF on the visitor's own device. `library` (one
      // member's list) and `read/$paperId` (noindex, canonical to the paper)
      // are not pages here: see lib/sitemap.ts.
      {
        segment: 'read',
        cadence: 'yearly',
      },
    ],
  },
  {
    id: 'adaptive-intelligence',
    hub: 'ventures',
    base: '/adaptive-intelligence',
    name: 'Adaptive Intelligence',
    // The model and simulation pages are parameterised; the sitemap lists them from their id lists
    // (`DYNAMIC_ROUTES` in lib/sitemap.ts).
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      {
        segment: 'fly',
        cadence: 'monthly',
      },
      {
        segment: 'lab',
        cadence: 'monthly',
      },
      {
        segment: 'emulator',
        cadence: 'monthly',
      },
      {
        segment: 'models',
        cadence: 'monthly',
      },
      {
        segment: 'simulations',
        cadence: 'monthly',
      },
      {
        segment: 'compute',
        cadence: 'monthly',
      },
      {
        segment: 'neuromorphic',
        cadence: 'monthly',
      },
      {
        segment: 'ledger',
        cadence: 'monthly',
      },
      {
        segment: 'method',
        cadence: 'monthly',
      },
      {
        segment: 'open-problems',
        cadence: 'monthly',
      },
      {
        segment: 'ethics',
        cadence: 'monthly',
      },
      {
        segment: 'careers',
        cadence: 'weekly',
      },
      {
        segment: 'contact',
        cadence: 'yearly',
      },
      {
        segment: 'credits',
        cadence: 'yearly',
      },
    ],
  },
  {
    id: 'deeplink',
    hub: 'ventures',
    base: '/deeplink',
    name: 'Deeplink',
    pages: [
      {
        segment: '',
        cadence: 'monthly',
      },
      // The single pages with their own route file (DEEPLINK_ROUTED_PAGES in lib/deeplink/site.ts).
      { segment: 'overview', cadence: 'monthly' },
      { segment: 'glossary', cadence: 'monthly' },
      { segment: 'charter', cadence: 'yearly' },
      { segment: 'bibliography', cadence: 'monthly' },
      { segment: 'atlas', cadence: 'monthly' },
      { segment: 'capabilities', cadence: 'monthly' },
      { segment: 'co-scientist', cadence: 'monthly' },
      { segment: 'instrument', cadence: 'monthly' },
      { segment: 'methods', cadence: 'monthly' },
      { segment: 'ethics', cadence: 'monthly' },
      { segment: 'open-problems', cadence: 'monthly' },
      // Its other pages are parameterised routes, listed by lib/deeplink/sitemap.ts.
    ],
  },
] as const;

/** Every crawlable path a vertical owns, index first. */
export function verticalPaths(v: Vertical): string[] {
  return v.pages.map((p) => (p.segment ? `${v.base}/${p.segment}` : v.base));
}

/**
 * Sitemap priority for a vertical page.
 *
 * An index outranks its children, and a contact page outranks nothing — the
 * same shape the hand-written entries had, now derived rather than retyped
 * eleven times with the opportunity to typo each one.
 */
export function verticalPriority(page: VerticalPage): number {
  if (!page.segment) return 0.5;
  return page.cadence === 'yearly' ? 0.3 : 0.4;
}

/** The verticals listed under one hub, in declaration order. */
export function verticalsForHub(hub: VerticalHub): readonly Vertical[] {
  return VERTICALS.filter((v) => v.hub === hub);
}
