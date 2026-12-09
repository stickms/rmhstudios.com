/**
 * The coach-house's two curves, the same values as `--c-ease` and `--c-door` in components/rmh-cars/rmh-cars.css, for
 * motion driven from script (the route draw, the fare roll). Measured on the references in
 * components/rmh-cars/REFERENCES.md: reveals settle on the first, door leaves and wipes cut on the second.
 */
export type Bezier = [number, number, number, number];

/** Reveals and settles: a quick start and a long, soft landing. */
export const CARS_EASE: Bezier = [0.25, 0.74, 0.22, 0.99];

/** Door leaves and wipes: a hard start and a soft landing. */
export const CARS_DOOR: Bezier = [0.7, 0, 0.4, 1];
