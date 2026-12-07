/**
 * RMHHomes, /homes: the county plat sheet. The map is the page; the legend sheet at the start edge is the search (a
 * location, All/Rent/Buy, the lot-type legend as filters, the price ruler, the numbered lots); a title-block strip
 * along the map's foot holds the count, the median and Watch. Below 1024px the sheet is a bottom sheet with three
 * detents. Filters mirror to the URL (`lib/homes/query.ts`); the sheet's list is the map's equivalent for keyboard and
 * screen reader. The grid view swaps the map for a grid of cards.
 */
import { ArrivalSuspense } from '@/components/ui/arrive';
import { lazy, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ChevronLeft, ChevronRight, Search } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/Providers';
import { Select } from '@/components/ui/select';
import { Slider } from '@/components/ui/slider';
import { Checkbox } from '@/components/ui/checkbox';
import { LocationSearch, type HomesPlace } from '@/components/homes/LocationSearch';
import { ListingGrid } from '@/components/homes/ListingGrid';
import { WatchButton } from '@/components/homes/WatchButton';
import { FavoriteButton } from '@/components/homes/FavoriteButton';
import { api } from '@/lib/contract/client';
import { browseHomeListingsApi } from '@/lib/homes/homes.contract';
import { parseFilters, serializeFilters } from '@/lib/homes/query';
import { formatBaths, formatBeds, formatLocation, formatPrice, formatSqft, propertyTypeLabel } from '@/lib/homes/format';
import { LOT_CODES } from '@/lib/homes/lot';
import { buildRuler, compactPrice } from '@/lib/homes/plat';
import {
  DEFAULT_FILTERS,
  PROPERTY_TYPES,
  type Listing,
  type ListingType,
  type SearchCenter,
  type SearchFilters,
  type SortOrder,
} from '@/lib/homes/types';
import { PriceRuler } from './PriceRuler';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';
import type { PlatView } from './PlatMap';

// MapLibre is heavy and only this page and the listing page draw a map: its chunk loads with the page, not the site.
const PlatMap = lazy(() => import('./PlatMap'));

type Detent = 'peek' | 'half' | 'full';
const DETENTS: Detent[] = ['peek', 'half', 'full'];
const BED_OPTIONS = [0, 1, 2, 3, 4];

export function IndexPage() {
  const { t } = useTranslation(['c-homes', 'site']);
  const refusalText = useRefusalText();
  const { data: session } = useSession();

  const [filters, setFilters] = useState<SearchFilters>(DEFAULT_FILTERS);
  const [locationQuery, setLocationQuery] = useState('');
  const [pendingPlace, setPendingPlace] = useState<HomesPlace | null>(null);
  const [listings, setListings] = useState<Listing[]>([]);
  // The ruler's distribution: the same search without its price range, so the bars outside the range stay on the sheet.
  const [spread, setSpread] = useState<Listing[]>([]);
  const [center, setCenter] = useState<SearchCenter | null>(null);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [searched, setSearched] = useState(false);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [view, setView] = useState<'map' | 'grid'>('map');
  const [detent, setDetent] = useState<Detent>('half');
  const [seen, setSeen] = useState<PlatView | null>(null);
  const [inset, setInset] = useState(0);
  const reqIdRef = useRef(0);

  const runSearch = useCallback(
    async (next: SearchFilters, place: HomesPlace | null) => {
      const effective: SearchFilters = place
        ? { ...next, lat: place.lat, lng: place.lng, location: place.label }
        : { ...next, lat: undefined, lng: undefined };
      const myReq = ++reqIdRef.current;
      setLoading(true);
      setSearched(true);
      try {
        const qs = serializeFilters(effective);
        window.history.replaceState(null, '', `/homes${qs.size ? `?${qs.toString()}` : ''}`);
        const priced = effective.minPrice != null || effective.maxPrice != null;
        const [data, wide] = await Promise.all([
          api(browseHomeListingsApi, { query: Object.fromEntries(qs) }),
          priced
            ? api(browseHomeListingsApi, {
                query: Object.fromEntries(serializeFilters({ ...effective, minPrice: undefined, maxPrice: undefined, page: 1, pageSize: 60 })),
              })
            : Promise.resolve(null),
        ]);
        if (myReq !== reqIdRef.current) return;
        setListings(data.listings ?? []);
        setSpread(wide ? (wide.listings ?? []) : (data.listings ?? []));
        setCenter(data.center ?? null);
        setTotal(data.total ?? 0);
      } catch (err) {
        if (myReq === reqIdRef.current) {
          toast.error(refusalText.maybe(err) ?? t('homes-search-failed', { ns: 'site', defaultValue: 'Search failed' }));
          setListings([]);
        }
      } finally {
        if (myReq === reqIdRef.current) setLoading(false);
      }
    },
    [t, refusalText],
  );

  // Seed from the URL and run the first browse (newest everywhere if there are no filters).
  useEffect(() => {
    const parsed = parseFilters(new URLSearchParams(window.location.search));
    setFilters(parsed);
    setLocationQuery(parsed.location);
    const seedPlace = parsed.lat != null && parsed.lng != null ? { label: parsed.location, lat: parsed.lat, lng: parsed.lng } : null;
    if (seedPlace) setPendingPlace(seedPlace);
    runSearch(parsed, seedPlace);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const applyFilters = useCallback(
    (patch: Partial<SearchFilters>) => {
      setFilters((prev) => {
        const next = { ...prev, ...patch, page: 1 };
        runSearch(next, pendingPlace);
        return next;
      });
    },
    [runSearch, pendingPlace],
  );
  const submitLocation = useCallback(() => {
    const next = { ...filters, location: locationQuery, page: 1 };
    setFilters(next);
    runSearch(next, pendingPlace);
  }, [filters, locationQuery, pendingPlace, runSearch]);
  const onSelectPlace = useCallback(
    (place: HomesPlace) => {
      setPendingPlace(place);
      const next = { ...filters, location: place.label, page: 1 };
      setFilters(next);
      runSearch(next, place);
    },
    [filters, runSearch],
  );
  const goToPage = useCallback(
    (page: number) => {
      const next = { ...filters, page };
      setFilters(next);
      runSearch(next, pendingPlace);
    },
    [filters, pendingPlace, runSearch],
  );
  const onFavoriteChange = useCallback((id: string, favorited: boolean) => {
    setListings((prev) => prev.map((l) => (l.id === id ? { ...l, favorited } : l)));
  }, []);

  const totalPages = Math.max(1, Math.ceil(total / filters.pageSize));
  const lotNumber = useCallback(
    (id: string) => {
      const i = listings.findIndex((l) => l.id === id);
      return (filters.page - 1) * filters.pageSize + Math.max(0, i) + 1;
    },
    [listings, filters.page, filters.pageSize],
  );
  const ruler = useMemo(() => buildRuler(spread.map((l) => l.price)), [spread]);
  const rent = filters.listingType !== 'SALE';
  const selected = selectedId ? listings.find((l) => l.id === selectedId) : undefined;

  const showOnMap = (id: string) => {
    setActiveId(id);
    setSelectedId(id);
    setView('map');
    if (window.matchMedia('(max-width: 1023px)').matches) setDetent('peek');
    window.setTimeout(() => document.querySelector<HTMLElement>(`[data-lot="${id}"]`)?.focus(), 60);
  };

  // Below 1024px the sheet lies over the map: fits keep the lots clear of it.
  useEffect(() => {
    const narrow = window.matchMedia('(max-width: 1023px)').matches;
    const stage = document.querySelector('.ix')?.clientHeight ?? window.innerHeight;
    setInset(narrow ? (detent === 'peek' ? 100 : detent === 'half' ? Math.round(stage * 0.54) : 0) : 0);
  }, [detent]);

  const postLink = session
    ? ({ to: '/homes/submit' } as const)
    : ({ to: '/login', search: { callbackURL: '/homes/submit' } } as const);

  const facts = (
    <TitleFacts
      loading={loading}
      total={total}
      center={center}
      seen={filters.listingType === 'any' ? null : seen}
      filters={filters}
      view={view}
      onView={setView}
    />
  );

  return (
    <div className="hm-page hm-p-index ix" data-view={view} data-detent={detent}>
      <aside className="ix-sheet" aria-label={t('sheet-label', { defaultValue: 'Search and results' })}>
        <SheetGrab detent={detent} onDetent={setDetent}>
          <div className="ix-sheet-peek">{facts}</div>
        </SheetGrab>
        <div className="ix-sheet-body">
          <form
            className="ix-find"
            role="search"
            onSubmit={(e) => {
              e.preventDefault();
              submitLocation();
            }}
          >
            <div className="ix-find-field">
              <LocationSearch
                value={locationQuery}
                onQueryChange={(q) => {
                  setLocationQuery(q);
                  setPendingPlace(null);
                }}
                onSelect={onSelectPlace}
                onSubmit={submitLocation}
              />
            </div>
            <button type="submit" className="ix-find-go" aria-label={t('search', { defaultValue: 'Search' })}>
              <Search aria-hidden />
            </button>
          </form>

          <div className="ix-seg" role="radiogroup" aria-label={t('type-label', { defaultValue: 'Listing type' })}>
            {(['any', 'RENT', 'SALE'] as const).map((id) => (
              <button
                key={id}
                type="button"
                role="radio"
                aria-checked={filters.listingType === id}
                onClick={() => applyFilters({ listingType: id as ListingType | 'any' })}
              >
                {id === 'any' ? t('type-all', { defaultValue: 'All' }) : id === 'RENT' ? t('type-rent', { defaultValue: 'Rent' }) : t('type-buy', { defaultValue: 'Buy' })}
              </button>
            ))}
          </div>

          <fieldset className="ix-legend">
            <legend className="ix-label">{t('legend-title', { defaultValue: 'Built of' })}</legend>
            <div className="ix-legend-chips">
              {PROPERTY_TYPES.filter((p) => p !== 'OTHER').map((type) => {
                const on = filters.propertyTypes.includes(type);
                const code = LOT_CODES[type];
                return (
                  <button
                    key={type}
                    type="button"
                    className="ix-chip"
                    aria-pressed={on}
                    onClick={() => applyFilters({ propertyTypes: on ? filters.propertyTypes.filter((p) => p !== type) : [...filters.propertyTypes, type] })}
                  >
                    <i className={`hm-lot-${code.fill}`} aria-hidden="true">{code.letter}</i>
                    {propertyTypeLabel(type)}
                  </button>
                );
              })}
            </div>
          </fieldset>

          {filters.listingType === 'any' ? (
            <div className="ix-ruler ix-ruler-note">
              <span className="ix-label">{t('ruler-title', { defaultValue: 'Price' })}</span>
              <p>{t('ruler-pick', { defaultValue: 'Rents and sale prices do not share a ruler. Choose Rent or Buy to set a price range.' })}</p>
            </div>
          ) : (
            <PriceRuler
              ruler={ruler}
              min={filters.minPrice}
              max={filters.maxPrice}
              median={seen?.medianPrice || 0}
              rent={rent}
              onCommit={(min, max) => applyFilters({ minPrice: min, maxPrice: max })}
            />
          )}

          <div className="ix-controls">
            <label className="ix-field">
              <span className="ix-label">{t('beds-label', { defaultValue: 'Bedrooms' })}</span>
              <Select
                controlSize="sm"
                value={filters.minBeds ?? ''}
                onChange={(e) => applyFilters({ minBeds: e.target.value === '' ? undefined : Number(e.target.value) })}
                aria-label={t('beds-label', { defaultValue: 'Bedrooms' })}
              >
                <option value="">{t('beds-any', { defaultValue: 'Any beds' })}</option>
                {BED_OPTIONS.map((b) => (
                  <option key={b} value={b}>
                    {b === 0 ? t('beds-studio', { defaultValue: 'Studio+' }) : t('beds-min', { defaultValue: '{{n}}+ beds', n: b })}
                  </option>
                ))}
              </Select>
            </label>
            <label className="ix-field">
              <span className="ix-label">{t('sort-label', { defaultValue: 'Sort' })}</span>
              <Select
                controlSize="sm"
                value={filters.sort}
                onChange={(e) => applyFilters({ sort: e.target.value as SortOrder })}
                aria-label={t('sort-label', { defaultValue: 'Sort' })}
              >
                <option value="newest">{t('sort-newest', { defaultValue: 'Newest' })}</option>
                <option value="price_asc">{t('sort-price-asc', { defaultValue: 'Price: low to high' })}</option>
                <option value="price_desc">{t('sort-price-desc', { defaultValue: 'Price: high to low' })}</option>
              </Select>
            </label>
          </div>

          <details className="ix-more">
            <summary>{t('more-filters', { defaultValue: 'More filters' })}</summary>
            <div className="ix-more-in">
              <label className="ix-field">
                <span className="ix-label">{t('baths-label', { defaultValue: 'Bathrooms' })}</span>
                <Select
                  controlSize="sm"
                  value={filters.minBaths ?? ''}
                  onChange={(e) => applyFilters({ minBaths: e.target.value === '' ? undefined : Number(e.target.value) })}
                  aria-label={t('baths-label', { defaultValue: 'Bathrooms' })}
                >
                  <option value="">{t('baths-any', { defaultValue: 'Any baths' })}</option>
                  {[1, 2, 3].map((b) => (
                    <option key={b} value={b}>
                      {b}+
                    </option>
                  ))}
                </Select>
              </label>
              <div className="ix-field">
                <span className="ix-label">{t('radius', { defaultValue: 'Radius: {{km}} km', km: filters.radiusKm })}</span>
                <Slider
                  min={2}
                  max={200}
                  step={1}
                  value={[filters.radiusKm]}
                  onValueChange={([v]) => v != null && applyFilters({ radiusKm: v })}
                  aria-label={t('radius-label', { defaultValue: 'Search radius' })}
                />
              </div>
              <label className="ix-check">
                <Checkbox checked={Boolean(filters.petsAllowed)} onChange={(e) => applyFilters({ petsAllowed: e.target.checked ? true : undefined })} />
                {t('pets-only', { defaultValue: 'Pet-friendly only' })}
              </label>
              <label className="ix-check">
                <Checkbox checked={Boolean(filters.reduced)} onChange={(e) => applyFilters({ reduced: e.target.checked ? true : undefined })} />
                {t('reduced-only', { defaultValue: 'Reduced in the last 30 days' })}
              </label>
            </div>
          </details>

          <div className="ix-lots-wrap">
            <h2 className="ix-label ix-lots-h">{t('lots-title', { defaultValue: 'Lots' })}</h2>
            {loading ? (
              <ol className="ix-lots" aria-busy="true">
                {Array.from({ length: 5 }, (_, i) => (
                  <li key={i} className="ix-lot is-skel" aria-hidden="true">
                    <span />
                    <span />
                    <span />
                  </li>
                ))}
              </ol>
            ) : listings.length === 0 && searched ? (
              <div className="ix-empty">
                <p className="ix-empty-h">{t('empty-title', { defaultValue: 'No homes posted in this area yet' })}</p>
                <p>{t('empty-body', { defaultValue: 'Be the first to post a home here, or widen the radius.' })}</p>
                <Link {...postLink} className="ix-action">
                  {t('post', { defaultValue: 'Post a listing' })}
                </Link>
              </div>
            ) : (
              <ol className="ix-lots">
                {listings.map((l, i) => (
                  <LotRow
                    key={l.id}
                    listing={l}
                    lot={(filters.page - 1) * filters.pageSize + i + 1}
                    active={l.id === activeId}
                    onHover={setActiveId}
                    onShow={() => showOnMap(l.id)}
                    onFavoriteChange={onFavoriteChange}
                  />
                ))}
              </ol>
            )}
            {!loading && total > filters.pageSize ? (
              <nav className="ix-pager" aria-label={t('pager-label', { defaultValue: 'Pages of results' })}>
                <button type="button" disabled={filters.page <= 1} onClick={() => goToPage(filters.page - 1)}>
                  <ChevronLeft aria-hidden /> {t('prev', { defaultValue: 'Prev' })}
                </button>
                <span>{t('page-of', { defaultValue: 'Page {{page}} of {{total}}', page: filters.page, total: totalPages })}</span>
                <button type="button" disabled={filters.page >= totalPages} onClick={() => goToPage(filters.page + 1)}>
                  {t('next', { defaultValue: 'Next' })} <ChevronRight aria-hidden />
                </button>
              </nav>
            ) : null}
          </div>
        </div>
      </aside>

      <section className="ix-stage" aria-label={view === 'map' ? t('map-label', { defaultValue: 'Map of homes' }) : t('grid-label', { defaultValue: 'Homes as a grid' })}>
        {view === 'map' ? (
          <ArrivalSuspense fallback={<div className="ix-plat ix-plat-wait" />}>
            <PlatMap
              listings={listings}
              center={center}
              activeId={activeId}
              onActive={setActiveId}
              onSelect={(id) => {
                setSelectedId(id);
                setActiveId(id);
              }}
              lotNumber={lotNumber}
              onView={setSeen}
              bottomInset={inset}
            />
          </ArrivalSuspense>
        ) : (
          <div className="ix-gridpane">
            <ListingGrid
              layout="grid"
              listings={listings}
              loading={loading}
              searched={searched}
              activeId={activeId}
              onHover={setActiveId}
              onFavoriteChange={onFavoriteChange}
              emptyTitle={t('empty-title', { defaultValue: 'No homes posted in this area yet' })}
              emptyDescription={t('empty-body', { defaultValue: 'Be the first to post a home here, or widen the radius.' })}
            />
          </div>
        )}
        {selected && view === 'map' ? (
          <div className="ix-plate" role="group" aria-label={t('plate-label', { defaultValue: 'Chosen lot' })}>
            <p className="ix-plate-lot">{t('lot-n', { defaultValue: 'Lot {{n}}', n: lotNumber(selected.id) })}</p>
            <p className="ix-plate-line">
              <b>{formatPrice(selected.price, selected.listingType)}</b> · {formatBeds(selected.beds)} · {propertyTypeLabel(selected.propertyType)}
            </p>
            <Link to="/homes/listing/$id" params={{ id: selected.id }} className="ix-action">
              {t('open-lot', { defaultValue: 'Open this lot' })} <span aria-hidden="true" className="hm-arw">→</span>
            </Link>
            <button type="button" className="ix-plate-x" onClick={() => setSelectedId(null)} aria-label={t('plate-close', { defaultValue: 'Dismiss' })}>
              ×
            </button>
          </div>
        ) : null}
        <div className="ix-title">{facts}</div>
      </section>
    </div>
  );
}

/** The count, the median of the frame, Watch and the view switch: the title block of the sheet. */
function TitleFacts({
  loading,
  total,
  center,
  seen,
  filters,
  view,
  onView,
}: {
  loading: boolean;
  total: number;
  center: SearchCenter | null;
  seen: PlatView | null;
  filters: SearchFilters;
  view: 'map' | 'grid';
  onView: (v: 'map' | 'grid') => void;
}) {
  const { t } = useTranslation('c-homes');
  return (
    <div className="ix-facts">
      <p className="ix-count" aria-live="polite">
        {loading ? (
          t('searching', { defaultValue: 'Searching…' })
        ) : (
          <>
            <b>{formatNumber(total, currentDocumentLocale())}</b>{' '}
            <span>
              {t('count-noun', { defaultValue: 'homes', defaultValue_one: 'home', count: total })}
              {center ? ` ${t('near', { defaultValue: 'near {{place}}', place: center.label.split(',')[0] })}` : ''}
            </span>
          </>
        )}
      </p>
      {seen && seen.count > 0 && view === 'map' ? (
        <p className="ix-median-fact">
          <span className="ix-label">{t('frame-median', { defaultValue: 'Median in view' })}</span> <b>{compactPrice(seen.medianPrice)}</b>
        </p>
      ) : null}
      <div className="ix-facts-end">
        <WatchButton filters={filters} center={center} />
        <div className="ix-views" role="radiogroup" aria-label={t('view-label', { defaultValue: 'View' })}>
          <button type="button" role="radio" aria-checked={view === 'map'} onClick={() => onView('map')}>
            {t('view-map', { defaultValue: 'Map' })}
          </button>
          <button type="button" role="radio" aria-checked={view === 'grid'} onClick={() => onView('grid')}>
            {t('view-grid', { defaultValue: 'Grid view' })}
          </button>
        </div>
      </div>
    </div>
  );
}

/** The bottom sheet's handle (below 1024px): a button that steps through the three detents, and a swipe. */
function SheetGrab({ detent, onDetent, children }: { detent: Detent; onDetent: (d: Detent) => void; children: React.ReactNode }) {
  const { t } = useTranslation('c-homes');
  const start = useRef<number | null>(null);
  const step = (dir: 1 | -1) => {
    const i = DETENTS.indexOf(detent) + dir;
    onDetent(DETENTS[Math.min(DETENTS.length - 1, Math.max(0, i))] as Detent);
  };
  return (
    <div className="ix-grab-wrap">
      <button
        type="button"
        className="ix-grab"
        aria-expanded={detent !== 'peek'}
        aria-label={t('grab-label', { defaultValue: 'Results sheet: {{detent}}. Activate to change.', detent })}
        onClick={() => onDetent(detent === 'peek' ? 'half' : detent === 'half' ? 'full' : 'peek')}
        onPointerDown={(e) => {
          start.current = e.clientY;
        }}
        onPointerUp={(e) => {
          if (start.current == null) return;
          const dy = e.clientY - start.current;
          start.current = null;
          if (Math.abs(dy) > 36) {
            step(dy < 0 ? 1 : -1);
            e.preventDefault();
          }
        }}
      >
        <span aria-hidden="true" />
      </button>
      {children}
    </div>
  );
}

/** One lot in the legend sheet: its number, price, facts, and the way to its pin and its page. */
function LotRow({
  listing: l,
  lot,
  active,
  onHover,
  onShow,
  onFavoriteChange,
}: {
  listing: Listing;
  lot: number;
  active: boolean;
  onHover: (id: string | null) => void;
  onShow: () => void;
  onFavoriteChange: (id: string, f: boolean) => void;
}) {
  const { t } = useTranslation('c-homes');
  const code = LOT_CODES[l.propertyType];
  const facts = [formatBeds(l.beds), formatBaths(l.baths), formatSqft(l.sqft)].filter(Boolean);
  return (
    <li className="ix-lot" data-active={active || undefined} onMouseEnter={() => onHover(l.id)} onMouseLeave={() => onHover(null)}>
      <span className="ix-lot-n" aria-hidden="true">
        {String(lot).padStart(2, '0')}
      </span>
      <Link to="/homes/listing/$id" params={{ id: l.id }} className="ix-lot-link">
        <span className="ix-lot-price">
          {formatPrice(l.price, l.listingType)}
          <span className={`ix-lot-code hm-lot-${code.fill}`}>
            {code.letter}
          </span>
        </span>
        <span className="ix-lot-title">{l.title}</span>
        <span className="ix-lot-facts">
          {facts.join(' · ')} · {propertyTypeLabel(l.propertyType)}
        </span>
        <span className="ix-lot-where">{formatLocation(l) || '—'}</span>
      </Link>
      <div className="ix-lot-acts">
        <FavoriteButton listingId={l.id} favorited={l.favorited} compact onMedia={false} onChange={(f) => onFavoriteChange(l.id, f)} />
        <button type="button" className="ix-showmap" onClick={onShow}>
          {t('show-on-map', { defaultValue: 'Show on map' })}
          <span className="hm-vh"> {t('lot-n', { defaultValue: 'Lot {{n}}', n: lot })}</span>
        </button>
      </div>
    </li>
  );
}
