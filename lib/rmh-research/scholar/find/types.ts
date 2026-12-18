/**
 * What the understood search (`GET /api/research/find`) reads out of a reader's words, and what it answers. Client-safe
 * plain types.
 *
 * A reading is only ever a split of the reader's own words: which are an institution, which a person, which a
 * constraint, which the topic. Every entity in an answer comes from an index lookup; a name the index cannot confirm
 * is reported in `unmatched` and is never applied as a filter. Nothing here is a sentence: the page writes its own
 * words through `t()` from these values.
 */
import type { SearchResponse } from '../../scholar.contract';
import type { SearchSource } from '../sources';
import type { FieldRef, InstitutionRef, Researcher, ResearcherSummary, WorkSort, YearCount } from '../types';

/** 'lab': a person's group. 'person': one researcher's papers. 'institution': an institution's papers. 'papers': a topic. */
export type FindIntent = 'lab' | 'person' | 'institution' | 'papers';

/** The document types a reader can ask for. 'review' is filtered only where OpenAlex answers (see `filters.type`). */
export type FindType = 'article' | 'review' | 'preprint' | 'book' | 'dataset' | 'software';

/**
 * The filters a reading can set, by the name the page removes them with (`drop=`). 'coauthor' is a second person the
 * words name beside a lab's head ("mahmoud johns hopkins kachibatola lab").
 */
export type FilterKey = 'institution' | 'person' | 'coauthor' | 'venue' | 'field' | 'years' | 'type' | 'oa' | 'sort';

/** The interpretation: the reader's words sorted into slots, before any index lookup. */
export interface FindReading {
  intent: FindIntent;
  /** The words left to search, '' when the query is only names and constraints. */
  topic: string;
  /** At most two. 'head' is the person a lab is named after. */
  people: { name: string; role: 'head' | 'author' }[];
  /** At most two names, as typed. */
  institutions: string[];
  venue: string | null;
  /** An OpenAlex field id (11 to 36), only when the reader named the field. */
  field: number | null;
  years: { from: number | null; to: number | null };
  type: FindType | null;
  openAccess: boolean;
  sort: WorkSort | null;
}

/**
 * Who made the reading. 'none': the query was an identifier, used search syntax, or interpretation was switched off,
 * and went to the search as typed. 'rules': the rule parser alone. 'model': the language model's split, checked
 * against the reader's words and merged with the rules' constraints.
 */
export type ReadBy = 'none' | 'rules' | 'model';

/**
 * What the language model did for this answer. 'used': its reading was valid and is the one applied. 'not-needed':
 * the rules settled the query, it was too short, or it is not this pass's turn. 'unavailable': no model is
 * configured. 'limited': the reader's or the site's model allowance is used for now. 'failed': it was slow, errored
 * or answered something that did not validate. 'unconfirmed': its reading was valid, but the index could not confirm
 * a name in it, so it was not applied (the names are in `unmatched`). In the last four the rules' reading is the one
 * applied.
 */
export type ModelUse = 'used' | 'not-needed' | 'unavailable' | 'limited' | 'failed' | 'unconfirmed';

/** A researcher the index offers for a name it could not settle on. */
export interface PersonCandidate {
  id: string;
  name: string;
  /** OpenAlex's hint: the last known institution. */
  hint: string | null;
  works: number;
  citations: number;
}

export interface InstitutionCandidate {
  id: string;
  name: string;
  /** OpenAlex's hint: the city and country. */
  hint: string | null;
  works: number;
}

/**
 * One thing the search recognised in the query. `kind` and `status` are codes the page words; `value` is a proper
 * noun from the index or a canonical value ('2020-', '2015-2020', 'review', 'cited', '1'), shown as is.
 *
 *  - 'applied': a filter on the answer.
 *  - 'recognised': confirmed by the index but not applied (the answer fell back to the words as typed).
 *  - 'keyword': kept in the searched words (a document type the joined list cannot filter on).
 *  - 'ambiguous': the index has several matches; `candidates` lists them and none is applied.
 *  - 'unmatched': the index has no match; never applied.
 */
export interface Understood {
  kind: 'institution' | 'person' | 'venue' | 'field' | 'years' | 'type' | 'oa' | 'sort' | 'topic';
  status: 'applied' | 'recognised' | 'keyword' | 'ambiguous' | 'unmatched';
  /** The reader's words for it, when it came from the query. */
  text: string | null;
  value: string;
  /** The index's id (`I…`, `A…`, `S…`) or the field id, when there is one. */
  id: string | null;
  /** 'coauthor': the second person of a lab question; the papers are those written with the head. */
  role?: 'head' | 'author' | 'coauthor';
  from: 'query' | 'param';
}

/** A name the index could not confirm, with what it offers instead (never applied without the reader choosing). */
export interface Unmatched {
  kind: 'person' | 'institution' | 'venue';
  text: string;
  /**
   * 'none': the index has nothing by this name. 'several': it has more than one. 'not-at-institution': only elsewhere.
   * 'unknown-id': the address names an id (`institution`, `author`, `venue`) the index does not know; `text` is the id.
   */
  reason: 'none' | 'several' | 'not-at-institution' | 'unknown-id';
  people?: PersonCandidate[];
  institutions?: InstitutionCandidate[];
}

/** A filter the reader may add: the query names it, but nothing cued it, so it is offered and not applied. */
export interface FilterSuggestion {
  kind: 'institution';
  id: string;
  name: string;
  text: string;
}

/** The filters applied to `search`, with labels. `inferred` names those the reading set (not a request parameter). */
export interface AppliedFilters {
  /** The words searched ('' for a list with no words). */
  q: string;
  institution: InstitutionRef | null;
  author: { id: string; name: string } | null;
  /** A second researcher every paper is also by. Absent or null when the question names one person or none. */
  coauthor?: { id: string; name: string } | null;
  venue: { id: string; name: string } | null;
  field: FieldRef | null;
  from: number | null;
  to: number | null;
  /** 'any', or the type applied. 'review' only where OpenAlex answered. */
  type: FindType | 'any';
  oa: boolean;
  sort: WorkSort;
  source: SearchSource;
  inferred: FilterKey[];
}

/** 'index': OpenAlex counted every matching work. 'results': counted over the rows of this answer only. */
export type FacetScope = 'index' | 'results';

export interface Facets {
  years: { scope: FacetScope; values: YearCount[] };
  /** OpenAlex's own type names (`article`, `review`, `preprint`, `book-chapter`…). */
  types: { scope: FacetScope; values: { type: string; count: number }[] };
  fields: { scope: FacetScope; values: { field: FieldRef; count: number }[] };
  openAccess: { scope: FacetScope; open: number; closed: number } | null;
  /** Institutions on the bylines, for a researcher's list; empty where one request does not give them. */
  institutions: { scope: FacetScope; values: { id: string; name: string; count: number }[] };
}

/** A co-author who publishes with the head from the same institution (`LabAnswer.counted`). Not a statement of lab membership. */
export interface LabCoauthor {
  id: string;
  name: string;
  orcid: string | null;
  /** Papers with the head, among those counted, on which this person's byline is at the same institution. */
  papers: number;
  /** The most recent of those papers' years. */
  lastYear: number | null;
}

/**
 * A lab, as far as the index can tell it: its head, and the people who publish with the head from the same place.
 * OpenAlex has no record of lab membership, so `coauthors` is co-authorship at an institution and the page must say
 * so.
 */
export interface LabAnswer {
  head: Researcher;
  /** The institution the reader named, which the papers are filtered to. Null when they named none. */
  institution: InstitutionRef | null;
  /**
   * Who was counted as a co-author. 'institution': those whose byline on a paper names `institution` or a part of
   * it. 'shared-affiliation': no institution was named, so those whose byline on a paper names an institution the
   * head's own byline on that paper names.
   */
  counted: 'institution' | 'shared-affiliation';
  coauthors: LabCoauthor[];
  /** The co-authors were counted over `papers` of the head's `total` papers in the list, taken in `sort` order. */
  basis: { papers: number; total: number; sort: WorkSort };
}

export interface FindResponse {
  /**
   * How the papers were found. 'identifier': the query was a DOI, id or ORCID (`search.resolved`). 'keyword': the
   * joined list or the chosen index, as `/api/research/search`. 'index': an OpenAlex list filtered by the resolved
   * entities. 'top': that list could not be fetched (the credit gate is closed), so these are its free top ten by
   * title match, and `search.until` says when the full list is back.
   */
  mode: 'identifier' | 'keyword' | 'index' | 'top';
  reading: FindReading;
  readBy: ReadBy;
  model: ModelUse;
  understood: Understood[];
  unmatched: Unmatched[];
  suggestions: FilterSuggestion[];
  filters: AppliedFilters;
  /** Researchers the query names: a lab's head, the author filtered by, or exact name matches for a short query. */
  people: ResearcherSummary[];
  lab: LabAnswer | null;
  /** The papers (or researchers, for `kind=authors`), in the shape `/api/research/search` answers. */
  search: SearchResponse;
  facets: Facets;
}
