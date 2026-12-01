/**
 * Unit conversion. Every unit in a category has a factor to the category's base unit (metre,
 * kilogram, litre, metre per second, square metre, byte, second); temperature converts through
 * kelvin. Results are rounded to 12 significant digits so 0.1 + 0.2 style noise never shows.
 */

export type UnitCategory = 'length' | 'mass' | 'volume' | 'temperature' | 'speed' | 'area' | 'data' | 'time';

export const UNIT_CATEGORIES: readonly UnitCategory[] = [
  'length',
  'mass',
  'volume',
  'temperature',
  'speed',
  'area',
  'data',
  'time',
];

export interface UnitDef {
  id: string;
  symbol: string;
  /** Multiply by this to reach the base unit. Unused for temperature. */
  factor: number;
  /** The ECMA-402 sanctioned unit name, when `Intl` can name it in the reader's language. */
  intl?: string;
}

const L = (id: string, symbol: string, factor: number, intl?: string): UnitDef => ({
  id,
  symbol,
  factor,
  ...(intl ? { intl } : {}),
});

export const UNITS: Record<UnitCategory, readonly UnitDef[]> = {
  length: [
    L('mm', 'mm', 0.001, 'millimeter'),
    L('cm', 'cm', 0.01, 'centimeter'),
    L('m', 'm', 1, 'meter'),
    L('km', 'km', 1000, 'kilometer'),
    L('in', 'in', 0.0254, 'inch'),
    L('ft', 'ft', 0.3048, 'foot'),
    L('yd', 'yd', 0.9144, 'yard'),
    L('mi', 'mi', 1609.344, 'mile'),
    L('nmi', 'nmi', 1852),
  ],
  mass: [
    L('mg', 'mg', 1e-6, 'milligram'),
    L('g', 'g', 0.001, 'gram'),
    L('kg', 'kg', 1, 'kilogram'),
    L('t', 't', 1000),
    L('oz', 'oz', 0.028349523125, 'ounce'),
    L('lb', 'lb', 0.45359237, 'pound'),
    L('st', 'st', 6.35029318, 'stone'),
  ],
  volume: [
    L('ml', 'mL', 0.001, 'milliliter'),
    L('l', 'L', 1, 'liter'),
    L('m3', 'm³', 1000),
    L('tsp', 'tsp', 0.00492892159375),
    L('tbsp', 'tbsp', 0.01478676478125),
    L('floz', 'fl oz', 0.0295735295625, 'fluid-ounce'),
    L('cup', 'cup', 0.2365882365),
    L('pt', 'pt', 0.473176473),
    L('qt', 'qt', 0.946352946),
    L('gal', 'gal (US)', 3.785411784, 'gallon'),
    L('galuk', 'gal (UK)', 4.54609),
  ],
  temperature: [L('c', '°C', 1, 'celsius'), L('f', '°F', 1, 'fahrenheit'), L('k', 'K', 1)],
  speed: [
    L('ms', 'm/s', 1),
    L('kmh', 'km/h', 1 / 3.6, 'kilometer-per-hour'),
    L('mph', 'mph', 0.44704, 'mile-per-hour'),
    L('kn', 'kn', 1852 / 3600),
    L('fts', 'ft/s', 0.3048),
  ],
  area: [
    L('mm2', 'mm²', 1e-6),
    L('cm2', 'cm²', 1e-4),
    L('m2', 'm²', 1),
    L('ha', 'ha', 10_000, 'hectare'),
    L('km2', 'km²', 1e6),
    L('in2', 'in²', 0.00064516),
    L('ft2', 'ft²', 0.09290304),
    L('yd2', 'yd²', 0.83612736),
    L('ac', 'ac', 4046.8564224, 'acre'),
    L('mi2', 'mi²', 2_589_988.110336),
  ],
  data: [
    L('bit', 'bit', 0.125, 'bit'),
    L('B', 'B', 1, 'byte'),
    L('KB', 'KB', 1e3, 'kilobyte'),
    L('MB', 'MB', 1e6, 'megabyte'),
    L('GB', 'GB', 1e9, 'gigabyte'),
    L('TB', 'TB', 1e12, 'terabyte'),
    L('KiB', 'KiB', 1024),
    L('MiB', 'MiB', 1024 ** 2),
    L('GiB', 'GiB', 1024 ** 3),
    L('TiB', 'TiB', 1024 ** 4),
  ],
  time: [
    L('ms_', 'ms', 0.001, 'millisecond'),
    L('s', 's', 1, 'second'),
    L('min', 'min', 60, 'minute'),
    L('h', 'h', 3600, 'hour'),
    L('d', 'd', 86_400, 'day'),
    L('wk', 'wk', 604_800, 'week'),
    L('mo', 'mo', 2_629_746, 'month'),
    L('yr', 'yr', 31_556_952, 'year'),
  ],
};

export function unitsOf(category: UnitCategory): readonly UnitDef[] {
  return UNITS[category];
}

function toKelvin(value: number, id: string): number {
  return id === 'c' ? value + 273.15 : id === 'f' ? ((value - 32) * 5) / 9 + 273.15 : value;
}

function fromKelvin(kelvin: number, id: string): number {
  return id === 'c' ? kelvin - 273.15 : id === 'f' ? ((kelvin - 273.15) * 9) / 5 + 32 : kelvin;
}

/** Round to 12 significant digits, which keeps the answer exact for any input a person types. */
export function tidy(n: number): number {
  return n === 0 || !Number.isFinite(n) ? n : Number(n.toPrecision(12));
}

/** Convert `value` between two units of one category. NaN when a unit is not in the category. */
export function convertUnit(category: UnitCategory, value: number, fromId: string, toId: string): number {
  const defs = UNITS[category];
  const from = defs.find((u) => u.id === fromId);
  const to = defs.find((u) => u.id === toId);
  if (!from || !to) return Number.NaN;
  if (category === 'temperature') return tidy(fromKelvin(toKelvin(value, fromId), toId));
  return tidy((value * from.factor) / to.factor);
}

/** The localized name of a unit when `Intl` knows it ("kilometer", "Kilometer", ...), else its symbol. */
export function unitName(locale: string, def: UnitDef): string {
  if (!def.intl) return def.symbol;
  try {
    const part = new Intl.NumberFormat(locale, { style: 'unit', unit: def.intl, unitDisplay: 'long' })
      .formatToParts(1)
      .find((p) => p.type === 'unit');
    return part?.value ?? def.symbol;
  } catch {
    return def.symbol;
  }
}
