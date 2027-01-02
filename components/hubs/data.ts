/**
 * Facts the scenes draw, copied here so a static hub page imports nothing from the Datacenter or Research libraries (the
 * site stylesheet does not scan those directories). `__tests__/hubs.test.tsx` compares each to its source.
 */

/** Campus longitude and latitude, in the order of `lib/datacenter/campus-ids.ts`. */
export const CAMPUS_COORDS: Record<string, { lon: number; lat: number }> = {
  'ASH-01': { lon: -77.49, lat: 39.04 },
  'DUB-02': { lon: -6.26, lat: 53.35 },
  'SIN-01': { lon: 103.82, lat: 1.35 },
  'FRA-03': { lon: 8.68, lat: 50.11 },
  'PDX-01': { lon: -122.99, lat: 45.52 },
  'GRU-01': { lon: -46.63, lat: -23.55 },
};

/**
 * Twelve of the 26 OpenAlex fields RMH Research files work under, by code, in display order. Each is a code in
 * `lib/rmh-research/scholar/fields.ts`; the ring shows a dozen so its labels stay legible at the chip's size.
 */
export const FIELD_CODES = [
  'MATH',
  'COMP',
  'ENGI',
  'PHYS',
  'CHEM',
  'EART',
  'BIOC',
  'MEDI',
  'NEUR',
  'PSYC',
  'SOCI',
  'ECON',
] as const;
