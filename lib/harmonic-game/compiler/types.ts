/**
 * The level source DSL (architecture.md §3.1): what a Harmonic chapter is written in.
 *
 * A level is convex brushes plus entities, in Source units (inches), Z up. The compiler
 * (`compileLevel`) turns it into an in-memory `BspFile` the unchanged engine runs on.
 * Environment-agnostic: no DOM.
 */

export interface Vec3 {
  x: number;
  y: number;
  z: number;
}

/** Texture placement on one face. */
export interface Face {
  material: string;
  /**
   * World size of one texture repeat, as a multiple of the material's `unitsPerRepeat`
   * (2 = the texture drawn twice as large). Default 1.
   */
  uScale?: number;
  vScale?: number;
  /** Offset in texels (Source `textureVecs` offset). Default 0. */
  uShift?: number;
  vShift?: number;
  /** Degrees, rotating the texture axes inside the face's projection. Default 0. */
  rotation?: number;
}

/** The six faces of a `box` brush. top = +Z, bottom = -Z, north = +Y, south = -Y, east = +X, west = -X. */
export type BoxFaceName = 'top' | 'bottom' | 'north' | 'south' | 'east' | 'west';

export type BrushContents = 'solid' | 'playerclip' | 'water' | 'window' | 'ladder';

export interface PlaneSource {
  /** Outward normal (need not be unit length; normalised by the compiler). */
  normal: Vec3;
  /** `normal · p <= dist` is inside the brush (before normalisation). */
  dist: number;
  /** Per-plane texture override (otherwise the brush's `material`). */
  face?: Face;
}

/** The two layers of the ship (story.md): 1971 and 2030. */
export type PhaseLayer = 'past' | 'present';

export interface BrushSource {
  /** Either an AABB or at least 4 half-space planes for a convex solid. */
  box?: { min: Vec3; max: Vec3 };
  planes?: PlaneSource[];
  /** Default face material. */
  material: string;
  /** Box-face overrides. */
  faces?: Partial<Record<BoxFaceName, Face>>;
  /** Default `'solid'`. */
  contents?: BrushContents;
  /**
   * Phase layer (H2.1; compiler/layers.ts). World brushes tagged `past`/`present` are grouped into
   * the auto `func_brush` models `harmonic_layer_past` / `harmonic_layer_present`; inside an
   * entity the tag sets the entity's layer. `'both'` / absent = unaffected.
   */
  layer?: 'both' | PhaseLayer;
}

export interface EntitySource {
  classname: string;
  origin?: Vec3;
  angles?: Vec3;
  keys?: Record<string, string>;
  /**
   * Brushes owned by this entity (func_door, func_brush, trigger_*): compiled to models[n]
   * and the key `model "*n"`. Brushes are in world coordinates (the model's rest position);
   * give `origin` only to offset the whole model, as `MapCollision` applies it.
   */
  brushes?: BrushSource[];
  /** Phase layer of the entity (written as the `layer` key when not `both`); brushes may imply it. */
  layer?: 'both' | PhaseLayer;
  /** Source I/O outputs: `"OnTrigger target,Input,param,delay,times"` (output name, a space, the value). */
  outputs?: string[];
}

export interface FogSource {
  /** 0..255 RGB. */
  color: [number, number, number];
  start: number;
  end: number;
  /** 0..1, default 1. */
  maxDensity?: number;
}

/** An axis-aligned room or open area for PVS-lite (H5.2). Declare small rooms before big outdoor zones. */
export interface VisZone {
  name: string;
  min: Vec3;
  max: Vec3;
}

/** The opening between two zones (a door, a window, an open boundary): must touch both zones' boxes. */
export interface VisPortal {
  a: string;
  b: string;
  min: Vec3;
  max: Vec3;
}

/**
 * Cheap visibility (H5.2): zones plus the portals between them. A cluster sees its own zones and every
 * zone within `hops` portals (default 2). Space no zone contains belongs to an implicit zone named
 * `outside` (rename with `outside`) that portals may name too.
 */
export interface VisSource {
  zones: VisZone[];
  portals: VisPortal[];
  hops?: number;
  outside?: string;
}

export interface LevelSource {
  id: string;
  title: string;
  /** Sky name written to worldspawn `skyname`. */
  sky?: string;
  /** Emitted as an `env_fog_controller` the renderer reads. */
  fog?: FogSource;
  /** Level-wide exposure outside any `trigger_harmonic_exposure` (H1.2); absent = `shelter` (no cold). */
  exposure?: 'outdoor' | 'shelter';
  /** Audio bed (`AreaId`) used outside any exposure volume that names its own. */
  exposureArea?: string;
  /**
   * Image grading (H7.2): the filmic tone map's camera exposure (1 = neutral; below 1 for snow-lit
   * daylight, above for dim interiors) and the bloom strength (0 or absent = the client default).
   * Not to be confused with `exposure`, which is the cold/shelter ruleset.
   */
  grade?: { exposure?: number; bloom?: number };
  /** The layer the player starts in (the controller's `startlayer`); default `'present'`. */
  startLayer?: PhaseLayer;
  /**
   * Level-wide fill light for the lightmap bake (H5.1): sRGB 0..255 colour times a linear intensity,
   * darkened by ambient occlusion. Absent = a very dim cold default.
   */
  ambientLight?: { color: [number, number, number]; intensity: number };
  /**
   * PVS-lite (H5.2). Absent or `'all'` = no visibility lump: everything is potentially visible
   * (`'all'` is the debug switch for a level that declares zones).
   */
  vis?: VisSource | 'all';
  world: BrushSource[];
  entities: EntitySource[];
}
