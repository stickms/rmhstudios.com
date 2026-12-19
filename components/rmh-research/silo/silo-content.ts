/**
 * What the room's words and the lobby are, as data: the lobby as a place (five places and the pulse's papers), the
 * sheets held lately, the words of every sheet and the words painted on the wall. One hook, read by the room (Room.tsx)
 * for the picture and by the home document (SiloHome.tsx) for the same sheets as links, so the two never disagree. The
 * place of every other list is published by its own page (`usePublishPlace`, RoomHost.tsx), which reads the words here
 * with `quiet` (no request).
 *
 * Cost: the pulse comes with the home route's loader and is the only request this hook may make. The sheets held lately
 * are read from this browser's storage and cost no request.
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useThemeStore } from '@/stores/themeStore';
import { useSession } from '@/components/Providers';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { useFieldNames } from '../labels';
import { formatFigure } from '../paper/figures';
import { useLately } from '../paper/lately';
import type { SectionId } from '../page-keys';
import { latelyEntries, lobbyPlace, type SiloEntry, type SiloWords } from './silo-data';
import type { Place, SiloDecal } from './silo-types';

/** A painted word and where it leads: the places the bar's Light, Motion and account links led. */
export type SiloDecalLink = SiloDecal & { href: string };

export interface SiloContent {
  siteName: string;
  sectionName: Record<SectionId, string>;
  sectionLine: Record<SectionId, string>;
  words: SiloWords;
  /** The sheets held lately, newest first: they fill the way back under the eye, and the document's "Lately". */
  below: SiloEntry[];
  /** The lobby as a place: five places and the pulse's papers. */
  lobby: Place;
  decals: SiloDecalLink[];
  fig(n: number): string;
}

/**
 * `quiet`: send no request, only read what the pages have already put in the cache (the places that need only the words).
 */
export function useSiloContent(opts?: { quiet?: boolean }): SiloContent {
  const quiet = !!opts?.quiet;
  const { t, i18n } = useTranslation('c-rmh-research');
  const { data: session } = useSession();
  const signedIn = !!session;
  const names = useFieldNames();
  const style = useThemeStore((s) => s.style);
  const motion = useThemeStore((s) => s.jellyMotion);

  // ── data ──
  const pulse = useQuery({ ...pulseQueryOptions(), ...(quiet ? { enabled: false } : {}) });
  const lately = useLately();

  // ── words ──
  const fig = (n: number) => formatFigure(n, i18n.language);
  const sectionName: Record<SectionId, string> = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('pp-nav-register', { defaultValue: 'Researchers' }),
    reports: t('pp-nav-reports', { defaultValue: 'Reports' }),
    reader: t('pp-nav-reader', { defaultValue: 'Free to read' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  const sectionLine: Record<SectionId, string> = {
    search: t('rr-silo-line-search', { defaultValue: 'Papers and researchers in every field' }),
    fields: t('rr-fl-h1', { defaultValue: '26 fields in four domains' }),
    register: t('pp-silo-line-register', { defaultValue: 'People and how far their work travelled' }),
    reports: t('pp-pl-reports-line', { defaultValue: 'Three reports, and the sources they stand on' }),
    reader: t('pp-silo-line-reader', { defaultValue: 'Papers you can read here' }),
    library: t('rr-silo-line-library', { defaultValue: 'The papers you keep' }),
  };
  const words: SiloWords = {
    paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
    researcher: t('rr-rg-name', { defaultValue: 'Researcher' }),
    field: t('rr-cp-field-label', { defaultValue: 'Field' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    report: t('rr-silo-kind-report', { defaultValue: 'Report' }),
    search: sectionName.search,
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    etAl: t('rr-et-al', { defaultValue: 'et al.' }),
    pageName: {
      reports: sectionName.reports,
      search: t('pp-pl-search-title', { defaultValue: 'Search' }),
      fields: sectionLine.fields,
      register: sectionName.register,
      reader: t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' }),
      library: t('rr-save-title', { defaultValue: 'Your library' }),
      topics: t('rr-wk-topics', { defaultValue: 'Topics' }),
      'rindex-method': t('rr-rx-h1', { defaultValue: 'The r-index' }),
      sources: t('pp-foot-sources-credits', { defaultValue: 'Sources and credits' }),
      psychology: t('rr-nav-psychology', { defaultValue: 'Psychology' }),
      'feature-leak': t('rr-foot-leak', { defaultValue: 'The feature leak' }),
      optimization: t('rr-foot-speed', { defaultValue: 'Speed and optimization' }),
    },
    fieldName: (id) => names.field(id),
  };
  // The name: the document's h1, and the paint on the room's wall.
  const siteName = t('lk-crumb-home', { defaultValue: 'RMH Research' });

  // ── the room's contents ──
  const below = latelyEntries(lately);
  const appearance = '/settings/appearance';
  const decals: SiloDecalLink[] = [
    // Light and Motion are switches: the paint says the setting in force, and a click turns it (Room.tsx `onDecal`)
    {
      id: 'light',
      text: `${t('rr-head-light', { defaultValue: 'Light' })} ${style === 'graphite' ? t('rr-head-night', { defaultValue: 'Night' }) : t('rr-head-day', { defaultValue: 'Day' })}`,
      href: appearance,
    },
    {
      id: 'motion',
      text: `${t('rr-head-motion', { defaultValue: 'Motion' })} ${motion === 'still' ? t('rr-head-still', { defaultValue: 'Still' }) : t('rr-head-moving', { defaultValue: 'Moving' })}`,
      href: appearance,
    },
    signedIn
      ? { id: 'account', text: t('rr-silo-account', { defaultValue: 'Account' }), href: '/settings' }
      : { id: 'account', text: t('rr-sign-in', { defaultValue: 'Sign in' }), href: `/login?callbackURL=${encodeURIComponent('/rmh-research')}` },
    { id: 'studio', text: t('rr-silo-studio', { defaultValue: 'RMH Studios' }), href: '/' },
  ];

  const lobby = lobbyPlace(
    pulse.data,
    words,
    (['fields', 'register', 'reports', 'reader', 'library'] as const).map((page) => ({ page, name: sectionName[page], line: sectionLine[page] })),
    { title: siteName, next: { href: '/rmh-research/fields', title: sectionName.fields } },
  );
  return { siteName, sectionName, sectionLine, words, below, lobby, decals, fig };
}
