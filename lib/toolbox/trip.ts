/** Fuel and cost for a trip. Everything is converted to litres and kilometres, then back. */

export type EconomyUnit = 'mpg' | 'l100' | 'kml';
export type DistanceUnit = 'mi' | 'km';

const LITRES_PER_GALLON = 3.785411784;
const KM_PER_MILE = 1.609344;

/** Litres used per 100 km, from any of the three ways economy is quoted (mpg is US gallons). */
export function litresPer100km(economy: number, unit: EconomyUnit): number {
  if (!(economy > 0)) return Number.NaN;
  switch (unit) {
    case 'mpg':
      return (100 * LITRES_PER_GALLON) / (economy * KM_PER_MILE);
    case 'kml':
      return 100 / economy;
    case 'l100':
      return economy;
  }
}

export interface TripInput {
  distance: number;
  distanceUnit: DistanceUnit;
  economy: number;
  economyUnit: EconomyUnit;
  /** Per US gallon when economy is in mpg, otherwise per litre. */
  fuelPrice: number;
  roundTrip: boolean;
  people: number;
}

export interface TripResult {
  litres: number;
  gallons: number;
  cost: number;
  perPerson: number;
  /** Cost of each kilometre and each mile driven. */
  perKm: number;
  perMile: number;
}

export function tripCost(i: TripInput): TripResult {
  const km = (i.distanceUnit === 'mi' ? i.distance * KM_PER_MILE : i.distance) * (i.roundTrip ? 2 : 1);
  const litres = (km * litresPer100km(i.economy, i.economyUnit)) / 100;
  const pricePerLitre = i.economyUnit === 'mpg' ? i.fuelPrice / LITRES_PER_GALLON : i.fuelPrice;
  const cost = litres * pricePerLitre;
  return {
    litres,
    gallons: litres / LITRES_PER_GALLON,
    cost,
    perPerson: cost / Math.max(1, Math.round(i.people)),
    perKm: km === 0 ? 0 : cost / km,
    perMile: km === 0 ? 0 : cost / (km / KM_PER_MILE),
  };
}
