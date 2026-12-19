/**
 * Places: the addresses the wall is a list of. Pure and small (the router's client entry reads it), no DOM and no
 * three.js. The types live in silo-types.ts, which the scene reads, and are re-exported here. The geometry of a
 * place (`placeSlot`, `placeCapacity`, `PLACE_ROWS`, `backSlot`, `placeDrop`) is in silo-math.ts.
 *
 * A place is a list on the wall (the lobby, Fields, the papers of a search). A leaf is a page the reader holds and
 * reads (a paper, a researcher's record, a report). `placeIdOf` is the canonical address of a place: parameters that
 * do not change the list are dropped (an unknown key, a default, an empty value, a page number of 1, `q` where a
 * pick decides the list), so two links to the same list are one place and a change in the address that leaves the
 * list alone is no trip. It is null for a leaf. `addressOf` is the same for every address, leaves included.
 */
export type { Place, PlaceLink, PlaceSheet, PlaceState } from './silo-types';

/** The microsite's root. */
const ROOT = '/rmh-research';

export type PlaceQuery = string | URLSearchParams | Readonly<Record<string, unknown>> | null | undefined;

function paramsOf(search: PlaceQuery): URLSearchParams {
  if (search == null) return new URLSearchParams();
  if (typeof search === 'string') return new URLSearchParams(search);
  if (search instanceof URLSearchParams) return search;
  const out = new URLSearchParams();
  for (const [k, v] of Object.entries(search)) if (typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean') out.set(k, String(v));
  return out;
}

const text = (v: string | null, max: number): string | undefined => {
  const s = (v ?? '').trim().replace(/\s+/g, ' ').slice(0, max);
  return s || undefined;
};
const whole = (v: string | null, min: number, max: number): string | undefined => {
  const t = (v ?? '').trim();
  const n = /^\d{1,5}$/.test(t) ? Number(t) : NaN;
  return Number.isInteger(n) && n >= min && n <= max ? String(n) : undefined;
};
const oneOf = (v: string | null, options: readonly string[]): string | undefined => (v !== null && options.includes(v) ? v : undefined);
const entity = (v: string | null, letter: string): string | undefined => {
  const id = (v ?? '').trim().toUpperCase();
  return id.startsWith(letter) && /^[IAS]\d{2,12}$/.test(id) ? id : undefined;
};

type Kept = Record<string, string | undefined>;

/** `path` plus the kept parameters, sorted by name, the empty ones left out. */
function join(path: string, kept: Kept): string {
  const out = new URLSearchParams();
  for (const key of Object.keys(kept).sort()) {
    const v = kept[key];
    if (v !== undefined && v !== '') out.set(key, v);
  }
  const q = out.toString();
  return q ? `${path}?${q}` : path;
}

const DROPS = ['institution', 'person', 'coauthor', 'venue', 'field', 'years', 'type', 'oa', 'sort'] as const;
const SOURCES = ['openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite'] as const;
const TYPES = ['article', 'review', 'preprint', 'book', 'dataset', 'software'] as const;

/** What a search's list depends on. Defaults (`kind=works`, `sort=relevance`, `source=all`) are left out. */
function resultsParams(p: URLSearchParams, q: string): Kept {
  const named = new Set((p.get('drop') ?? '').split(',').map((k) => k.trim()));
  return {
    q,
    kind: oneOf(p.get('kind'), ['authors']),
    source: oneOf(p.get('source'), SOURCES),
    type: oneOf(p.get('type'), TYPES),
    page: whole(p.get('page'), 2, 50),
    from: whole(p.get('from'), 1500, 2100),
    to: whole(p.get('to'), 1500, 2100),
    oa: p.get('oa') === '1' || p.get('oa') === 'true' ? '1' : undefined,
    sort: oneOf(p.get('sort'), ['cited', 'newest']),
    field: whole(p.get('field'), 11, 36),
    institution: entity(p.get('institution'), 'I'),
    author: entity(p.get('author'), 'A'),
    venue: entity(p.get('venue'), 'S'),
    drop: DROPS.filter((k) => named.has(k)).join(','),
    interpret: p.get('interpret') === '0' ? '0' : undefined,
  };
}

const PICK = /^(?:T\d{1,6}|[a-z0-9-]{2,80})(?:,(?:T\d{1,6}|[a-z0-9-]{2,80})){0,2}$/;

export type AddressKind = 'place' | 'leaf';
export interface Address {
  kind: AddressKind;
  /** The canonical address: for a place its `placeIdOf`, for a leaf the pathname and the parameters that make it that leaf. */
  address: string;
}

/**
 * Classify an address of the microsite. null for an address outside it. Unknown addresses inside it (a not-found
 * page, an unwritten route) are leaves. `/search` without `q` is the lobby: the scene shows the lobby with the
 * blank sheet open.
 */
export function classifyAddress(pathname: string, search?: PlaceQuery): Address | null {
  const bare = (pathname.split(/[?#]/)[0] ?? '').replace(/\/+$/, '');
  if (bare !== ROOT && !bare.startsWith(`${ROOT}/`)) return null;
  const segs = bare.slice(ROOT.length).split('/').filter(Boolean);
  const p = paramsOf(search);
  const place = (address: string): Address => ({ kind: 'place', address });
  const leaf = (address: string = bare): Address => ({ kind: 'leaf', address });
  const [head, id, tail] = segs;

  if (head === undefined) return place(ROOT);
  switch (head) {
    case 'search': {
      const q = text(p.get('q'), 300);
      return segs.length > 1 ? leaf() : q ? place(join(`${ROOT}/search`, resultsParams(p, q))) : place(ROOT);
    }
    case 'fields':
      return segs.length <= 2 ? place(`${ROOT}/fields${id ? `/${id}` : ''}`) : leaf();
    case 'authors':
      if (id === undefined) return place(join(`${ROOT}/authors`, { field: whole(p.get('field'), 11, 36), page: whole(p.get('page'), 2, 50) }));
      if (segs.length === 2) return leaf();
      if (tail === 'works' && segs.length === 3) {
        const token = (v: string | null) => (/^[a-z_-]{1,20}$/.test(v ?? '') ? (v ?? undefined) : undefined);
        return place(join(`${ROOT}/authors/${id}/works`, { order: token(p.get('order')), page: whole(p.get('page'), 2, 50), sort: token(p.get('sort')) }));
      }
      return leaf();
    case 'topics': {
      if (segs.length > 1) return leaf();
      const pick = (p.get('pick') ?? '').trim();
      return PICK.test(pick)
        ? place(join(`${ROOT}/topics`, { order: oneOf(p.get('order'), ['newest']), page: oneOf(p.get('page'), ['2', '3', '4']), pick }))
        : leaf(`${ROOT}/topics`);
    }
    case 'reports':
      return segs.length === 1 ? place(`${ROOT}/reports`) : leaf();
    case 'read':
      if (segs.length === 1) return p.get('own') === '1' ? leaf(`${ROOT}/read?own=1`) : place(`${ROOT}/read`);
      return leaf();
    case 'library': {
      if (segs.length > 1) return leaf();
      const view = text(p.get('view'), 30);
      if (view) return leaf(join(`${ROOT}/library`, { view }));
      return place(
        join(`${ROOT}/library`, {
          q: text(p.get('q'), 200),
          sort: oneOf(p.get('sort'), ['added', 'updated', 'year', 'title']),
          status: oneOf(p.get('status'), ['to_read', 'reading', 'done']),
          tag: text(p.get('tag'), 40),
          page: whole(p.get('page'), 2, 50),
        }),
      );
    }
    default:
      // paper, r-index, sources, psychology, the redirects and anything unknown
      return leaf();
  }
}

/** The canonical address of a place, or null for a leaf (and for an address outside the microsite). */
export function placeIdOf(pathname: string, search?: PlaceQuery): string | null {
  const c = classifyAddress(pathname, search);
  return c?.kind === 'place' ? c.address : null;
}

/** The canonical address of any page of the microsite (a place's id, or a leaf's), or null outside it. */
export function addressOf(pathname: string, search?: PlaceQuery): string | null {
  return classifyAddress(pathname, search)?.address ?? null;
}

// ── rank and direction ──────────────────────────────────────────────────────

export type PlaceRank = [section: number, depth: number];

/** Sections in ring order: the lobby, then the five doors. Search results are the last, deepest section. */
const RANK_SECTION = { lobby: 0, fields: 1, authors: 2, reports: 3, read: 4, library: 5, results: 6 } as const;
/** The depth a leaf has: deeper than every place of its section. */
const LEAF_DEPTH = 9;

/**
 * Where an address sits in the wall's order, `[section, depth]`: onward or deeper is higher. First-order places are
 * depth 0 in ring order. A field and a topic's papers are deeper in Fields; a researcher's works in Researchers; a
 * library tag in Library; a results page is in its own last section, and page n of it has depth n. A leaf is deeper
 * than every place of the section it belongs to (a paper, which is found by search, is in the last section). An
 * address that is not in the microsite is the lobby.
 */
export function rankOf(address: string): PlaceRank {
  const [path = '', query = ''] = address.split('?');
  const c = classifyAddress(path, query);
  if (!c) return [0, 0];
  const segs = c.address.split('?')[0]!.slice(ROOT.length).split('/').filter(Boolean);
  const p = new URLSearchParams(query);
  const [head, , tail] = segs;
  if (c.kind === 'leaf') {
    const section =
      head === 'topics' ? RANK_SECTION.fields
      : head === 'authors' || head === 'r-index' ? RANK_SECTION.authors
      : head === 'reports' || head === 'sources' || head === 'psychology' ? RANK_SECTION.reports
      : head === 'read' ? RANK_SECTION.read
      : head === 'library' ? RANK_SECTION.library
      : RANK_SECTION.results;
    return [section, LEAF_DEPTH];
  }
  switch (head) {
    case undefined:
      return [RANK_SECTION.lobby, 0];
    case 'search':
      return [RANK_SECTION.results, Number(p.get('page')) || 1];
    case 'fields':
      return [RANK_SECTION.fields, segs.length > 1 ? 1 : 0];
    case 'topics':
      return [RANK_SECTION.fields, 2];
    case 'authors':
      return [RANK_SECTION.authors, tail === 'works' ? 2 : 0];
    case 'reports':
      return [RANK_SECTION.reports, 0];
    case 'read':
      return [RANK_SECTION.read, 0];
    case 'library':
      // a tag is deeper than the library, and a later page of either deeper than the one before it
      return [RANK_SECTION.library, (p.get('tag') ? 1 : 0) + ((Number(p.get('page')) || 1) - 1) / 100];
    default:
      return [0, 0];
  }
}

/** Which way a trip goes: +1 onward or deeper, -1 back, 0 a refill of the same rank. Compares section, then depth. */
export function tripDir(a: PlaceRank, b: PlaceRank): -1 | 0 | 1 {
  if (a[0] !== b[0]) return b[0] > a[0] ? 1 : -1;
  if (a[1] !== b[1]) return b[1] > a[1] ? 1 : -1;
  return 0;
}
