/**
 * The facts a citation is built from, cut from a paper as the sources gave it. Client-safe and plain JSON, so the
 * saved library can keep one per paper (`ResearchSavedWork.citation`) and export it without asking the sources again.
 * The formatters are in `cite.ts`.
 */
import type { Biblio, Work, WorkIds, WorkSummary } from './scholar/types';

/** Authors kept per record: enough for every style's own cut-off (APA lists 20, Vancouver 6, BibTeX all). */
export const CITE_MAX_AUTHORS = 100;

export interface CiteRecord {
  /** The site's id for the paper: OpenAlex `W…`, or `pmid:…`. */
  id: string;
  title: string;
  /** Names as the source wrote them, in byline order. */
  authors: string[];
  /** True when the byline had more names than `CITE_MAX_AUTHORS`. */
  moreAuthors: boolean;
  year: number | null;
  /** ISO date, when the source gives one. */
  date: string | null;
  /** The source's work type, such as `article`, `review`, `preprint`, `book-chapter`. */
  type: string | null;
  /** Journal, conference or repository. */
  venue: string | null;
  publisher: string | null;
  biblio: Biblio;
  ids: WorkIds;
  /** The page a reader of the citation should open: the DOI when there is one, else the landing page. */
  url: string | null;
}

export function toCiteRecord(work: Work): CiteRecord {
  const authors = work.authors.map((a) => a.name.trim()).filter(Boolean);
  return {
    id: work.id,
    title: work.title,
    authors: authors.slice(0, CITE_MAX_AUTHORS),
    moreAuthors: work.moreAuthors || authors.length > CITE_MAX_AUTHORS,
    year: work.year,
    date: work.date,
    type: work.type,
    venue: work.venue,
    publisher: work.publisher,
    biblio: work.biblio,
    ids: work.ids,
    url: work.ids.doi ? `https://doi.org/${work.ids.doi}` : work.locations.landingUrl,
  };
}

const NO_BIBLIO: Biblio = { volume: null, issue: null, firstPage: null, lastPage: null };

/**
 * A citation record from a result row. A row carries no volume, pages or publisher, so those are empty and the styles
 * leave them out; everything else is the row's own. Used by the compact Cite on a result and by Cite these 20.
 */
export function summaryToCiteRecord(work: WorkSummary): CiteRecord {
  const authors = work.authors.map((a) => a.name.trim()).filter(Boolean);
  return {
    id: work.id,
    title: work.title,
    authors: authors.slice(0, CITE_MAX_AUTHORS),
    moreAuthors: work.moreAuthors || authors.length > CITE_MAX_AUTHORS,
    year: work.year,
    date: work.date,
    type: work.type,
    venue: work.venue,
    publisher: null,
    biblio: NO_BIBLIO,
    ids: work.ids,
    url: work.ids.doi ? `https://doi.org/${work.ids.doi}` : work.locations.landingUrl,
  };
}
