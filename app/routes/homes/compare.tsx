/**
 * `/homes/compare?ids=a,b,c` — up to four of your saved homes side by side (s12 10).
 *
 * The choice lives in the URL as one comma-separated parameter, so a comparison survives a reload and a tab switch.
 * Only your own saved listings load; an id that is not in your saved homes is dropped with one line. The place that
 * distances are measured to, the unit and your budget (the affordability profile) stay on this device.
 */
import { useCallback, useEffect, useMemo, useState } from 'react';
import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import compareCss from '@/components/homes/pages/compare.css?url';
import fontsCss from '@/app/fonts/homes-compare.css?url';
import splineMonoLatin from '@/app/fonts/vendor/@fontsource-variable/spline-sans-mono/files/spline-sans-mono-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { useSession } from '@/components/Providers';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { CompareTable } from '@/components/homes/CompareTable';
import { LocationSearch, type HomesPlace } from '@/components/homes/LocationSearch';
import { apiQuery } from '@/lib/contract/client';
import { loadIncomeProfile, DEFAULT_INCOME_PROFILE, type IncomeProfile } from '@/lib/homes/affordability';
import { winnersByColumn, type Trait } from '@/lib/homes/compare-sheet';
import { buildComparison, compareIdsParam, parseCompareIds, MAX_COMPARE } from '@/lib/homes/compare';
import { compareHomeFavoritesApi } from '@/lib/homes/compare.contract';
import {
  DEFAULT_COMPARE_PREFS,
  readComparePrefs,
  writeComparePrefs,
  type ComparePrefs,
} from '@/lib/homes/compare-place';
import type { DistanceUnit } from '@/lib/homes/distance';

export interface CompareSearch {
  ids?: string;
}

export const Route = createFileRoute('/homes/compare')({
  head: () => ({
    meta: [{ title: 'RMHHomes — Compare saved homes' }, { name: 'robots', content: 'noindex' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(splineMonoLatin), { rel: 'stylesheet', href: compareCss }],
  }),
  validateSearch: (search: Record<string, unknown>): CompareSearch =>
    typeof search.ids === 'string' && search.ids.length > 0 ? { ids: search.ids.slice(0, 1000) } : {},
  component: HomesComparePage,
});

function HomesComparePage() {
  const { t, i18n } = useTranslation('homes-compare');
  const lf = useLocaleFormat();
  const { data: session, isPending } = useSession();
  const { ids: idsParam } = Route.useSearch();
  const navigate = useNavigate();
  const refusalText = useRefusalText();

  const parsed = useMemo(() => parseCompareIds(idsParam), [idsParam]);

  // Device-only choices are read after mount so the server and first client render agree.
  const [prefs, setPrefs] = useState<ComparePrefs>(DEFAULT_COMPARE_PREFS);
  const [profile, setProfile] = useState<IncomeProfile>(DEFAULT_INCOME_PROFILE);
  const [placeQuery, setPlaceQuery] = useState('');
  useEffect(() => {
    const stored = readComparePrefs();
    setPrefs(stored);
    setPlaceQuery(stored.place?.label ?? '');
    setProfile(loadIncomeProfile());
  }, []);

  const query = useQuery({
    ...apiQuery(compareHomeFavoritesApi, { query: { ids: parsed.ids.join(',') } }),
    enabled: Boolean(session) && parsed.ids.length > 0,
    retry: false,
  });

  const choosePlace = useCallback(
    (place: HomesPlace) => {
      const next: ComparePrefs = { ...prefs, place: { label: place.label, lat: place.lat, lng: place.lng } };
      setPrefs(next);
      writeComparePrefs(next);
    },
    [prefs],
  );
  const clearPlace = useCallback(() => {
    const next: ComparePrefs = { ...prefs, place: null };
    setPrefs(next);
    setPlaceQuery('');
    writeComparePrefs(next);
  }, [prefs]);
  const chooseUnit = useCallback(
    (unit: string) => {
      const next: ComparePrefs = { ...prefs, unit: unit === 'km' ? 'km' : 'mi' };
      setPrefs(next);
      writeComparePrefs(next);
    },
    [prefs],
  );
  const removeColumn = useCallback(
    (id: string) => {
      const rest = parsed.ids.filter((x) => x !== id);
      void navigate({
        to: '/homes/compare',
        search: rest.length > 0 ? { ids: compareIdsParam(rest) } : {},
        replace: true,
      });
    },
    [navigate, parsed.ids],
  );

  const model = useMemo(
    () =>
      query.data
        ? buildComparison({
            listings: query.data.listings,
            changes: query.data.changes,
            notes: query.data.notes,
            place: prefs.place,
            profile,
          })
        : null,
    [query.data, prefs.place, profile],
  );

  const unitTabs: TabItem[] = [
    { id: 'mi', label: t('unit-mi', { defaultValue: 'Miles' }) },
    { id: 'km', label: t('unit-km', { defaultValue: 'Kilometres' }) },
  ];
  // The place field and the unit tabs need no data, so they render from the first frame, session pending included.
  const toolbar = (
    <div className="cs-tools">
      <div className="cs-place">
        <p className="cs-label">{t('place-label', { defaultValue: 'Measure distance to' })}</p>
        <LocationSearch
          value={placeQuery}
          onQueryChange={(q) => {
            setPlaceQuery(q);
            if (q === '' && prefs.place) clearPlace();
          }}
          onSelect={choosePlace}
          placeholder={t('place-placeholder', { defaultValue: 'Work, school or an address' })}
        />
        <p className="cs-hint">
          {t('place-hint', {
            defaultValue: 'Straight-line distance, not travel time. The place stays on this device.',
          })}
        </p>
      </div>
      {/* The strip sizes to its two tabs, so the place field keeps the rest of the row on wide screens. */}
      <div className="cs-unit">
        <Tabs
          tabs={unitTabs}
          value={prefs.unit}
          onChange={chooseUnit}
          size="sm"
          aria-label={t('unit-label', { defaultValue: 'Distance unit' })}
        />
      </div>
    </div>
  );
  const count = model?.columns.length ?? 0;
  const [today, setToday] = useState('');
  useEffect(() => {
    setToday(lf.date(new Date(), { day: 'numeric', month: 'short', year: 'numeric' }));
  }, [lf]);

  const summary = useMemo(() => {
    if (!model || model.columns.length < 2) return null;
    const words: Record<Trait, string> = {
      cheapest: t('trait-cheapest', { defaultValue: 'cheapest' }),
      'per-sqft': t('trait-per-sqft', { defaultValue: 'lowest per square foot' }),
      largest: t('trait-largest', { defaultValue: 'largest' }),
      nearest: prefs.place ? t('trait-nearest-to', { defaultValue: 'nearest to {{place}}', place: prefs.place.label }) : t('trait-nearest', { defaultValue: 'nearest' }),
    };
    let list: Intl.ListFormat | null = null;
    try {
      list = new Intl.ListFormat(i18n.language || 'en', { style: 'long', type: 'conjunction' });
    } catch {
      list = null;
    }
    const lines = winnersByColumn(model).flatMap((traits, i) =>
      traits.length === 0
        ? []
        : [t('win-line', { defaultValue: 'Home {{n}} is {{traits}}', n: i + 1, traits: list ? list.format(traits.map((x) => words[x])) : traits.map((x) => words[x]).join(', ') })],
    );
    return lines.length > 0 ? `${lines.join('; ')}.` : null;
  }, [model, prefs.place, t, i18n.language]);

  const sheetLine = (
    <p className="cs-sheetline" suppressHydrationWarning>
      {t('sheet-line', {
        defaultValue_one: 'Specification, {{count}} home, {{date}}',
        defaultValue_other: 'Specification, {{count}} homes, {{date}}',
        defaultValue: 'Specification, {{count}} homes, {{date}}',
        count,
        date: today || '…',
      })}
    </p>
  );

  const signInTo = `/homes/compare${idsParam ? `?ids=${encodeURIComponent(idsParam)}` : ''}`;
  const toSaved = (
    <Link to="/homes/manage" search={{ tab: 'saved' }} className="cs-btn">
      {t('choose-homes', { defaultValue: 'Choose saved homes' })}
    </Link>
  );

  /** The sheet's own zero states: a ghost sheet of grey bars with the message set on top of it. */
  const ghost = (heading: string, text?: string, action?: React.ReactNode, busy = false) => (
    <div className="cs-ghostwrap" role={busy ? 'status' : undefined} aria-label={busy ? t('table-loading', { defaultValue: 'Loading your comparison' }) : undefined}>
      <GhostSheet columns={Math.max(2, Math.min(parsed.ids.length || 3, MAX_COMPARE))} />
      {!busy && (
        <div className="cs-prompt">
          <h2>{heading}</h2>
          {text && <p>{text}</p>}
          {action && <div className="cs-prompt-act">{action}</div>}
        </div>
      )}
    </div>
  );

  let body: React.ReactNode;
  if (isPending) {
    body = parsed.ids.length > 0 ? ghost('', undefined, undefined, true) : null;
  } else if (!session) {
    body = ghost(
      t('signed-out', { defaultValue: 'Sign in to compare your saved homes.' }),
      undefined,
      <Link to="/login" search={{ callbackURL: signInTo }} className="cs-btn">
        {t('sign-in', { defaultValue: 'Sign in' })}
      </Link>,
    );
  } else if (parsed.ids.length === 0) {
    body = ghost(
      t('empty-title', { defaultValue: 'Nothing to compare yet' }),
      t('empty-desc', { defaultValue: 'Tick up to {{max}} homes on your Saved tab, then choose Compare.', max: MAX_COMPARE }),
      toSaved,
    );
  } else if (query.isPending) {
    body = ghost('', undefined, undefined, true);
  } else if (query.isError) {
    body = ghost(
      refusalText.maybe(query.error) ?? t('error-title', { defaultValue: 'Could not load your comparison' }),
      undefined,
      parsed.tooMany ? (
        toSaved
      ) : (
        <Button type="button" className="cs-btn" onClick={() => void query.refetch()}>
          {t('retry', { defaultValue: 'Try again' })}
        </Button>
      ),
    );
  } else if (model && model.columns.length === 0) {
    body = ghost(
      t('none-saved-title', { defaultValue: 'None of these are in your saved homes' }),
      t('none-saved-desc', { defaultValue: 'Save a home first, then compare it here.' }),
      toSaved,
    );
  } else if (model) {
    const missing = query.data?.missing ?? 0;
    body = (
      <div className="cs-arrive">
        {missing > 0 && (
          <p className="cs-missing" role="status">
            {t('missing', {
              defaultValue_one: '{{count}} listing is not in your saved homes',
              defaultValue_other: '{{count}} listings are not in your saved homes',
              defaultValue: '{{count}} listings are not in your saved homes',
              count: missing,
            })}
          </p>
        )}
        <CompareTable model={model} unit={prefs.unit as DistanceUnit} placeLabel={prefs.place?.label} onRemove={removeColumn} />
      </div>
    );
  }

  return (
    <div className="hm-page hm-p-compare cs-page">
      <div className="cs-in">
        {sheetLine}
        <h1 className="cs-headline">{summary ?? t('page-title', { defaultValue: 'Compare saved homes' })}</h1>
        {toolbar}
        {body}
      </div>
    </div>
  );
}

/** The ghost of a sheet: a header band and ruled rows of grey bars, behind the sign-in or empty message. */
function GhostSheet({ columns }: { columns: number }) {
  return (
    <div className="cs-ghost" aria-hidden="true" style={{ ['--n' as string]: columns }}>
      <div className="cs-g-row cs-g-head">
        <span />
        {Array.from({ length: columns }, (_, i) => (
          <span key={i} className="cs-g-photo" />
        ))}
      </div>
      {Array.from({ length: 7 }, (_, r) => (
        <div key={r} className="cs-g-row">
          <span className="cs-g-label" />
          {Array.from({ length: columns }, (_, i) => (
            <span key={i} className="cs-g-cell">
              <i style={{ width: `${30 + ((r * 37 + i * 23) % 60)}%` }} />
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}
