/**
 * The plat map: every listing is a lot, coloured by what it is built of (the Sanborn code: fill, letter and word).
 * Zoomed in the lots are house-shaped pins that give way to a dearer neighbour (a greedy pass over screen pixels);
 * zoomed out they are lot-bins, a square grid labelled with its count and median price. A survey grid with margin
 * references sits over the paper. SSR-safe: the map mounts client-side, behind MapLibre's worker.
 * Lazy-loaded by the index and the listing page, so MapLibre stays out of every other route.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Map, { Marker, type MapRef } from 'react-map-gl/maplibre';
import 'maplibre-gl/dist/maplibre-gl.css';
import { useTranslation } from 'react-i18next';
import { ensureMaplibreWorker, registerMapRedraw } from '@/lib/maplibre';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';
import { motionStill } from '@/lib/appearance/prefs';
import { LOT_CODES } from '@/lib/homes/lot';
import { binPoints, binSize, compactPrice, median, resolvePins, type PlatPoint } from '@/lib/homes/plat';
import { propertyTypeLabel } from '@/lib/homes/format';
import type { Listing, SearchCenter } from '@/lib/homes/types';
import { PLAT_STYLE } from './map-style';

/** Below this zoom the sheet shows lot-bins; from it, pins. */
const PIN_ZOOM = 11;

export interface PlatView {
  /** The listings inside the map's frame. */
  ids: string[];
  count: number;
  medianPrice: number;
}

interface PlatMapProps {
  listings: Listing[];
  center: SearchCenter | null;
  activeId: string | null;
  onActive: (id: string | null) => void;
  /** A pin or a bin's lot was chosen. */
  onSelect?: (id: string) => void;
  /** The lot number printed on a pin and read by a screen reader (its place in the results). */
  lotNumber: (id: string) => number;
  /** What the frame holds, after every move. */
  onView?: (view: PlatView) => void;
  /** Pixels at the bottom of the frame that a sheet covers: fits keep the lots clear of it. */
  bottomInset?: number;
  /** The listing page's small map: one lot, no survey grid, no bins. */
  compact?: boolean;
  className?: string;
}

function pinName(l: Listing, lot: number, label: (key: 'month' | 'sale') => string): string {
  const price = `$${formatNumber(Math.round(l.price), currentDocumentLocale())}`;
  const beds = l.beds === 0 ? 'studio' : `${l.beds} bed`;
  return `Lot ${lot}, ${price} ${label(l.listingType === 'RENT' ? 'month' : 'sale')}, ${beds}, ${propertyTypeLabel(l.propertyType).toLowerCase()}`;
}

export default function PlatMap({
  listings,
  center,
  activeId,
  onActive,
  onSelect,
  lotNumber,
  onView,
  compact,
  bottomInset = 0,
  className,
}: PlatMapProps) {
  const { t } = useTranslation('c-homes');
  const mapRef = useRef<MapRef | null>(null);
  const frame = useRef<HTMLDivElement>(null);
  const [mounted, setMounted] = useState(false);
  // Set when the map has loaded: results that arrive before it must still be fitted once it exists.
  const [ready, setReady] = useState(false);
  const [proj, setProj] = useState<{ points: PlatPoint[]; zoom: number } | null>(null);
  const [box, setBox] = useState({ w: 0, h: 0 });

  useEffect(() => {
    let cancelled = false;
    ensureMaplibreWorker().then(() => {
      if (!cancelled) setMounted(true);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const located = useMemo(() => listings.filter((l) => Number.isFinite(l.lat) && Number.isFinite(l.lng)), [listings]);
  const byId = useMemo(() => new globalThis.Map(located.map((l) => [l.id, l] as const)), [located]);

  const bounds = useMemo(() => {
    if (located.length === 0) return null;
    let minLng = Infinity,
      minLat = Infinity,
      maxLng = -Infinity,
      maxLat = -Infinity;
    for (const l of located) {
      minLng = Math.min(minLng, l.lng);
      maxLng = Math.max(maxLng, l.lng);
      minLat = Math.min(minLat, l.lat);
      maxLat = Math.max(maxLat, l.lat);
    }
    return { minLng, minLat, maxLng, maxLat, point: minLng === maxLng && minLat === maxLat };
  }, [located]);

  // Project every lot to screen pixels, and say what the frame holds. Debounced: a drag fires many moves.
  const timer = useRef<number | undefined>(undefined);
  const settle = useCallback(() => {
    const map = mapRef.current;
    if (!map) return;
    const zoom = map.getZoom();
    const points: PlatPoint[] = located.map((l) => {
      const p = map.project([l.lng, l.lat]);
      return { id: l.id, x: p.x, y: p.y, price: l.price, type: l.propertyType };
    });
    setProj({ points, zoom });
    if (onView) {
      const b = map.getBounds();
      const inside = located.filter((l) => b.contains([l.lng, l.lat]));
      onView({ ids: inside.map((l) => l.id), count: inside.length, medianPrice: median(inside.map((l) => l.price)) });
    }
  }, [located, onView]);
  const settleSoon = useCallback(() => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(settle, 120);
  }, [settle]);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  // Fit to the lots whenever the result set changes (and once the map exists).
  useEffect(() => {
    const map = mapRef.current;
    if (!ready || !map) return;
    const duration = motionStill() ? 0 : 600;
    if (!bounds) {
      settle();
      return;
    }
    if (bounds.point) map.easeTo({ center: [bounds.minLng, bounds.minLat], zoom: compact ? 15 : 13, duration });
    else
      map.fitBounds(
        [
          [bounds.minLng, bounds.minLat],
          [bounds.maxLng, bounds.maxLat],
        ],
        { padding: compact ? 40 : { top: 72, left: 56, right: 56, bottom: 72 + bottomInset }, duration, maxZoom: 15 },
      );
    settleSoon();
  }, [bounds, ready, settle, settleSoon, compact, bottomInset]);

  // The margin references of the survey grid follow the frame's size.
  useEffect(() => {
    const el = frame.current;
    if (!el || compact) return;
    const ro = new ResizeObserver(() => setBox({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setBox({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, [compact, mounted]);

  const cols = Math.floor(box.w / 96);
  const rows = Math.floor(box.h / 96);
  const monthWord = (k: 'month' | 'sale') =>
    k === 'month' ? t('pin-month', { defaultValue: 'a month' }) : t('pin-sale', { defaultValue: 'asking' });

  const zoom = proj?.zoom ?? 0;
  const showBins = !compact && proj != null && zoom < PIN_ZOOM;
  // On a phone every bin is a 44px touch target in the data too (not only in the CSS), so each holds its count and none overlap.
  const minBin = box.w > 0 && box.w < 1024 ? 44 : 0;
  const bins = useMemo(
    () => (showBins && proj ? binPoints(proj.points, Math.max(binSize(proj.zoom), minBin)) : []),
    [showBins, proj, minBin],
  );
  const pins = useMemo(() => (!showBins && proj ? resolvePins(proj.points) : null), [showBins, proj]);

  const initialCenter = center ?? { lat: 39.5, lng: -98.35 };
  const flyTo = (lng: number, lat: number, to: number) =>
    mapRef.current?.easeTo({ center: [lng, lat], zoom: to, duration: motionStill() ? 0 : 500 });

  return (
    <div ref={frame} className={`ix-plat ${compact ? 'is-compact' : ''} ${className ?? ''}`.trim()}>
      {mounted ? (
        <Map
          ref={mapRef}
          onLoad={(e) => {
            // The idle takeover's capture reads the map's canvas, which keeps no picture between frames.
            registerMapRedraw(e.target);
            setReady(true);
          }}
          onMoveEnd={settleSoon}
          mapStyle={PLAT_STYLE}
          initialViewState={
            bounds && !bounds.point
              ? {
                  bounds: [
                    [bounds.minLng, bounds.minLat],
                    [bounds.maxLng, bounds.maxLat],
                  ],
                  fitBoundsOptions: { padding: compact ? 40 : 72, maxZoom: 15 },
                }
              : bounds
                ? { longitude: bounds.minLng, latitude: bounds.minLat, zoom: compact ? 15 : 13 }
                : { longitude: initialCenter.lng, latitude: initialCenter.lat, zoom: center ? 11 : 3.5 }
          }
          attributionControl={{ compact: true }}
          dragRotate={false}
          touchZoomRotate
          style={{ width: '100%', height: '100%' }}
        >
          {bins.map((b) => {
            const map = mapRef.current;
            if (!map) return null;
            const c = map.unproject([b.x + b.size / 2, b.y + b.size / 2]);
            const first = byId.get(b.ids[0] as string);
            return (
              <Marker key={b.key} longitude={c.lng} latitude={c.lat} anchor="center" style={{ zIndex: 1 }}>
                <button
                  type="button"
                  className={`ix-bin hm-lot-${b.code.fill}`}
                  style={{ width: b.size, height: b.size }}
                  aria-label={t('bin-label', {
                    defaultValue: '{{count}} homes, median {{price}}. Zoom in.',
                    count: b.count,
                    price: compactPrice(b.median),
                  })}
                  onClick={() => first && flyTo(first.lng, first.lat, Math.min(PIN_ZOOM + 1, zoom + 3))}
                >
                  {b.size >= 28 ? (
                    <>
                      <b>{b.count}</b>
                      {b.size >= 44 ? <span>{compactPrice(b.median)}</span> : null}
                    </>
                  ) : null}
                </button>
              </Marker>
            );
          })}
          {pins?.dots.map((p) => {
            const l = byId.get(p.id);
            if (!l) return null;
            return (
              <Marker key={`d-${p.id}`} longitude={l.lng} latitude={l.lat} anchor="center" style={{ zIndex: 1 }}>
                <button
                  type="button"
                  className="ix-dot"
                  data-lot={l.id}
                  aria-label={pinName(l, lotNumber(l.id), monthWord)}
                  onMouseEnter={() => onActive(l.id)}
                  onMouseLeave={() => onActive(null)}
                  onClick={(e) => {
                    e.stopPropagation();
                    onSelect?.(l.id);
                  }}
                />
              </Marker>
            );
          })}
          {(pins ? pins.shown.map((p) => byId.get(p.id)) : compact ? located : []).map((l, i) => {
            if (!l) return null;
            const code = LOT_CODES[l.propertyType];
            const active = l.id === activeId;
            return (
              // The lift lives on the MARKER's z-index: MapLibre writes a transform on every marker wrapper, so
              // each is its own stacking context and the active pin must win by DOM-order z-index, not inside.
              <Marker key={l.id} longitude={l.lng} latitude={l.lat} anchor="bottom" style={{ zIndex: active ? 5 : 1 }}>
                <button
                  type="button"
                  className={`ix-pin hm-lot-${code.fill}`}
                  data-active={active || undefined}
                  data-lot={l.id}
                  style={{ ['--i' as string]: Math.min(i, 40) }}
                  aria-label={pinName(l, lotNumber(l.id), monthWord)}
                  onMouseEnter={() => onActive(l.id)}
                  onMouseLeave={() => onActive(null)}
                  onFocus={() => onActive(l.id)}
                  onBlur={() => onActive(null)}
                  onClick={(e) => {
                    e.stopPropagation();
                    onSelect?.(l.id);
                  }}
                >
                  <span className="ix-pin-edge" aria-hidden="true" />
                  <span className="ix-pin-body" aria-hidden="true">
                    {compactPrice(l.price)}
                    {l.listingType === 'RENT' ? <small>/mo</small> : null}
                    <i>{code.letter}</i>
                  </span>
                  {active && !compact ? (
                    <span className="ix-pin-lot" aria-hidden="true">
                      {t('lot-n', { defaultValue: 'Lot {{n}}', n: lotNumber(l.id) })}
                    </span>
                  ) : null}
                </button>
              </Marker>
            );
          })}
        </Map>
      ) : (
        <div className="ix-plat-wait" />
      )}
      {!compact ? (
        <div className="ix-surveygrid" aria-hidden="true">
          {Array.from({ length: cols }, (_, i) => (
            <span key={`c${i}`} className="ix-ref ix-ref-col" style={{ left: 96 * (i + 1) - 48 }}>
              {String.fromCharCode(65 + (i % 26))}
            </span>
          ))}
          {Array.from({ length: rows }, (_, i) => (
            <span key={`r${i}`} className="ix-ref ix-ref-row" style={{ top: 96 * (i + 1) - 48 }}>
              {i + 1}
            </span>
          ))}
        </div>
      ) : null}
    </div>
  );
}
