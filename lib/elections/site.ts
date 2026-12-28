/**
 * RMH Elections, the microsite's address book: its sub-pages, the URL params every
 * page accepts, and how the one-page hub's old links (`/elections?race=…#races`,
 * `?p=…#predict`, `?league=…`, `?state=…`, `#wire`, `#race-<key>`) land on the
 * page that now owns them.
 *
 * Client-safe and pure. The routes' `validateSearch`, `beforeLoad` and `head`
 * read it, so it ships in the site entry: keep it to strings and small functions.
 */

/** Every sub-page under `/elections/$section`, in nav order. The overview is `/elections` itself. */
export const ELECTION_SECTIONS = [
  'map',
  'races',
  'ballot',
  'forecast',
  'leagues',
  'calendar',
  'newswire',
  'watch',
  'methodology',
] as const;
export type ElectionSection = (typeof ELECTION_SECTIONS)[number];

export function isElectionSection(value: unknown): value is ElectionSection {
  return typeof value === 'string' && (ELECTION_SECTIONS as readonly string[]).includes(value);
}

/** The query string every elections page understands (the old hub's, unchanged). */
export interface ElectionsSearch {
  /** `2026`, or `YYYY-MM-DD` for a primary, runoff or special. */
  cycle?: string;
  /** A race id (or its short key, `PA-G-S`) to pin in the race explorer. */
  race?: string;
  /** A painted prediction map, encoded by `lib/elections/predict.ts`. */
  p?: string;
  /** A watch room to open on arrival. */
  room?: string;
  /** A friends league to open. */
  league?: string;
  /** A state (USPS code) to open on the map. */
  state?: string;
}

/** TanStack JSON-parses search values, so `?cycle=2028` arrives as the NUMBER 2028: accept both. */
export function validateElectionsSearch(search: Record<string, unknown>): ElectionsSearch {
  const str = (v: unknown, max: number) => {
    const s = typeof v === 'string' ? v : typeof v === 'number' ? String(v) : undefined;
    return s && s.length <= max ? s : undefined;
  };
  return {
    cycle: str(search.cycle, 10),
    race: str(search.race, 80),
    p: str(search.p, 400),
    room: str(search.room, 12),
    league: str(search.league, 12),
    state: str(search.state, 2),
  };
}

/** Where an old one-page link should go: a sub-page (or the overview, `null`), its search and its hash. */
export interface LegacyTarget {
  section: ElectionSection | null;
  search: ElectionsSearch;
  hash?: string;
}

/** Old in-page anchors of the one-page hub and the sub-page that owns each now. */
const HASH_SECTIONS: Record<string, ElectionSection> = {
  map: 'map',
  races: 'races',
  measures: 'ballot',
  offices: 'ballot',
  polls: 'calendar',
  days: 'calendar',
  wire: 'newswire',
  timeline: 'newswire',
  live: 'watch',
  rooms: 'watch',
  predict: 'forecast',
  markets: 'forecast',
};

const keep = (s: ElectionsSearch, ...names: (keyof ElectionsSearch)[]): ElectionsSearch => {
  const out: ElectionsSearch = {};
  for (const n of ['cycle', 'room', ...names] as (keyof ElectionsSearch)[]) if (s[n]) out[n] = s[n];
  return out;
};

/**
 * Map a request to the overview (`/elections?…#…`) onto its new home, or `null`
 * when the overview is the right page. The server sees only the search
 * (`beforeLoad`), the client also the hash; both call this.
 *
 * A shared prediction map wins over everything else on the URL (it is the thing
 * that was shared), then a league invite, a race link, a state link, then the anchor.
 */
export function legacyTarget(search: ElectionsSearch, hash = ''): LegacyTarget | null {
  const h = hash.replace(/^#/, '');
  if (search.p) return { section: 'forecast', search: keep(search, 'p') };
  if (search.league) return { section: 'leagues', search: keep(search, 'league') };
  if (search.race) return { section: 'races', search: keep(search, 'race') };
  if (search.state) return { section: 'map', search: keep(search, 'state') };
  if (!h) return null;
  // Prediction-market subjects link `#race-<key>` (lib/elections/markets.ts): the explorer pins it.
  const race = /^race-([\w-]{1,80})$/.exec(h);
  if (race) return { section: 'races', search: { ...keep(search), race: race[1] } };
  const section = HASH_SECTIONS[h];
  if (!section) return null;
  return { section, search: keep(search), hash: h === 'markets' ? 'markets' : undefined };
}

/** English head copy per sub-page (titles and descriptions are not translated: they are the share cards). */
export const SECTION_HEAD: Record<ElectionSection, { title: string; description: string }> = {
  map: {
    title: 'The Map',
    description:
      'Every state as an equal tile, coloured by who leads each office. Tap a state for every race on its ballot, live.',
  },
  races: {
    title: 'Every Race',
    description:
      'Filter, search and sort every Senate, House, governor and presidential race by closest margin. Calls land as they happen.',
  },
  ballot: {
    title: 'Ballot Measures & Local Races',
    description:
      'Statewide measures, city and county questions and down-ballot races, with live yes and no counts and what each needs to pass.',
  },
  forecast: {
    title: 'Forecast & Predictor',
    description:
      'Paint your own map, share the link, and get graded race by race as the calls come in. Plus the coin markets.',
  },
  leagues: {
    title: 'Friends Leagues',
    description: 'Start a league, share the code, and see who among your friends calls the most races right.',
  },
  calendar: {
    title: 'Poll Closings & Calendar',
    description:
      'When the last polls close in every state, Eastern time, and every primary, runoff and special election of the year.',
  },
  newswire: {
    title: 'Newswire & AI Desk',
    description:
      'Calls, flips and closing polls in order, headlines from the wires as they land, and a plain-English desk summary.',
  },
  watch: {
    title: 'Watch & the Briefing Room',
    description:
      'Put a live stream on, argue about it in the chat, or open the Briefing Room: up to four panes of streams, graphs and the map.',
  },
  methodology: {
    title: 'Methodology',
    description:
      'Where the numbers come from, how often they refresh, what a call means, how swing and the predictor grade are computed.',
  },
};

/** The one word a page's share card sets under "Vote 2026". */
export const SECTION_CARD_WORD: Record<ElectionSection, string> = {
  map: 'The map',
  races: 'Races',
  ballot: 'Ballot',
  forecast: 'Forecast',
  leagues: 'Leagues',
  calendar: 'Calendar',
  newswire: 'Newswire',
  watch: 'Watch',
  methodology: 'Methods',
};

/** The `?cycle=` value for a general (a year) or another election day (its date). */
export function cycleParamOf(cycle: { kind: string; year: number; date: string }): string {
  return cycle.kind === 'other' ? cycle.date : String(cycle.year);
}
