/**
 * The OpenAlex requests the understood search makes, each through `oaGet` and its credit gate. What each costs,
 * measured from `X-RateLimit-Credits-Used` on 2026-12-17:
 *
 *   free    /autocomplete/institutions?q=                                     which institution a name is
 *   free    /autocomplete/authors?q=&filter=affiliations.institution.lineage: researchers of that name ever
 *                                                                             affiliated with the institution
 *   free    /autocomplete/sources?q=                                          which journal a name is
 *   free    /institutions/I…, /sources/S…                                     the label of a filter passed by id
 *   free    /autocomplete/works?q=&filter=                                    the ten most cited title matches
 *   1       /works?filter=…&sort=…                                            a filtered list (page lane)
 *   1       /works?filter=…&group_by=…                                        one facet (page lane)
 *   10      /works?search=…&filter=…                                          words inside a filtered list (search lane)
 *
 * An author search by name with `search=` or `display_name.search` costs 10, so names are only ever resolved through
 * the free autocomplete. Lookups are kept a day; lists and facets as long as the other OpenAlex lists.
 */
import { cached } from '@/lib/cached.server';
import { fieldById, parseFieldId } from '../fields';
import { shortId } from '../ids';
import { nameWords } from './match';
import { oaGet, toWorkSummary, WORK_ROW_SELECT, type RawWork } from '../openalex.server';
import type { FieldRef, InstitutionRef, WorkSummary, YearCount } from '../types';
import type { InstitutionCandidate, PersonCandidate } from './types';

const DAY = 86_400_000;
const LIST_TTL = DAY / 2;
const isPresent = (v: unknown) => v != null;

interface RawHit {
  id?: string;
  display_name?: string;
  hint?: string | null;
  cited_by_count?: number | null;
  works_count?: number | null;
}
interface RawAutocomplete {
  meta?: { count?: number } | null;
  results?: RawHit[] | null;
}
interface RawGroups {
  meta?: { count?: number } | null;
  group_by?: { key: string; key_display_name?: string; count: number }[] | null;
}
/** An authorship as `WORK_ROW_SELECT` returns it: the institutions carry their lineage. */
interface RawByline {
  author?: { id?: string | null; display_name?: string | null; orcid?: string | null } | null;
  institutions?: { id?: string | null; lineage?: string[] | null }[] | null;
}

const keyOf = (text: string) => nameWords(text).join(' ');

/** Institutions whose name starts like `text`: free, at most 10, largest first. */
export function institutionHits(text: string): Promise<InstitutionCandidate[]> {
  const q = text.trim().slice(0, 80);
  if (!q) return Promise.resolve([]);
  return cached(`rr:find:inst:v1:${keyOf(q)}`, DAY, async () => {
    const res = await oaGet<RawAutocomplete>('/autocomplete/institutions', { q }, { lane: 'free', kind: 'autocomplete' });
    return (res?.results ?? []).flatMap((x) => {
      const id = shortId(x.id);
      return id?.startsWith('I') && x.display_name ? [{ id, name: x.display_name, hint: x.hint ?? null, works: x.works_count ?? 0 }] : [];
    });
  });
}

/**
 * Researchers whose name starts like `text`: free, at most 10. With an institution, only those OpenAlex has ever
 * recorded there or at one of its parts (`affiliations.institution.lineage`).
 */
export function personHits(text: string, institutionId: string | null): Promise<PersonCandidate[]> {
  const q = text.trim().slice(0, 80);
  const inst = institutionId && /^I\d{2,12}$/.test(institutionId) ? institutionId : null;
  if (!q) return Promise.resolve([]);
  return cached(`rr:find:person:v1:${inst ?? '-'}:${keyOf(q)}`, DAY, async () => {
    const res = await oaGet<RawAutocomplete>(
      '/autocomplete/authors',
      { q, filter: inst ? `affiliations.institution.lineage:${inst}` : undefined },
      { lane: 'free', kind: 'autocomplete' },
    );
    return (res?.results ?? []).flatMap((x) => {
      const id = shortId(x.id);
      return id?.startsWith('A') && x.display_name
        ? [{ id, name: x.display_name, hint: x.hint ?? null, works: x.works_count ?? 0, citations: x.cited_by_count ?? 0 }]
        : [];
    });
  });
}

/** Journals and other sources whose name starts like `text`: free, at most 10. */
export function venueHits(text: string): Promise<{ id: string; name: string; works: number }[]> {
  const q = text.trim().slice(0, 80);
  if (!q) return Promise.resolve([]);
  return cached(`rr:find:venue:v1:${keyOf(q)}`, DAY, async () => {
    const res = await oaGet<RawAutocomplete>('/autocomplete/sources', { q }, { lane: 'free', kind: 'autocomplete' });
    return (res?.results ?? []).flatMap((x) => {
      const id = shortId(x.id);
      return id?.startsWith('S') && x.display_name ? [{ id, name: x.display_name, works: x.works_count ?? 0 }] : [];
    });
  });
}

/** An institution by id, for a filter the page passed: a single record, free. Null when OpenAlex does not know it. */
export function institutionById(id: string): Promise<InstitutionRef | null> {
  if (!/^I\d{2,12}$/.test(id)) return Promise.resolve(null);
  return cached(
    `rr:find:inst-id:v1:${id}`,
    DAY,
    async () => {
      const raw = await oaGet<{ id?: string; display_name?: string; country_code?: string | null; ror?: string | null }>(
        `/institutions/${id}`,
        { select: 'id,display_name,country_code,ror' },
        { lane: 'free', kind: 'single' },
      );
      if (!raw?.display_name) return null;
      return { id, name: raw.display_name, country: raw.country_code ?? null, ror: raw.ror?.replace(/^https?:\/\/ror\.org\//i, '') ?? null };
    },
    { shouldCache: isPresent },
  );
}

/** A source by id, for a filter the page passed: a single record, free. */
export function venueById(id: string): Promise<{ id: string; name: string } | null> {
  if (!/^S\d{2,12}$/.test(id)) return Promise.resolve(null);
  return cached(
    `rr:find:venue-id:v1:${id}`,
    DAY,
    async () => {
      const raw = await oaGet<{ display_name?: string }>(`/sources/${id}`, { select: 'id,display_name' }, { lane: 'free', kind: 'single' });
      return raw?.display_name ? { id, name: raw.display_name } : null;
    },
    { shouldCache: isPresent },
  );
}

/** One author on one paper, with the institutions that byline names (and the institutions those are part of). */
export interface Byline {
  id: string;
  name: string;
  orcid: string | null;
  /** OpenAlex ids (`I…`). */
  institutions: string[];
}

export interface ScopedRow {
  row: WorkSummary;
  /** Every author with an OpenAlex id (rows show only the first eight). */
  bylines: Byline[];
}

export interface ScopedList {
  total: number;
  rows: ScopedRow[];
}

export interface ScopedInput {
  /** An OpenAlex `filter=` built by `scopeFilter`: ids and numbers only. */
  filter: string;
  /** Words to search inside the list: `search=`, 10 credits in the search lane. Absent: a plain list, 1 credit. */
  search?: string | undefined;
  sort: 'relevance' | 'cited' | 'newest';
  page: number;
  perPage: number;
}

const SORT: Record<ScopedInput['sort'], string | undefined> = { relevance: undefined, cited: 'cited_by_count:desc', newest: 'publication_date:desc' };

function bylinesOf(raw: RawWork): Byline[] {
  return ((raw.authorships ?? []) as RawByline[]).flatMap((a) => {
    const id = shortId(a.author?.id);
    if (!id || !a.author?.display_name) return [];
    const institutions = new Set<string>();
    for (const i of a.institutions ?? []) {
      for (const url of [i.id, ...(i.lineage ?? [])]) {
        const short = shortId(url);
        if (short?.startsWith('I')) institutions.add(short);
      }
    }
    return [{ id, name: a.author.display_name, orcid: a.author.orcid?.replace(/^https?:\/\/orcid\.org\//i, '') ?? null, institutions: [...institutions] }];
  });
}

/**
 * A page of the works under a filter, with every byline. Throws `SourceError` (kind 'budget' when the lane is
 * closed), which the caller turns into the free top ten.
 */
export function scopedWorks(input: ScopedInput): Promise<ScopedList> {
  const search = input.search?.trim().slice(0, 200) || undefined;
  const key = JSON.stringify([input.filter, search?.toLowerCase() ?? null, input.sort, input.page, input.perPage]);
  return cached(
    `rr:find:works:v1:${key}`,
    LIST_TTL,
    async () => {
      const list = await oaGet<{ meta?: { count?: number } | null; results?: RawWork[] | null }>(
        '/works',
        { filter: input.filter, search, sort: SORT[input.sort], page: input.page, 'per-page': input.perPage, select: WORK_ROW_SELECT },
        search ? { lane: 'search', kind: 'search' } : { lane: 'page', kind: 'list' },
      );
      return {
        total: list?.meta?.count ?? 0,
        rows: (list?.results ?? []).map((raw) => ({ row: toWorkSummary(raw), bylines: bylinesOf(raw) })),
      };
    },
    { shouldCache: isPresent },
  );
}

export type FacetGroup = 'publication_year' | 'type' | 'primary_topic.field.id' | 'open_access.is_oa' | 'authorships.institutions.lineage';

/** One facet of a filtered list: a `group_by`, 1 credit in the page lane, kept a day. */
export function facetGroups(filter: string, group: FacetGroup): Promise<{ key: string; name: string; count: number }[]> {
  return cached(`rr:find:facet:v1:${group}:${filter}`, DAY, async () => {
    const res = await oaGet<RawGroups>('/works', { filter, group_by: group }, { lane: 'page', kind: 'group' });
    return (res?.group_by ?? []).filter((g) => g.count > 0).map((g) => ({ key: g.key, name: g.key_display_name ?? g.key, count: g.count }));
  });
}

export function yearsFromGroups(groups: readonly { key: string; count: number }[]): YearCount[] {
  return groups
    .flatMap((g) => {
      const year = Number(g.key);
      return Number.isInteger(year) ? [{ year, count: g.count }] : [];
    })
    .sort((a, b) => a.year - b.year);
}

export function fieldsFromGroups(groups: readonly { key: string; count: number }[]): { field: FieldRef; count: number }[] {
  return groups.flatMap((g) => {
    const f = fieldById(parseFieldId(g.key));
    return f ? [{ field: { id: f.id, name: f.name }, count: g.count }] : [];
  });
}
