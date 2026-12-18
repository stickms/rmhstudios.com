/**
 * What hangs in the room, as data and words: the six sections with their record sheets, the row under the ring and
 * the words painted on the wall. One hook, read by the room (Room.tsx) for the picture and by the home document
 * (SiloHome.tsx) for the same sheets as links, so the two never disagree.
 *
 * The wall repeats the list pages (room-routes.ts, `wall`): the Search stack shows the first results of the last
 * question, Fields the papers of the last field opened, the Register the works of the last researcher. Those lists
 * are read from the query cache the pages themselves fill (`enabled: false`): this hook never asks for them.
 *
 * Cost: the pulse comes with the home route's loader; the register and the library are asked for once, on idle.
 */
import { useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { findQueryOptions } from '@/lib/rmh-research/find.queries';
import { libraryPageQueryOptions } from '@/lib/rmh-research/library.queries';
import {
  fieldFeedQueryOptions,
  pulseQueryOptions,
  registerQueryOptions,
  researcherWorksQueryOptions,
  searchQueryOptions,
} from '@/lib/rmh-research/scholar.queries';
import { useFieldNames } from '../labels';
import { formatFigure } from '../notation';
import type { SectionId } from '../page-keys';
import { useBrowserKeeps } from '../SaveControl';
import { useRoom } from './RoomHost';
import {
  belowEntries,
  fieldEntries,
  libraryEntries,
  listEntries,
  readerEntries,
  registerEntries,
  rindexEntries,
  searchEntries,
  SILO_LIST,
  SILO_SECTIONS,
  type SearchAnswer,
  type SiloEntry,
  type SiloWords,
} from './silo-data';
import type { SiloDecal, SiloSection } from './silo-types';

/** A painted word and where it leads: the places the bar's Light, Motion and account links led. */
export type SiloDecalLink = SiloDecal & { href: string };

export interface SiloContent {
  siteName: string;
  sectionName: Record<SectionId, string>;
  sectionLine: Record<SectionId, string>;
  words: SiloWords;
  /** One list per section, in `SILO_SECTIONS` order. */
  entries: SiloEntry[][];
  below: SiloEntry[];
  sections: SiloSection[];
  decals: SiloDecalLink[];
  /** The question the Search stack is answering, or null while it shows the pulse. */
  asked: string | null;
  fig(n: number): string;
  /** Ask for the register and the library now (the reader went looking). */
  wake(): void;
}

export function useSiloContent(): SiloContent {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { data: session } = useSession();
  const signedIn = !!session;
  const names = useFieldNames();
  const { echo } = useRoom();
  const [lazy, setLazy] = useState(false);

  // ── data ──
  const pulse = useQuery(pulseQueryOptions());
  const register = useQuery({ ...registerQueryOptions(undefined, 1), enabled: lazy });
  const library = useQuery({ ...libraryPageQueryOptions({ limit: SILO_LIST }), enabled: lazy && signedIn });
  const keeps = useBrowserKeeps();
  // What the list pages have already loaded, read where they left it. Nothing here sends a request.
  const asked = echo.search ?? { q: '' };
  const found = useQuery({ ...findQueryOptions(asked), enabled: false });
  const searched = useQuery({ ...searchQueryOptions(asked), enabled: false });
  const fieldFeed = useQuery({ ...fieldFeedQueryOptions(echo.field ?? ''), enabled: false });
  const authorWorks = useQuery({ ...researcherWorksQueryOptions(echo.author ?? '', 1, 'cited'), enabled: false });

  useEffect(() => {
    const ric = typeof window.requestIdleCallback === 'function';
    const id = ric ? window.requestIdleCallback(() => setLazy(true), { timeout: 3000 }) : window.setTimeout(() => setLazy(true), 1200);
    return () => {
      if (ric) window.cancelIdleCallback(id);
      else window.clearTimeout(id);
    };
  }, []);

  // ── words ──
  const fig = (n: number) => formatFigure(n, i18n.language);
  const sectionName: Record<SectionId, string> = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('rr-nav-register', { defaultValue: 'Register' }),
    reports: t('rr-nav-rindex', { defaultValue: 'r-index' }),
    reader: t('rr-nav-reader', { defaultValue: 'Reader' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  const sectionLine: Record<SectionId, string> = {
    search: t('rr-silo-line-search', { defaultValue: 'Papers and researchers in every field' }),
    fields: t('rr-fl-h1', { defaultValue: '26 fields in four domains' }),
    register: t('rr-silo-line-register', { defaultValue: 'Researchers with a measured r-index' }),
    reports: t('rr-silo-line-rindex', { defaultValue: 'How far a researcher’s work travelled' }),
    reader: t('rr-silo-line-reader', { defaultValue: 'Papers free to read on this site' }),
    library: t('rr-silo-line-library', { defaultValue: 'The papers you keep' }),
  };
  const words: SiloWords = {
    paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
    researcher: t('rr-rg-name', { defaultValue: 'Researcher' }),
    field: t('rr-cp-field-label', { defaultValue: 'Field' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    report: t('rr-silo-kind-report', { defaultValue: 'Report' }),
    search: sectionName.search,
    rindex: sectionName.reports,
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    etAl: t('rr-et-al', { defaultValue: 'et al.' }),
    nothing: t('rr-sr-none', { defaultValue: 'Nothing matched.' }),
    failed: t('rr-sx-error', { defaultValue: 'The index did not answer. Nothing is cached for this question.' }),
    summary: t('rr-silo-summary', { defaultValue: 'Summary' }),
    noSummary: t('rr-wk-no-abstract', { defaultValue: 'The sources hold no abstract for this paper.' }),
    authors: t('rr-pi-authors', { defaultValue: 'Authors' }),
    topics: t('rr-wk-topics', { defaultValue: 'Topics' }),
    openPaper: t('rr-silo-open-paper', { defaultValue: 'Open paper' }),
    readHere: t('rr-xrow-read', { defaultValue: 'Read here' }),
    keep: t('rr-keep', { defaultValue: 'Keep' }),
    kept: t('rr-keep-kept-word', { defaultValue: 'Kept' }),
    // The sentences the sources' terms ask for, as the sheet's foot writes them on every other page.
    sourcesNote: [
      t('rr-foot-data-2', {
        defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
      }),
      t('rr-credit-ncbi', { defaultValue: 'PubMed records come from the U.S. National Library of Medicine.' }),
      t('rr-credit-arxiv', { defaultValue: 'Thank you to arXiv for use of its open access interoperability.' }),
    ].join(' '),
    pageName: {
      search: t('rr-sr-title', { defaultValue: 'Search the index' }),
      fields: sectionLine.fields,
      register: t('rr-rg-h1', { defaultValue: 'The register' }),
      reports: t('rr-rx-h1', { defaultValue: 'The r-index' }),
      reader: t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' }),
      library: t('rr-lib-title', { defaultValue: 'Library' }),
      topics: t('rr-tp-h', { defaultValue: 'Papers on a topic' }),
      sources: t('rr-sources-title', { defaultValue: 'Where the data comes from' }),
      credits: t('rr-cr-title', { defaultValue: 'What others made' }),
      psychology: t('rr-nav-psychology', { defaultValue: 'Psychology' }),
      'feature-leak': t('rr-foot-leak', { defaultValue: 'The feature leak' }),
      optimization: t('rr-foot-speed', { defaultValue: 'Speed and optimization' }),
    },
    fieldName: (id) => names.field(id),
    articles: (count) =>
      t('rr-silo-articles', { defaultValue_one: '{{n}} article', defaultValue: '{{n}} articles', count, n: fig(count) }),
    rValue: (r) => t('rr-silo-r-value', { defaultValue: 'r = {{r}}', r: fig(r) }),
    allResults: (q) => t('rr-silo-all-results', { defaultValue: 'All results for {{q}}', q }),
  };
  // The name: the document's h1, and the paint on the room's wall.
  const siteName = t('lk-crumb-home', { defaultValue: 'RMH Research' });

  // ── the room's contents ──
  const answerData = echo.search ? (found.data?.search ?? searched.data ?? null) : null;
  const answer: SearchAnswer | null = echo.search && answerData ? { q: echo.search.q, data: answerData, failed: false } : null;
  const fieldPapers = echo.field ? fieldFeed.data?.results : undefined;
  const works = echo.author ? authorWorks.data?.results : undefined;
  const lists: Record<SectionId, SiloEntry[]> = {
    search: searchEntries(pulse.data, answer, words),
    fields: fieldPapers?.length ? listEntries('fields', fieldPapers, words) : fieldEntries(pulse.data, words),
    register: works?.length ? listEntries('register', works, words) : registerEntries(register.data?.entries, words),
    reports: rindexEntries(register.data?.entries, words),
    reader: readerEntries(pulse.data, words),
    library: libraryEntries(signedIn ? (library.data ? { saved: library.data.items } : null) : { keeps }, words),
  };
  const entries = SILO_SECTIONS.map((id) => lists[id]);
  const below = belowEntries(words);
  const sections: SiloSection[] = SILO_SECTIONS.map((id, i) => ({
    id,
    name: sectionName[id],
    line: sectionLine[id],
    records: (entries[i] ?? []).map((e) => e.record),
  }));

  const appearance = '/settings/appearance';
  const decals: SiloDecalLink[] = [
    { id: 'light', text: t('rr-head-light', { defaultValue: 'Light' }), href: appearance },
    { id: 'motion', text: t('rr-head-motion', { defaultValue: 'Motion' }), href: appearance },
    signedIn
      ? { id: 'account', text: t('rr-silo-account', { defaultValue: 'Account' }), href: '/settings' }
      : { id: 'account', text: t('rr-sign-in', { defaultValue: 'Sign in' }), href: `/login?callbackURL=${encodeURIComponent('/rmh-research')}` },
    { id: 'studio', text: t('rr-silo-studio', { defaultValue: 'RMH Studios' }), href: '/' },
  ];

  return { siteName, sectionName, sectionLine, words, entries, below, sections, decals, asked: answer?.q ?? null, fig, wake: () => setLazy(true) };
}
