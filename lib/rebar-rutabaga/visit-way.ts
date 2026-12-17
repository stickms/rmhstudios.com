/**
 * Rebar & Rutabaga, the Visit page's way in (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Visit"): the real tram, bus and boat stops
 * nearest the door, the real landmarks a short walk away, and where to leave a car. Every line number, name and point
 * is sourced in components/rebar-rutabaga/sources/visit.md (Västtrafik's departures and OpenStreetMap, read
 * 2026-12-17); the words are in components/rebar-rutabaga/visit-copy.ts.
 *
 * The door's point. Göteborg's real Verkstadsgatan is a short street at Skeppsbron, by the river in Kungshöjd, and that
 * is where these distances start (`VISIT_POINT`). The kitchen's map (`HOUSE` in course-field.ts) rounds the house to the
 * middle of town, which changes nothing at the scale of a supplier hundreds of kilometres off; here, where a hundred
 * metres is a minute's walk, the street's own point is used.
 *
 * Walking time is the straight-line distance (haversine, `greatCircleKm`) times 1.3 for the streets' detours, at
 * 80 metres a minute (4.8 km/h, an unhurried pace), rounded up: an honest "about" for a page, not a route planner.
 */
import { greatCircleKm, type LatLon } from './course-field';

/** Verkstadsgatan at Skeppsbron, Göteborg (OpenStreetMap way 376896898). */
export const VISIT_POINT: LatLon = { lat: 57.70435, lon: 11.95631 };

/** Streets are longer than the crow's line; 1.3 is a common detour factor for a city grid. */
export const DETOUR = 1.3;
/** Metres a minute on foot. */
export const WALK_M_PER_MIN = 80;

/** Straight-line metres from the door, rounded to ten. */
export const metresFrom = (p: LatLon, from: LatLon = VISIT_POINT) => Math.round((greatCircleKm(from, p) * 1000) / 10) * 10;

/** Minutes on foot from the door: the straight line times the detour, at a walking pace, rounded up, at least one. */
export const walkMinutes = (p: LatLon, from: LatLon = VISIT_POINT) =>
  Math.max(1, Math.ceil((greatCircleKm(from, p) * 1000 * DETOUR) / WALK_M_PER_MIN));

export type Mode = 'tram' | 'bus' | 'boat';

export interface Stop {
  id: 'stenpiren' | 'domkyrkan' | 'jarntorget';
  name: string;
  at: LatLon;
  lines: readonly { mode: Mode; line: string }[];
}

/**
 * The three Västtrafik stops nearest the door, and the lines that call there (the stop pages of gothenburgtram.com,
 * updated 16 December 2026, and Västtrafik's live departures on 17 December 2026). Line numbers change at the
 * timetable change; the page says to check Västtrafik.
 */
export const STOPS: readonly Stop[] = [
  {
    id: 'stenpiren',
    name: 'Stenpiren',
    at: { lat: 57.70566, lon: 11.95744 },
    lines: [
      { mode: 'tram', line: '1' },
      { mode: 'tram', line: '11' },
      { mode: 'bus', line: 'X2' },
      { mode: 'bus', line: 'X5' },
      { mode: 'bus', line: '61' },
      { mode: 'boat', line: '285' },
      { mode: 'boat', line: '286' },
      { mode: 'boat', line: '287' },
    ],
  },
  {
    id: 'domkyrkan',
    name: 'Domkyrkan',
    at: { lat: 57.70424, lon: 11.96369 },
    lines: [
      { mode: 'tram', line: '2' },
      { mode: 'tram', line: '6' },
      { mode: 'tram', line: '9' },
      { mode: 'bus', line: '25' },
    ],
  },
  {
    id: 'jarntorget',
    name: 'Järntorget',
    at: { lat: 57.70013, lon: 11.9531 },
    lines: [
      { mode: 'tram', line: '1' },
      { mode: 'tram', line: '3' },
      { mode: 'tram', line: '6' },
      { mode: 'tram', line: '9' },
      { mode: 'tram', line: '11' },
    ],
  },
];

export type LandmarkId = 'stenpiren' | 'feskekorka' | 'stadsmuseum' | 'domkyrkan' | 'viking' | 'lappstiftet';

/** Real landmarks near the door, nearest first (points from OpenStreetMap). */
export const LANDMARKS: readonly { id: LandmarkId; at: LatLon }[] = [
  { id: 'stenpiren', at: { lat: 57.70594, lon: 11.95656 } },
  { id: 'feskekorka', at: { lat: 57.701, lon: 11.9578 } },
  { id: 'stadsmuseum', at: { lat: 57.70654, lon: 11.96381 } },
  { id: 'domkyrkan', at: { lat: 57.70454, lon: 11.96531 } },
  { id: 'viking', at: { lat: 57.71272, lon: 11.96534 } },
  { id: 'lappstiftet', at: { lat: 57.71327, lon: 11.96745 } },
];

/** Public car parks near the door (OpenStreetMap: a pay surface lot on Skeppsbron, a multi-storey on Rosenlundsgatan). */
export const PARKING = {
  skeppsbron: { lat: 57.70418, lon: 11.95591 },
  rosenlund: { lat: 57.70142, lon: 11.95745 },
} as const satisfies Record<string, LatLon>;
