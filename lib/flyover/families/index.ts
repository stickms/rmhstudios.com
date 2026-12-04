/**
 * The drawing families, loaded lazily per quality tier (Sprint 16 Wave 0 registry; plan §Engine API). Each value
 * imports a module that exports `family: DrawingFamily`.
 *
 * ANCHORED (plan §Shared files): a feature adds one line per family directly below its own anchor, before the blank
 * line (`grid: () => import('./grid'),`), and touches no other line. Before a family exists its line is absent.
 */
import type { DrawingFamily } from '../types';

export const FAMILIES: Record<string, () => Promise<{ family: DrawingFamily }>> = {
  // s16-05 grid-floor
  ribbon: () => import('./ribbon'),
  grid: () => import('./grid'),
  bands: () => import('./bands'),
  pulses: () => import('./pulses'),
  holes: () => import('./holes'),

  // s16-07 slabs
  slabs: () => import('./slabs'),

  // s16-08 rulers-callouts
  rulers: () => import('./rulers'),
  callouts: () => import('./callouts'),
  'scroll-hint': () => import('./scroll-hint'),

  // s16-09 globe-and-sidebar
  journey: () => import('./journey'),

  // s16-10 standing-headings
  headings: () => import('./headings'),

  // s16-11 keycaps-media
  keycaps: () => import('./keycaps'),
  media: () => import('./media'),
  featured: () => import('./featured'),

  // s16-13 engineering-marks
  marks: () => import('./marks'),
  inspect: () => import('./inspect'),

  // s16-14 formula-plots
  formulas: () => import('./formulas'),

  // s16-15 node-graphs
  graphs: () => import('./graphs'),
  map: () => import('./map'),

  // s16-16 wireframe-solids
  solids: () => import('./solids'),

  // s16-17 tumbling-cubes
  cubes: () => import('./cubes'),

  // s16-18 wireframe-models
  models: () => import('./models'),

  // s16-19 glide-runout
  runout: () => import('./runout'),

  // s16-22 runout-game
  game: () => import('../game/family'),
};
