import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import Map, { Marker, Source, Layer, type MapRef } from 'react-map-gl/maplibre';
import type { StyleSpecification } from 'maplibre-gl';
import { MapPin, Navigation, Car } from 'lucide-react';
import { CARS_EASE } from '@/lib/rmh-cars/motion';
import { animate } from 'framer-motion';
import 'maplibre-gl/dist/maplibre-gl.css';
import { ensureMaplibreWorker, registerMapRedraw } from '@/lib/maplibre';
import type { LatLng, RidePlace } from '@/lib/rideshare/geo';
import { api } from '@/lib/contract/client';
import { rideDirectionsApi } from '@/lib/rideshare/rideshare.contract';
import { motionStill } from '@/lib/appearance/prefs';

interface RideMapProps {
  pickup: RidePlace | null;
  dropoff: RidePlace | null;
  /** Live driver position — when set, the map marker tracks the driver. */
  driverLocation?: LatLng | null;
  className?: string;
  /** `fill`: the map is the whole pane (the rider app); the address list under it is left to the sheet. */
  fill?: boolean;
}

/**
 * Free, key-less raster style backed by the standard OpenStreetMap tiles.
 * MapLibre GL renders these as an interactive map (pan/zoom) onto which we can
 * draw the actual road route — something the old static OSM embed couldn't do.
 */
const OSM_STYLE: StyleSpecification = {
  version: 8,
  sources: {
    osm: {
      type: 'raster',
      tiles: ['https://tile.openstreetmap.org/{z}/{x}/{y}.png'],
      tileSize: 256,
      attribution: '© OpenStreetMap contributors',
    },
  },
  layers: [
    {
      id: 'osm',
      type: 'raster',
      source: 'osm',
      // The Mews' night map from the style's own paint properties: the tiles are the same OpenStreetMap tiles, drawn
      // dim, nearly grey and turned toward warm, so the gilt route and the markers are the only colour.
      paint: { 'raster-saturation': -0.85, 'raster-brightness-max': 0.55, 'raster-contrast': 0.1, 'raster-hue-rotate': 25 },
    },
  ],
};

type Coord = [number, number];

/**
 * Interactive trip map (react-map-gl + MapLibre + OpenStreetMap tiles). When
 * both endpoints are set it geocodes the road route via the directions API and
 * draws it; otherwise it shows a friendly prompt. No API key required.
 */
export function RideMap({ pickup, dropoff, driverLocation, className, fill }: RideMapProps) {
  const { t } = useTranslation('c-rideshare');
  const ready = Boolean(pickup && dropoff);
  const mapRef = useRef<MapRef | null>(null);
  const [route, setRoute] = useState<Coord[] | null>(null);
  // MapLibre needs a browser; only mount the canvas after hydration — and only
  // once its worker URL is wired up, or the map never loads (see lib/maplibre.ts).
  const [mounted, setMounted] = useState(false);
  useEffect(() => {
    let cancelled = false;
    ensureMaplibreWorker().then(() => {
      if (!cancelled) setMounted(true);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  // Fetch the road geometry whenever the endpoints change. Falls back to a
  // straight line between the two points if routing returns no geometry.
  useEffect(() => {
    if (!pickup || !dropoff) {
      setRoute(null);
      return;
    }
    let cancelled = false;
    const params = new URLSearchParams({
      fromLat: String(pickup.lat),
      fromLng: String(pickup.lng),
      toLat: String(dropoff.lat),
      toLng: String(dropoff.lng),
    });
    api(rideDirectionsApi, {
      query: Object.fromEntries(params),
      retries: 0,
    })
      .then((data) => {
        if (cancelled) return;
        const geo: Coord[] | null = Array.isArray(data.geometry) ? data.geometry : null;
        setRoute(
          geo ?? [
            [pickup.lng, pickup.lat],
            [dropoff.lng, dropoff.lat],
          ],
        );
      })
      .catch(() => {
        if (!cancelled)
          setRoute([
            [pickup.lng, pickup.lat],
            [dropoff.lng, dropoff.lat],
          ]);
      });
    return () => {
      cancelled = true;
    };
  }, [pickup, dropoff]);

  const routeGeoJson = useMemo(
    () =>
      route
        ? {
            type: 'Feature' as const,
            properties: {},
            geometry: {
              type: 'LineString' as const,
              coordinates: route,
            },
          }
        : null,
    [route],
  );

  // The route draws itself once when a trip is set (the line's gradient stop runs from the pickup to the drop-off in
  // 700ms); under reduced motion it is simply there. Written to the layer's paint property, never to React state.
  const [drawn, setDrawn] = useState(false);
  useEffect(() => {
    setDrawn(false);
    const map = mapRef.current?.getMap();
    if (!route || !map) return;
    // Still: the Globe motion setting, or the OS preference.
    const still = typeof window === 'undefined' || motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const paint = (p: number) => {
      if (!map.getLayer('route-line')) return;
      map.setPaintProperty('route-line', 'line-gradient', ['step', ['line-progress'], '#d4af5a', p, 'rgba(212,175,90,0)']);
    };
    if (still) {
      paint(1.001);
      setDrawn(true);
      return;
    }
    paint(0);
    const run = animate(0, 1.001, { duration: 0.7, ease: CARS_EASE, onUpdate: paint, onComplete: () => setDrawn(true) });
    return () => run.stop();
  }, [route, mounted]);

  // Frame the trip: fit the route (or just the endpoints) into view.
  useEffect(() => {
    const map = mapRef.current;
    if (!map || !pickup || !dropoff) return;
    // The route plus both pins (a snapped route can start a street away from the pin), and the driver when shown.
    const pts: Coord[] = [
      ...(route ?? []),
      [pickup.lng, pickup.lat],
      [dropoff.lng, dropoff.lat],
    ];
    if (driverLocation) pts.push([driverLocation.lng, driverLocation.lat]);
    let minLng = Infinity,
      minLat = Infinity,
      maxLng = -Infinity,
      maxLat = -Infinity;
    for (const [lng, lat] of pts) {
      minLng = Math.min(minLng, lng);
      maxLng = Math.max(maxLng, lng);
      minLat = Math.min(minLat, lat);
      maxLat = Math.max(maxLat, lat);
    }
    map.fitBounds(
      [
        [minLng, minLat],
        [maxLng, maxLat],
      ],
      {
        padding: 48,
        duration: 600,
        maxZoom: 15,
      },
    );
  }, [route, driverLocation, pickup, dropoff]);

  return (
    <div className={`relative overflow-hidden rounded-site ${fill ? 'flex h-full flex-col' : ''} ${className ?? ''}`}>
      {ready && mounted ? (
        <div
          className={fill ? 'min-h-0 w-full flex-1' : 'h-full min-h-56 w-full sm:min-h-64'}
          data-route-drawn={drawn ? 'yes' : 'no'}
        >
          <Map
            ref={mapRef}
            onLoad={(e) => registerMapRedraw(e.target)}
            mapStyle={OSM_STYLE}
            initialViewState={{
              longitude: (pickup!.lng + dropoff!.lng) / 2,
              latitude: (pickup!.lat + dropoff!.lat) / 2,
              zoom: 11,
            }}
            attributionControl={{
              compact: false,
            }}
            dragRotate={false}
            touchZoomRotate
            style={{
              width: '100%',
              height: '100%',
            }}
          >
            {routeGeoJson && (
              <Source id="route" type="geojson" data={routeGeoJson} lineMetrics>
                <Layer
                  id="route-casing"
                  type="line"
                  layout={{
                    'line-cap': 'round',
                    'line-join': 'round',
                  }}
                  paint={{
                    'line-color': '#f2ead6',
                    'line-width': 8,
                    'line-opacity': 0.9,
                  }}
                />
                <Layer
                  id="route-line"
                  type="line"
                  layout={{
                    'line-cap': 'round',
                    'line-join': 'round',
                  }}
                  paint={{
                    'line-color': '#d4af5a',
                    'line-width': 4,
                  }}
                />
              </Source>
            )}

            <Marker longitude={pickup!.lng} latitude={pickup!.lat} anchor="center">
              <span className="rd-pin rd-pin-from" role="img" aria-label={t('pickup-marker', { defaultValue: 'Pickup' })} />
            </Marker>
            <Marker longitude={dropoff!.lng} latitude={dropoff!.lat} anchor="bottom">
              <span className="rd-pin rd-pin-to" role="img" aria-label={t('dropoff-marker', { defaultValue: 'Drop-off' })} />
            </Marker>
            {driverLocation && (
              <Marker longitude={driverLocation.lng} latitude={driverLocation.lat} anchor="center">
                <span className="rd-pin rd-pin-car" role="img" aria-label={t('driver-marker', { defaultValue: 'Your driver' })}>
                  <Car className="h-3.5 w-3.5" aria-hidden />
                </span>
              </Marker>
            )}
          </Map>
        </div>
      ) : (
        <div className={`flex flex-col items-center justify-center gap-3 p-6 text-center ${fill ? 'min-h-0 flex-1' : 'min-h-56 sm:min-h-64'}`}>
          <div className="rounded-site bg-site-surface-hover p-4">
            <Navigation className="h-7 w-7 text-site-text-muted" />
          </div>
          <p className="max-w-xs text-sm text-site-text-muted">
            {pickup
              ? t('choose-dropoff-prompt', {
                  defaultValue: "Now choose where you're heading to see your route on the map.",
                })
              : t('set-pickup-dropoff-prompt', {
                  defaultValue: 'Set a pickup and drop-off to preview your route on OpenStreetMap.',
                })}
          </p>
        </div>
      )}

      {ready && fill && driverLocation && (
        <p className="rd-map-live">
          <Car className="h-3.5 w-3.5" aria-hidden /> {t('driver-location-live', { defaultValue: 'Driver location (live)' })}
        </p>
      )}

      {ready && !fill && (
        <div className="space-y-1 border-t border-site-border bg-site-bg p-3">
          {driverLocation && (
            <div className="flex items-center gap-2 text-xs font-medium text-site-accent">
              <Car className="h-3.5 w-3.5 shrink-0" />
              <span>
                {t('driver-location-live', {
                  defaultValue: 'Driver location (live)',
                })}
              </span>
            </div>
          )}
          <div className="flex items-center gap-2 text-xs text-site-text">
            <MapPin className="h-3.5 w-3.5 shrink-0 text-site-success" />
            <span className="truncate" title={pickup!.label}>
              {pickup!.label}
            </span>
          </div>
          <div className="flex items-center gap-2 text-xs text-site-text">
            <MapPin className="h-3.5 w-3.5 shrink-0 text-site-accent" />
            <span className="truncate" title={dropoff!.label}>
              {dropoff!.label}
            </span>
          </div>
        </div>
      )}
    </div>
  );
}
