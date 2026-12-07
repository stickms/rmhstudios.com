/**
 * RMH Cars (the Royal Mews): the allow-lists for the microsite's two `$param`
 * routes and the English head text their `head()` reads.
 *
 * Kept apart from the page components on purpose: what a route module touches
 * outside its component lands in the entry bundle every page of the site loads
 * (vite.config.ts, "routeTree.gen.ts imports all route modules"), so the heads
 * are a few short strings and the ride-class mapping, nothing else. The words a
 * visitor reads on the page live with the UI in `components/rmh-cars/`.
 */
import type { RideClassId } from '@/lib/rideshare/classes';

/** One URL slug per ride class: `/rmh-cars/models/$model`. Showroom order. */
export type ModelSlug = 'x' | 'comfort' | 'black' | 'green' | 'xl' | 'bike' | 'heli';

export const MODEL_SLUGS: readonly ModelSlug[] = ['x', 'comfort', 'black', 'green', 'xl', 'bike', 'heli'];

export const MODEL_CLASS: Readonly<Record<ModelSlug, RideClassId>> = {
  x: 'RMH_X',
  comfort: 'RMH_COMFORT',
  black: 'RMH_BLACK',
  green: 'RMH_GREEN',
  xl: 'RMH_XL',
  bike: 'RMH_BIKE',
  heli: 'RMH_HELI',
};

export function isModelSlug(value: string): value is ModelSlug {
  return (MODEL_SLUGS as readonly string[]).includes(value);
}

/** The slug for a ride class, so the apps can link a booked class to its model page. */
export function modelSlugFor(classId: string): ModelSlug | null {
  return MODEL_SLUGS.find((s) => MODEL_CLASS[s] === classId) ?? null;
}

/** The editorial pages served by `/rmh-cars/$page`. */
export type PageSlug = 'rideshare' | 'fares' | 'safety' | 'ownership' | 'heritage';

export const PAGE_SLUGS: readonly PageSlug[] = ['rideshare', 'fares', 'safety', 'ownership', 'heritage'];

export function isPageSlug(value: string): value is PageSlug {
  return (PAGE_SLUGS as readonly string[]).includes(value);
}

/** English `<title>` and description per model page. */
export const MODEL_HEAD: Readonly<Record<ModelSlug, readonly [title: string, description: string]>> = {
  x: ['RMH-X, the hackney of the Mews', 'The everyday five-door: four seats, the shape the whole fleet is drawn from.'],
  comfort: ['RMH-Comfort, the brougham', 'A long-wheelbase saloon with the cabin set back and a real boot.'],
  black: ['RMH-Black, the state landau', 'The executive saloon: the longest bonnet in the fleet under the lowest roof.'],
  green: ['RMH-Green, the Hummingbird', 'A one-box battery electric whose cabin starts at the nose.'],
  xl: ['RMH-XL, the charabanc', 'Three rows and six seats under the tallest roof on the road fleet.'],
  bike: ['RMH-Bike, the dandy horse', 'A pedal-assist e-bike for one, the smallest body in the Mews.'],
  heli: ['RMH-Heli, the balloon', 'A five-blade helicopter transfer: the one member of the Mews that leaves the road.'],
};

/** English `<title>` and description per editorial page. */
export const PAGE_HEAD: Readonly<Record<PageSlug, readonly [title: string, description: string]>> = {
  rideshare: ['Rideshare, the hire coach', 'Seven ride classes, an upfront fare and a vetted driver. Request a ride or drive.'],
  fares: ['The tariff', 'Every fare is $2.50 flag-fall, $1.20 a kilometre and $0.22 a minute, times the class.'],
  safety: ['Safety on the road', 'Reports within 30 days, two-way blocks, a chat that closes itself and vetted drivers.'],
  ownership: ['Ownership and service', 'What a driver’s own car needs to join the Mews, what it earns, and the care that keeps it there.'],
  heritage: ['From coach-house to kerb', 'The carriages each model descends from, and the words they left behind.'],
};
