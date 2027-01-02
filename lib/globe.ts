/**
 * The site's sphere instrument — where a thing sits on a globe, and where that
 * lands on screen. Client-safe, pure, testable.
 *
 * ## Why this is one module and not three
 *
 * The site was navigated by a globe until 2026-12-29 (`lib/planet/` since): a wireframe
 * sphere you turn with a finger, with things pinned to its surface and a wave
 * that travels over the glass when you poke it. That object is this site's idiom
 * for "a set of things laid out on a surface you explore", and it is now read by
 * more than one page — the navigation hub, the Kaikai debt ledger
 * (`components/kaikai-debt/`), and the Rebar & Rutabaga menu
 * (`components/rebar-rutabaga/`), whose courses are spheres because the kitchen's
 * technique is spherification.
 *
 * Each of those is the same instrument reading different data, so the arithmetic
 * that makes it *that* instrument lives here, once: the same screen-handed axes
 * (x right, y **down**, z toward the viewer), the same perspective constant, the
 * same `globeK` foreshortening, the same thirteen-ring cage. Spheres on one site
 * that curved differently would be worse than one sphere.
 *
 * What does NOT live here is any particular globe's *map* — which quantity
 * becomes latitude, what a pin stands for, how far it is lifted off the surface.
 * That is the reading, and it belongs to the page doing the reading
 * (`lib/kaikai-debt/globe.ts`, `lib/rebar-rutabaga/menu.ts`).
 *
 * Ripples, springs and throw physics are not here either — they are
 * `lib/fluid.ts`, shared by every gesture surface on the site
 * (design-language §0.5). Do not re-derive either set locally.
 */

const DEG = Math.PI / 180;

/**
 * Perspective, as a multiple of the sphere's radius.
 *
 * This is the number that decides how much the sphere bulges, and it is the
 * reason this module exists: every globe on the site reads it from here, and the
 * CSS 3D stage of the navigation globe is handed the same value inline, so the
 * wireframe's transform and the pins' projection can never disagree.
 */
export const GLOBE_PERSP = 3.1;

/** Foreshortening at depth `z` on the unit sphere (z = 1 front, −1 back). */
export function globeK(z: number): number {
  return GLOBE_PERSP / (GLOBE_PERSP - z * 0.5);
}

/**
 * Usable latitude band, in degrees — how far from the equator a pin may be
 * placed. ±54° leaves the poles clear so nothing is unreachable (a point at a
 * pole could only be brought to the front by tilting past {@link PITCH_LIMIT}),
 * and leaves the cage's polar caps room to still read as a sphere rather than as
 * a barrel.
 */
export const LAT_SPAN_DEG = 54;

/** How far the sphere may be tilted, so the poles never come to the front. */
const PITCH_LIMIT = 62;

/** A point fixed to the sphere, with its direction cosines precomputed. */
export interface GlobeAnchor {
  latDeg: number;
  lonDeg: number;
  /** Unit direction in body space — screen-handed: x right, y DOWN, z to viewer. */
  bx: number;
  by: number;
  bz: number;
}

/**
 * Direction cosines for a latitude/longitude, in the same handedness the
 * navigation globe projects in.
 *
 * `y` is negated because screen coordinates grow downward: north on the globe
 * has to be up on the screen, and the alternative — flipping it at every draw
 * site — is how a globe ends up with its data upside down in one view only.
 */
export function anchorAt(latDeg: number, lonDeg: number): GlobeAnchor {
  const cl = Math.cos(latDeg * DEG);
  return {
    latDeg,
    lonDeg,
    bx: cl * Math.sin(lonDeg * DEG),
    by: -Math.sin(latDeg * DEG),
    bz: cl * Math.cos(lonDeg * DEG),
  };
}

/* -------------------------------------------------------------------------- */
/* The cage                                                                   */
/* -------------------------------------------------------------------------- */

/**
 * The wireframe's rings. Meridians in degrees of longitude, parallels in degrees
 * of latitude — the same thirteen circles the navigation globe is drawn from, so
 * the two spheres are recognisably the same object.
 */
export const MERIDIANS: readonly number[] = [0, 30, 60, 90, 120, 150];
export const PARALLELS: readonly number[] = [-60, -40, -20, 0, 20, 40, 60];

/** Samples per ring — a projected circle is a conic section, so it is polylined. */
export const RING_SAMPLES = 64;

/**
 * cos/sin of every ring sample angle, built once at module load.
 *
 * All rings are cut at the same angles, so these are constant for the lifetime
 * of the page. Recomputing them inside the sample loop costs ~1,700 trig calls
 * per frame to arrive at the same numbers — the exact waste the navigation
 * globe's cage records having measured.
 */
export const RING_COS = new Float64Array(RING_SAMPLES + 1);
export const RING_SIN = new Float64Array(RING_SAMPLES + 1);
for (let s = 0; s <= RING_SAMPLES; s++) {
  const theta = (s / RING_SAMPLES) * Math.PI * 2;
  RING_COS[s] = Math.cos(theta);
  RING_SIN[s] = Math.sin(theta);
}

/* -------------------------------------------------------------------------- */
/* Picking                                                                    */
/* -------------------------------------------------------------------------- */

/**
 * Clamp a tilt to the usable band, hard.
 *
 * The navigation globe rubber-bands past this limit (`rubberBandClamp` in
 * `lib/fluid.ts`) because it is a control with a gesture grammar. A globe that
 * is being *read* — a chart, a menu — wants the hard stop instead: a surface that
 * keeps sliding after you stop dragging it is one you cannot hold a value still
 * on. Pick per globe; both limits are this same number.
 */
export function clampPitch(pitchDeg: number): number {
  return pitchDeg < -PITCH_LIMIT ? -PITCH_LIMIT : pitchDeg > PITCH_LIMIT ? PITCH_LIMIT : pitchDeg;
}

/* -------------------------------------------------------------------------- */
/* Placement                                                                  */
/* -------------------------------------------------------------------------- */
