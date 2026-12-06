/**
 * The Cooling page's thermal window: a simple, deterministic model of rack inlet temperatures in one hall under three
 * cooling designs. It is an illustration of WHY the designs differ, not telemetry, and the page says so.
 *
 * The model is the first-order one a mechanical engineer sketches on a whiteboard. Each rack's inlet air is the supply
 * temperature plus the share of its own heat that escapes capture and recirculates to the cold aisle; recirculation is
 * worst at the ends of a row, where hot air wraps round the aisle end, so the end racks take an `END_WRAP` multiplier.
 * The hall has two dense accelerator rows in the middle, which is where an open-aisle design fails first.
 *
 * Temperatures are judged against the ASHRAE TC 9.9 recommended inlet envelope for IT equipment, 18–27 °C.
 */

export type CoolingMode = 'open-air' | 'contained-rdhx' | 'direct-liquid';

export const COOLING_MODES: readonly CoolingMode[] = ['open-air', 'contained-rdhx', 'direct-liquid'];

export interface ModeParams {
  /** Supply air temperature at the floor tile or the coil, °C. */
  supplyC: number;
  /** Fraction of a rack's heat captured before it can reach the cold aisle (containment, rear door, cold plate). */
  capture: number;
}

export const MODE_PARAMS: Record<CoolingMode, ModeParams> = {
  // Raised floor, no containment: cold supply to compensate, and nothing stops the exhaust coming back round.
  'open-air': { supplyC: 18, capture: 0 },
  // Hot aisle containment with rear-door exchangers: the door takes most of the heat at the cabinet.
  'contained-rdhx': { supplyC: 22, capture: 0.85 },
  // Cold plates take the die heat into water; the residual (memory, drives, power supplies) is all the air sees.
  'direct-liquid': { supplyC: 24, capture: 0.92 },
};

/** °C of inlet rise per kW of uncaptured rack heat, at the middle of a row. */
export const RECIRC_C_PER_KW = 0.45;
/** Extra recirculation at a row's end racks. */
export const END_WRAP = 1.35;

/** ASHRAE TC 9.9 recommended inlet envelope, °C. */
export const ASHRAE_LOW_C = 18;
export const ASHRAE_HIGH_C = 27;

export const HALL_ROWS = 6;
export const HALL_RACKS = 12;

/** Rack density in kW for row `r`, rack `c`: two 40 kW accelerator rows in the middle, 8–14 kW elsewhere. */
export function rackKw(r: number, c: number): number {
  if (r === 2 || r === 3) return 40;
  // A fixed, irregular pattern so the window reads as a real hall rather than a gradient.
  return 8 + ((r * 7 + c * 5) % 4) * 2;
}

/** Inlet temperature, °C, of one rack under `mode`, to one decimal. */
export function inletC(mode: CoolingMode, r: number, c: number): number {
  const { supplyC, capture } = MODE_PARAMS[mode];
  const wrap = c === 0 || c === HALL_RACKS - 1 ? END_WRAP : 1;
  const t = supplyC + RECIRC_C_PER_KW * rackKw(r, c) * (1 - capture) * wrap;
  return Math.round(t * 10) / 10;
}

/** The whole hall under `mode`, row by row. */
export function hallInlets(mode: CoolingMode): number[][] {
  return Array.from({ length: HALL_ROWS }, (_, r) => Array.from({ length: HALL_RACKS }, (_, c) => inletC(mode, r, c)));
}

/** Summary figures for a mode: hottest inlet, and the share of racks inside the ASHRAE envelope. */
export function hallSummary(mode: CoolingMode): { maxC: number; inEnvelope: number } {
  const all = hallInlets(mode).flat();
  const ok = all.filter((t) => t >= ASHRAE_LOW_C && t <= ASHRAE_HIGH_C).length;
  return { maxC: Math.max(...all), inEnvelope: ok / all.length };
}

/**
 * The stained-glass colour band for an inlet temperature: sapphire inside the cool half of the envelope, emerald in
 * the warm half, amber up to 32 °C, ruby beyond. Bands, not a gradient, so colour alone never carries the reading —
 * every pane also prints its figure.
 */
export type ThermalBand = 'cool' | 'warm' | 'hot' | 'over';

export function thermalBand(c: number): ThermalBand {
  if (c <= 22.5) return 'cool';
  if (c <= ASHRAE_HIGH_C) return 'warm';
  if (c <= 32) return 'hot';
  return 'over';
}
