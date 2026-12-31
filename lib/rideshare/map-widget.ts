/**
 * The trip map of the RMH Cars apps that Rust draws (web-rs/crates/cars): `RideMap` with `fill`, without React. Built as
 * a widget of the island build (vite.islands.config.ts) and asked for by the page when there is first a trip to draw.
 * It draws into every `[data-ride-map]`, reading `data-map` (`{pickup, dropoff, driver}`, each `[lng, lat]`) again
 * whenever it changes, and takes a map away with its element.
 */
import { api } from '@/lib/contract/client';
import { rideDirectionsApi } from '@/lib/rideshare/rideshare.contract';
import 'maplibre-gl/dist/maplibre-gl.css';
import type { GeoJSONSource, Map as MapLibreMap, Marker, StyleSpecification } from 'maplibre-gl';
import { animate } from 'framer-motion';
import { motionStill } from '@/lib/core/motion-still';
import { ensureMaplibreWorker, registerMapRedraw } from '@/lib/maplibre';
import { CARS_EASE } from '@/lib/rmh-cars/motion';

type Coord = [number, number];
interface Trip {
  pickup: Coord | null;
  dropoff: Coord | null;
  driver: Coord | null;
}

/** The free OpenStreetMap tiles, drawn dim, nearly grey and turned toward warm (the same style as `RideMap.tsx`). */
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
      paint: {
        'raster-saturation': -0.85,
        'raster-brightness-max': 0.55,
        'raster-contrast': 0.1,
        'raster-hue-rotate': 25,
      },
    },
  ],
};

/** lucide's `Car`, for the driver's pin. */
const CAR =
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="h-3.5 w-3.5" aria-hidden="true"><path d="M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2"/><circle cx="7" cy="17" r="2"/><path d="M9 17h6"/><circle cx="17" cy="17" r="2"/></svg>';

async function directions(from: Coord, to: Coord): Promise<Coord[]> {
  try {
    const data = await api(rideDirectionsApi, {
      query: {
        fromLat: String(from[1]),
        fromLng: String(from[0]),
        toLat: String(to[1]),
        toLng: String(to[0]),
      },
    });
    return data.geometry ?? [from, to];
  } catch {
    // A straight line when routing does not answer.
    return [from, to];
  }
}

function pin(element: HTMLElement, kind: 'from' | 'to' | 'car', label: string): HTMLElement {
  const span = element.ownerDocument.createElement('span');
  span.className = `rd-pin rd-pin-${kind}`;
  span.setAttribute('role', 'img');
  span.setAttribute('aria-label', label);
  if (kind === 'car') span.innerHTML = CAR;
  return span;
}

async function mount(host: HTMLElement): Promise<() => void> {
  await ensureMaplibreWorker();
  const maplibre = await import('maplibre-gl');
  let map: MapLibreMap | null = null;
  let loaded = false;
  let gone = false;
  let ends = '';
  let route: Coord[] | null = null;
  let stopDrawing: (() => void) | null = null;
  const markers: Partial<Record<'from' | 'to' | 'car', Marker>> = {};

  const read = (): Trip | null => {
    try {
      return JSON.parse(host.dataset.map ?? '') as Trip;
    } catch {
      return null;
    }
  };

  const place = (kind: 'from' | 'to' | 'car', at: Coord | null, label: string) => {
    if (!at || !map) {
      markers[kind]?.remove();
      delete markers[kind];
      return;
    }
    const marker = markers[kind];
    if (marker) marker.setLngLat(at);
    else {
      markers[kind] = new maplibre.Marker({
        element: pin(host, kind, label),
        anchor: kind === 'to' ? 'bottom' : 'center',
      })
        .setLngLat(at)
        .addTo(map);
    }
  };

  // The route plus both pins (a snapped route can start a street away from the pin), and the driver when shown.
  const frame = (trip: Trip) => {
    if (!map || !trip.pickup || !trip.dropoff) return;
    const points = [...(route ?? []), trip.pickup, trip.dropoff, ...(trip.driver ? [trip.driver] : [])];
    const bounds = new maplibre.LngLatBounds(points[0]!, points[0]!);
    for (const point of points) bounds.extend(point);
    map.fitBounds(bounds, { padding: 48, duration: 600, maxZoom: 15 });
  };

  // The route draws itself once when a trip is set; under Still it is simply there.
  const draw = () => {
    if (!map || !loaded || !route) return;
    stopDrawing?.();
    const data = {
      type: 'Feature' as const,
      properties: {},
      geometry: { type: 'LineString' as const, coordinates: route },
    };
    const source = map.getSource('route') as GeoJSONSource | undefined;
    if (source) source.setData(data);
    else {
      map.addSource('route', { type: 'geojson', data, lineMetrics: true });
      const layout = { 'line-cap': 'round', 'line-join': 'round' } as const;
      map.addLayer({
        id: 'route-casing',
        type: 'line',
        source: 'route',
        layout,
        paint: { 'line-color': '#f2ead6', 'line-width': 8, 'line-opacity': 0.9 },
      });
      map.addLayer({
        id: 'route-line',
        type: 'line',
        source: 'route',
        layout,
        paint: { 'line-color': '#d4af5a', 'line-width': 4 },
      });
    }
    const paint = (p: number) => {
      map?.setPaintProperty('route-line', 'line-gradient', [
        'step',
        ['line-progress'],
        '#d4af5a',
        p,
        'rgba(212,175,90,0)',
      ]);
    };
    const drawn = (yes: boolean) => {
      host.dataset.routeDrawn = yes ? 'yes' : 'no';
    };
    if (motionStill()) {
      paint(1.001);
      drawn(true);
      return;
    }
    drawn(false);
    paint(0);
    const run = animate(0, 1.001, { duration: 0.7, ease: CARS_EASE, onUpdate: paint, onComplete: () => drawn(true) });
    stopDrawing = () => run.stop();
  };

  const update = () => {
    const trip = read();
    if (!trip?.pickup || !trip.dropoff) return;
    if (!map) {
      host.dataset.routeDrawn = 'no';
      map = new maplibre.Map({
        container: host,
        style: OSM_STYLE,
        center: [(trip.pickup[0] + trip.dropoff[0]) / 2, (trip.pickup[1] + trip.dropoff[1]) / 2],
        zoom: 11,
        attributionControl: { compact: false },
        dragRotate: false,
      });
      map.on('load', () => {
        loaded = true;
        if (map) registerMapRedraw(map);
        draw();
      });
    }
    place('from', trip.pickup, host.dataset.pickupWords ?? '');
    place('to', trip.dropoff, host.dataset.dropoffWords ?? '');
    place('car', trip.driver, host.dataset.driverWords ?? '');
    const next = JSON.stringify([trip.pickup, trip.dropoff]);
    if (next === ends) {
      frame(trip);
      return;
    }
    ends = next;
    void directions(trip.pickup, trip.dropoff).then((found) => {
      if (gone || next !== ends) return;
      route = found;
      draw();
      frame(read() ?? trip);
    });
  };

  const watch = new MutationObserver(update);
  watch.observe(host, { attributes: true, attributeFilter: ['data-map'] });
  update();
  return () => {
    gone = true;
    watch.disconnect();
    stopDrawing?.();
    map?.remove();
  };
}

const maps = new Map<HTMLElement, Promise<() => void>>();
function sweep(): void {
  for (const [host, stop] of maps) {
    if (host.isConnected) continue;
    maps.delete(host);
    void stop.then((end) => end());
  }
  for (const host of document.querySelectorAll<HTMLElement>('[data-ride-map]')) {
    if (!maps.has(host)) maps.set(host, mount(host));
  }
}
new MutationObserver(sweep).observe(document.body, { childList: true, subtree: true });
sweep();
