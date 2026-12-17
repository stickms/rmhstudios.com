/**
 * The six keyless sources `pnpm shelf:search` and `pnpm shelf:fetch` reach, each through its own API (never a scrape,
 * never a hot-link). Requests go out one at a time with a pause between them, and carry only the generic User-Agent
 * `image-fetch/1.0` and the search terms: no name, no project, no domain.
 */

export const SOURCES = ['wikimedia', 'cleveland', 'nasa', 'loc', 'met', 'aic'] as const;
export type SourceName = (typeof SOURCES)[number];

export const isSource = (value: string): value is SourceName => (SOURCES as readonly string[]).includes(value);

/** One picture a source offers, with the licence as the source's API states it. */
export type Candidate = {
  source: SourceName;
  /** What `shelf:fetch --id` takes. */
  id: string;
  title: string;
  licence: string;
  author: string;
  width: number | null;
  height: number | null;
  /** The item's own page: where the licence was read. */
  pageUrl: string;
  /** What `shelf:fetch` downloads. */
  fileUrl: string;
  /** Human-readable name of the source for CREDITS. */
  sourceLabel: string;
  /** Wikimedia only: trademark, personality rights and similar notes. */
  restrictions?: string;
};

export const USER_AGENT = process.env.SHELF_USER_AGENT?.trim() || 'image-fetch/1.0';

const DELAY_MS: Record<string, number> = {
  'commons.wikimedia.org': 900,
  'upload.wikimedia.org': 900,
  'www.loc.gov': 1200,
  'tile.loc.gov': 1200,
  'cdn.loc.gov': 1200,
  'collectionapi.metmuseum.org': 400,
  'images.metmuseum.org': 400,
  'api.artic.edu': 400,
  'www.artic.edu': 400,
};
const lastHit = new Map<string, number>();
const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** GET with a per-host pause, a few retries on 429/5xx and the generic User-Agent. */
export async function get(url: string, tries = 5): Promise<Response> {
  const host = new URL(url).host;
  for (let attempt = 0; ; attempt += 1) {
    const wait = (lastHit.get(host) ?? 0) + (DELAY_MS[host] ?? 250) - Date.now();
    if (wait > 0) await sleep(wait);
    lastHit.set(host, Date.now());
    const res = await fetch(url, { headers: { 'User-Agent': USER_AGENT, Accept: '*/*' }, redirect: 'follow' });
    if (res.ok) return res;
    if (attempt + 1 >= tries || (res.status !== 429 && res.status < 500)) {
      throw new Error(`GET ${url} -> ${res.status} ${res.statusText}`);
    }
    // Honour Retry-After when the host sends one (Wikimedia does on 429); otherwise back off a little longer each time.
    const asked = Number(res.headers.get('retry-after'));
    await sleep(Math.min(30_000, Number.isFinite(asked) && asked > 0 ? asked * 1000 : 5000 * (attempt + 1)));
  }
}

const getJson = async <T>(url: string): Promise<T> => (await get(url)).json() as Promise<T>;

/** HTML to plain text: tags dropped, the few entities the APIs use decoded. */
export function plain(html: unknown): string {
  return String(html ?? '')
    .replace(/<[^>]*>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/&#0?39;|&apos;/g, "'")
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&nbsp;/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

const enc = encodeURIComponent;

/* ----------------------------- Wikimedia Commons ----------------------------- */

type WmPage = {
  title: string;
  imageinfo?: {
    url: string;
    thumburl?: string;
    descriptionurl: string;
    width: number;
    height: number;
    mime?: string;
    extmetadata?: Record<string, { value?: string }>;
  }[];
};

/** Originals wider than this come down as Commons' own scaled copy (a 60 MB scan is not needed for a 1600px page). */
const WIKIMEDIA_MAX_WIDTH = 3200;

function wikimediaCandidate(page: WmPage): Candidate | null {
  const info = page.imageinfo?.[0];
  if (!info) return null;
  if (info.mime && !/^image\/(jpeg|png|webp|tiff)$/.test(info.mime)) return null;
  const meta = info.extmetadata ?? {};
  const scaled = info.width > WIKIMEDIA_MAX_WIDTH && info.thumburl;
  return {
    source: 'wikimedia',
    id: page.title.replace(/^File:/, ''),
    title: plain(meta.ObjectName?.value) || page.title.replace(/^File:/, ''),
    licence: plain(meta.LicenseShortName?.value),
    author: plain(meta.Artist?.value) || plain(meta.Credit?.value),
    width: info.width,
    height: info.height,
    pageUrl: info.descriptionurl,
    fileUrl: scaled ? (info.thumburl as string) : info.url,
    sourceLabel: 'Wikimedia Commons',
    restrictions: plain(meta.Restrictions?.value) || undefined,
  };
}

const WM_API =
  'https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url%7Csize%7Cmime%7Cextmetadata' +
  `&iiurlwidth=${WIKIMEDIA_MAX_WIDTH}`;

async function searchWikimedia(q: string, limit: number): Promise<Candidate[]> {
  const url = `${WM_API}&generator=search&gsrnamespace=6&gsrlimit=${limit}&gsrsearch=${enc(`${q} filetype:bitmap`)}`;
  const data = await getJson<{ query?: { pages?: Record<string, WmPage & { index?: number }> } }>(url);
  const pages = Object.values(data.query?.pages ?? {}).sort((a, b) => (a.index ?? 0) - (b.index ?? 0));
  return pages.map(wikimediaCandidate).filter((c): c is Candidate => c !== null);
}

async function recordWikimedia(id: string): Promise<Candidate> {
  const title = `File:${id.replace(/^File:/i, '').replace(/_/g, ' ')}`;
  const data = await getJson<{ query?: { pages?: Record<string, WmPage> } }>(`${WM_API}&titles=${enc(title)}`);
  const page = Object.values(data.query?.pages ?? {})[0];
  const cand = page ? wikimediaCandidate(page) : null;
  if (!cand) throw new Error(`Wikimedia Commons has no bitmap file ${title}`);
  return cand;
}

/* --------------------------- Cleveland Museum of Art --------------------------- */

type ClevelandArt = {
  id: number;
  accession_number: string;
  title: string;
  url: string;
  share_license_status?: string;
  creators?: { description?: string }[];
  images?: Record<string, { url: string; width: string; height: string } | null> | null;
};

const CLEVELAND = 'https://openaccess-api.clevelandart.org/api/artworks';

function clevelandCandidate(art: ClevelandArt): Candidate | null {
  const img = art.images?.print ?? art.images?.web;
  if (!img) return null;
  return {
    source: 'cleveland',
    id: art.accession_number,
    title: art.title,
    licence: art.share_license_status ?? '',
    author: (art.creators ?? []).map((c) => c.description ?? '').filter(Boolean).join('; ') || 'Unknown',
    width: Number(img.width) || null,
    height: Number(img.height) || null,
    pageUrl: art.url,
    fileUrl: img.url,
    sourceLabel: 'Cleveland Museum of Art Open Access',
  };
}

async function searchCleveland(q: string, limit: number): Promise<Candidate[]> {
  const url = `${CLEVELAND}/?q=${enc(q)}&has_image=1&cc0=1&limit=${limit}`;
  const data = await getJson<{ data: ClevelandArt[] }>(url);
  return data.data.map(clevelandCandidate).filter((c): c is Candidate => c !== null);
}

async function recordCleveland(id: string): Promise<Candidate> {
  const data = await getJson<{ data: ClevelandArt }>(`${CLEVELAND}/${enc(id)}`);
  const cand = clevelandCandidate(data.data);
  if (!cand) throw new Error(`Cleveland item ${id} has no image`);
  return cand;
}

/* ----------------------------------- NASA ------------------------------------ */

type NasaItem = {
  data: {
    nasa_id: string;
    title: string;
    center?: string;
    photographer?: string;
    secondary_creator?: string;
    description?: string;
    copyright?: string;
  }[];
  links?: { href: string; width?: number; height?: number }[];
};

function nasaCandidate(item: NasaItem): Candidate | null {
  const d = item.data[0];
  if (!d) return null;
  const biggest = [...(item.links ?? [])].sort((a, b) => (b.width ?? 0) - (a.width ?? 0))[0];
  const notes = `${d.copyright ?? ''} ${d.secondary_creator ?? ''} ${d.description ?? ''}`;
  // The API states no licence of its own: NASA media is not copyrighted in the US unless the record says it is a
  // third party's work, so a copyright mark or a credit line to another body is carried through for the gate.
  const thirdParty = /(©|copyright|credit:\s*(?!nasa))/i.test(notes) ? 'Copyright noted in record' : 'NASA';
  return {
    source: 'nasa',
    id: d.nasa_id,
    title: d.title,
    licence: thirdParty,
    author: d.photographer || d.secondary_creator || d.center || 'NASA',
    width: biggest?.width ?? null,
    height: biggest?.height ?? null,
    pageUrl: `https://images.nasa.gov/details/${enc(d.nasa_id)}`,
    fileUrl: biggest?.href ?? '',
    sourceLabel: 'NASA Image and Video Library',
  };
}

async function nasaOriginal(id: string, fallback: string): Promise<string> {
  const data = await getJson<{ collection: { items: { href: string }[] } }>(`https://images-api.nasa.gov/asset/${enc(id)}`);
  const hrefs = data.collection.items.map((i) => i.href.replace(/^http:/, 'https:'));
  return (
    hrefs.find((h) => /~orig\.jpe?g$/i.test(h)) ?? hrefs.find((h) => /~large\.jpe?g$/i.test(h)) ?? fallback
  );
}

async function searchNasa(q: string, limit: number): Promise<Candidate[]> {
  const data = await getJson<{ collection: { items: NasaItem[] } }>(
    `https://images-api.nasa.gov/search?q=${enc(q)}&media_type=image&page_size=${limit}`,
  );
  return data.collection.items.map(nasaCandidate).filter((c): c is Candidate => c !== null && c.fileUrl !== '');
}

async function recordNasa(id: string): Promise<Candidate> {
  const data = await getJson<{ collection: { items: NasaItem[] } }>(
    `https://images-api.nasa.gov/search?nasa_id=${enc(id)}&media_type=image`,
  );
  const cand = data.collection.items[0] ? nasaCandidate(data.collection.items[0]) : null;
  if (!cand) throw new Error(`NASA has no image ${id}`);
  return { ...cand, fileUrl: await nasaOriginal(id, cand.fileUrl) };
}

/* ------------------------------ Library of Congress ----------------------------- */

type LocItem = {
  item: {
    id?: string;
    title?: string;
    rights_information?: string;
    created_published_date?: string;
    creators?: { title?: string }[] | string[];
    stmt_of_responsibility?: string;
  };
  resources?: { large?: string; medium?: string; small?: string }[];
};

async function locCandidate(pk: string): Promise<Candidate | null> {
  const data = await getJson<LocItem>(`https://www.loc.gov/pictures/item/${enc(pk)}/?fo=json`);
  const res = data.resources?.[0];
  const file = res?.large ?? res?.medium;
  if (!file) return null;
  const first = data.item.creators?.[0];
  const author =
    (typeof first === 'string' ? first : first?.title) || plain(data.item.stmt_of_responsibility) || 'Unknown';
  return {
    source: 'loc',
    id: pk,
    title: plain(data.item.title) || pk,
    licence: plain(data.item.rights_information),
    author,
    width: null,
    height: null,
    pageUrl: `https://www.loc.gov/pictures/item/${pk}/`,
    fileUrl: file.replace(/^http:/, 'https:'),
    sourceLabel: 'Library of Congress Prints and Photographs',
  };
}

async function searchLoc(q: string, limit: number): Promise<Candidate[]> {
  const data = await getJson<{ results?: { pk?: string; image?: unknown }[] }>(
    `https://www.loc.gov/pictures/search/?q=${enc(q)}&fo=json&c=${limit}`,
  );
  const out: Candidate[] = [];
  for (const row of data.results ?? []) {
    if (!row.pk || !row.image) continue;
    const cand = await locCandidate(row.pk).catch(() => null);
    if (cand) out.push(cand);
  }
  return out;
}

/* ------------------------------ The Metropolitan Museum ------------------------------ */

type MetObject = {
  objectID: number;
  isPublicDomain: boolean;
  primaryImage?: string;
  title?: string;
  artistDisplayName?: string;
  culture?: string;
  objectURL?: string;
  objectDate?: string;
};

const MET = 'https://collectionapi.metmuseum.org/public/collection';

/** An object is taken only when the Met itself says it is public domain (its images are then CC0) and it has a picture. */
export function metCandidate(o: MetObject): Candidate | null {
  if (!o.primaryImage) return null;
  return {
    source: 'met',
    id: String(o.objectID),
    title: [o.title, o.objectDate].filter(Boolean).join(', '),
    // The record's own flag, spelled as a licence the gate reads. A false flag stays an unreadable licence and is refused.
    licence: o.isPublicDomain === true ? 'Public domain (CC0)' : 'All rights reserved (Met isPublicDomain is false)',
    author: o.artistDisplayName || o.culture || 'Unknown',
    width: null,
    height: null,
    pageUrl: o.objectURL || `https://www.metmuseum.org/art/collection/search/${o.objectID}`,
    fileUrl: o.primaryImage,
    sourceLabel: 'The Metropolitan Museum of Art Open Access',
  };
}

async function searchMet(q: string, limit: number): Promise<Candidate[]> {
  // v1.1 is paginated; the unpaginated v1 search was retired by the Met on 2026-10-01.
  const data = await getJson<{ objectIDs?: number[] | null }>(
    `${MET}/v1.1/search?q=${enc(q)}&hasImages=true&isPublicDomain=true&offset=0&limit=${limit}`,
  );
  const out: Candidate[] = [];
  for (const id of (data.objectIDs ?? []).slice(0, limit)) {
    const cand = await recordMet(String(id)).catch(() => null);
    if (cand) out.push(cand);
  }
  return out;
}

async function recordMet(id: string): Promise<Candidate> {
  const o = await getJson<MetObject>(`${MET}/v1/objects/${enc(id)}`);
  const cand = metCandidate(o);
  if (!cand) throw new Error(`The Met object ${id} has no image`);
  return cand;
}

/* ------------------------------ Art Institute of Chicago ------------------------------ */

type AicArtwork = {
  id: number;
  title?: string;
  artist_display?: string;
  date_display?: string;
  image_id?: string | null;
  is_public_domain?: boolean;
  thumbnail?: { width?: number; height?: number } | null;
};

const AIC = 'https://api.artic.edu/api/v1/artworks';
const AIC_FIELDS = 'id,title,artist_display,date_display,image_id,is_public_domain,thumbnail';

/**
 * An artwork is taken only when the Art Institute itself flags it public domain (its images are then CC0) and it has
 * an image. The file is the IIIF rendering 1686 px wide (or the original's width when smaller: IIIF never upscales),
 * the largest the museum serves for public-domain works.
 */
export function aicCandidate(o: AicArtwork): Candidate | null {
  if (!o.image_id) return null;
  return {
    source: 'aic',
    id: String(o.id),
    title: [o.title, o.date_display].filter(Boolean).join(', '),
    licence: o.is_public_domain === true ? 'Public domain (CC0)' : 'All rights reserved (the AIC record is not flagged free to use)',
    author: (o.artist_display || 'Unknown').split('\n')[0]!,
    width: o.thumbnail?.width ?? null,
    height: o.thumbnail?.height ?? null,
    pageUrl: `https://www.artic.edu/artworks/${o.id}`,
    fileUrl: `https://www.artic.edu/iiif/2/${o.image_id}/full/${Math.min(1686, o.thumbnail?.width || 1686)},/0/default.jpg`,
    sourceLabel: 'Art Institute of Chicago Open Access',
  };
}

async function searchAic(q: string, limit: number): Promise<Candidate[]> {
  const data = await getJson<{ data?: AicArtwork[] }>(
    `${AIC}/search?q=${enc(q)}&query%5Bterm%5D%5Bis_public_domain%5D=true&fields=${AIC_FIELDS}&limit=${Math.min(100, limit)}`,
  );
  return (data.data ?? []).map(aicCandidate).filter((c): c is Candidate => c !== null);
}

async function recordAic(id: string): Promise<Candidate> {
  const data = await getJson<{ data: AicArtwork }>(`${AIC}/${enc(id)}?fields=${AIC_FIELDS}`);
  const cand = aicCandidate(data.data);
  if (!cand) throw new Error(`Art Institute of Chicago artwork ${id} has no image`);
  return cand;
}

/* ------------------------------------ API ------------------------------------- */

export async function search(source: SourceName, q: string, limit: number): Promise<Candidate[]> {
  switch (source) {
    case 'wikimedia':
      return searchWikimedia(q, limit);
    case 'cleveland':
      return searchCleveland(q, limit);
    case 'nasa':
      return searchNasa(q, limit);
    case 'loc':
      return searchLoc(q, limit);
    case 'met':
      return searchMet(q, limit);
    case 'aic':
      return searchAic(q, limit);
  }
}

/** The item's record, read afresh from the source's API: the licence `shelf:fetch` judges is this one. */
export async function record(source: SourceName, id: string): Promise<Candidate> {
  switch (source) {
    case 'wikimedia':
      return recordWikimedia(id);
    case 'cleveland':
      return recordCleveland(id);
    case 'nasa':
      return recordNasa(id);
    case 'loc': {
      const cand = await locCandidate(id);
      if (!cand) throw new Error(`Library of Congress item ${id} has no image`);
      return cand;
    }
    case 'met':
      return recordMet(id);
    case 'aic':
      return recordAic(id);
  }
}
