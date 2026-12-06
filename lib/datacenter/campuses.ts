/**
 * The estate, as data.
 *
 * Everything here is a fact a facilities drawing would carry — hall counts,
 * contracted power, the trailing PUE, and the hall's own dimensions. Prose is
 * NOT here: the pages call `t()` with literal keys, and `i18next-cli` cannot
 * see through a key read out of a catalog, so a description stored here would
 * never reach `locales/` and every locale would silently serve English.
 *
 * The `hall` on each entry is the real reason this file exists. It feeds
 * `hallHull` in `hall-hull.ts`, so the shape drawn beside a campus is that
 * campus's own building rather than the same picture six times.
 *
 * The fleet figures the pages quote (148 MW, PUE 1.12, 91% renewable, WUE 0.31,
 * 210 MW land banked, 14 GWh of heat exported) are DERIVED below from these rows
 * rather than typed into the copy, and `__tests__/campuses.test.ts` holds the
 * rows to them, so a campus edited here cannot quietly contradict the front page.
 */

import type { HallSpec } from './hall-hull';
import type { CampusId } from './campus-ids';

/** How a campus buys power. Spot grid power is reported as such and counts as 0% renewable. */
export type PowerSupply = 'wind-ppa' | 'solar-wind-ppa' | 'hydro' | 'solar-import' | 'spot-grid';

/** The cooling design a campus's halls were built around. */
export type CoolingDesign = 'rdhx' | 'free' | 'dlc' | 'adiabatic' | 'evaporative' | 'chilled';

export interface Campus {
  /** The slug of the campus's own page, `/rmh-datacenter/facilities/<id>`. */
  id: CampusId;
  /** The designation used everywhere the site refers to this site. */
  code: string;
  /** Cloud-style region name. */
  region: string;
  halls: number;
  /** Contracted utility capacity, megawatts. */
  megawatts: number;
  tier: string;
  /** Trailing twelve-month power usage effectiveness. */
  pue: number;
  certs: string;
  /** Committed capacity, 0…1. */
  committed: number;
  /** Where the meter turns thermal — the point a hall is scheduled to expand. */
  pressure: number;
  hall: HallSpec;
  /** Year the first hall went live. */
  opened: number;
  /** Carriers whose fibre enters the building. */
  carriers: number;
  /** Permitted, land-banked expansion beyond today's contract, megawatts. */
  landBankMw: number;
  supply: PowerSupply;
  /** Share of the campus's energy bought on a renewable PPA or from its own supply, 0…1. Certificates do not count. */
  renewable: number;
  /** Trailing twelve-month water usage effectiveness, litres per kWh of IT load. */
  wue: number;
  cooling: CoolingDesign;
  /** Waste heat sold into a district loop over the trailing twelve months, gigawatt hours. */
  heatExportGwh: number;
}

/** Units in a capacity meter. A rack is 42U; this is a rack seen from across the hall. */
export const METER_UNITS = 24;

export const CAMPUSES: Campus[] = [
  {
    id: 'ash-01',
    code: 'ASH-01',
    region: 'us-east',
    halls: 4,
    megawatts: 62,
    tier: 'Tier IV',
    pue: 1.09,
    certs: 'SOC 2 Type II · ISO 27001 · PCI DSS · HIPAA',
    committed: 0.87,
    pressure: 0.8,
    hall: {
      length: 96,
      width: 38,
      height: 16,
      square: 7,
      pitch: 0.2,
    },
    opened: 2014,
    carriers: 14,
    landBankMw: 60,
    supply: 'solar-wind-ppa',
    renewable: 1,
    wue: 0.42,
    cooling: 'rdhx',
    heatExportGwh: 0,
  },
  {
    id: 'dub-02',
    code: 'DUB-02',
    region: 'eu-west',
    halls: 3,
    megawatts: 28,
    tier: 'Tier III+',
    pue: 1.06,
    certs: 'SOC 2 Type II · ISO 27001 · ISO 50001 · GDPR',
    committed: 0.71,
    pressure: 0.8,
    hall: {
      length: 74,
      width: 34,
      height: 14,
      square: 6.4,
      pitch: 0.24,
    },
    opened: 2017,
    carriers: 9,
    landBankMw: 30,
    supply: 'wind-ppa',
    renewable: 1,
    wue: 0.05,
    cooling: 'free',
    heatExportGwh: 0,
  },
  {
    id: 'sin-01',
    code: 'SIN-01',
    region: 'ap-southeast',
    halls: 2,
    megawatts: 18,
    tier: 'Tier III+',
    pue: 1.28,
    certs: 'SOC 2 Type II · ISO 27001 · MTCS Level 3',
    committed: 0.84,
    pressure: 0.75,
    hall: {
      length: 58,
      width: 32,
      height: 18,
      square: 7.6,
      pitch: 0.14,
    },
    opened: 2019,
    carriers: 11,
    landBankMw: 12,
    supply: 'solar-import',
    renewable: 0.7,
    wue: 0.12,
    cooling: 'dlc',
    heatExportGwh: 0,
  },
  {
    id: 'fra-03',
    code: 'FRA-03',
    region: 'eu-central',
    halls: 3,
    megawatts: 22,
    tier: 'Tier III+',
    pue: 1.11,
    certs: 'SOC 2 Type II · ISO 27001 · C5 · GDPR',
    committed: 0.58,
    pressure: 0.8,
    hall: {
      length: 70,
      width: 30,
      height: 15,
      square: 6.8,
      pitch: 0.22,
    },
    opened: 2018,
    carriers: 18,
    landBankMw: 28,
    supply: 'wind-ppa',
    renewable: 1,
    wue: 0.45,
    cooling: 'adiabatic',
    heatExportGwh: 14,
  },
  {
    id: 'pdx-01',
    code: 'PDX-01',
    region: 'us-west',
    halls: 2,
    megawatts: 10,
    tier: 'Tier III',
    pue: 1.1,
    certs: 'SOC 2 Type II · ISO 27001',
    committed: 0.46,
    pressure: 0.8,
    hall: {
      length: 52,
      width: 28,
      height: 13,
      square: 6,
      pitch: 0.26,
    },
    opened: 2021,
    carriers: 6,
    landBankMw: 40,
    supply: 'hydro',
    renewable: 1,
    wue: 0.21,
    cooling: 'evaporative',
    heatExportGwh: 0,
  },
  {
    id: 'gru-01',
    code: 'GRU-01',
    region: 'sa-east',
    halls: 2,
    megawatts: 8,
    tier: 'Tier III',
    pue: 1.19,
    certs: 'SOC 2 Type II · ISO 27001 · LGPD',
    committed: 0.38,
    pressure: 0.8,
    hall: {
      length: 48,
      width: 30,
      height: 13,
      square: 6.2,
      pitch: 0.18,
    },
    opened: 2024,
    carriers: 7,
    landBankMw: 40,
    supply: 'spot-grid',
    renewable: 0,
    wue: 0.55,
    cooling: 'chilled',
    heatExportGwh: 0,
  },
];

/** The flagship, and the hall the front page draws. */
export const ANCHOR = CAMPUSES[0];

/** Contracted megawatts across the estate. */
export const TOTAL_MW = CAMPUSES.reduce((n, c) => n + c.megawatts, 0);
/** Independently powered and cooled halls across the estate. */
export const TOTAL_HALLS = CAMPUSES.reduce((n, c) => n + c.halls, 0);

/**
 * Fleet PUE, weighted by contracted power rather than averaged per site.
 *
 * An unweighted mean would let the 8 MW campus move the number as much as the
 * 62 MW one, which is how a fleet figure ends up flattering: the small, new,
 * efficient sites outnumber the big ones. Weighting by load is the only version
 * of this number a customer can check against a bill.
 */
export const FLEET_PUE = CAMPUSES.reduce((n, c) => n + c.pue * c.megawatts, 0) / TOTAL_MW;

/** Permitted, land-banked expansion across the estate, megawatts. */
export const TOTAL_LAND_BANK_MW = CAMPUSES.reduce((n, c) => n + c.landBankMw, 0);

/**
 * Renewable share of the estate's energy, weighted by contracted power for the same reason as {@link FLEET_PUE}.
 * Spot grid power counts as zero, however green the grid behind it is on a given day.
 */
export const FLEET_RENEWABLE = CAMPUSES.reduce((n, c) => n + c.renewable * c.megawatts, 0) / TOTAL_MW;

/** Fleet water usage effectiveness, litres per kWh of IT load, weighted by contracted power. */
export const FLEET_WUE = CAMPUSES.reduce((n, c) => n + c.wue * c.megawatts, 0) / TOTAL_MW;

/** Waste heat exported into district loops across the estate, gigawatt hours, trailing twelve months. */
export const TOTAL_HEAT_EXPORT_GWH = CAMPUSES.reduce((n, c) => n + c.heatExportGwh, 0);

/** Above this PUE a campus is reported in the warning tone rather than the accent. */
export const PUE_TARGET = 1.2;

/** A campus by its slug, or `undefined`. */
export function campusById(id: string): Campus | undefined {
  return CAMPUSES.find((c) => c.id === id);
}

/** Lit units in a meter, for a 0…1 ratio. */
export function meterUnits(ratio: number, units = METER_UNITS): number {
  return Math.round(Math.max(0, Math.min(1, ratio)) * units);
}
