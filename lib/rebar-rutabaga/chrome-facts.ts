/**
 * Rebar & Rutabaga: the few computed facts the chrome's footer stamps (the maximalist redesign, 2026-12-17). Pure.
 */
import { COURSES } from './menu';

/** Water at serving temperature, in grams per cubic centimetre: the stand-in for every course's density. */
export const WATER_G_PER_CM3 = 1;

/**
 * Grams of one sphere of `diameterMm`, if it were water. Method: the volume of a sphere, pi/6 times the diameter cubed
 * (in centimetres), times the density of water. The kitchen's spheres are mostly water, so this is the weight of one
 * sphere of each course at the size it is served, not the weight of a portion.
 */
export function sphereGrams(diameterMm: number): number {
  const cm = diameterMm / 10;
  return (Math.PI / 6) * cm ** 3 * WATER_G_PER_CM3;
}

/** One sphere of each of the nine courses, summed, to one decimal. About 90.1 g. */
export function menuSphereGrams(courses: readonly { diameterMm: number }[] = COURSES): number {
  return Math.round(courses.reduce((sum, c) => sum + sphereGrams(c.diameterMm), 0) * 10) / 10;
}

/** The heaviest and lightest single sphere on the menu, in grams to two places. */
export function sphereGramRange(courses: readonly { diameterMm: number }[] = COURSES): { min: number; max: number } {
  const g = courses.map((c) => sphereGrams(c.diameterMm));
  return { min: Math.round(Math.min(...g) * 1000) / 1000, max: Math.round(Math.max(...g) * 10) / 10 };
}
