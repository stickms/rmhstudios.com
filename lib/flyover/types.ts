/**
 * The flyover's frozen engine contract (Sprint 16, Wave 0; `docs/autonomous/sprint-16/plan.md` §Engine API).
 *
 * Every feature codes against these types and nothing else of another feature's. The file is frozen after Wave 0: a
 * change is an integration decision recorded in the plan, never an implementer's edit. Framework-free (no React, no
 * DOM library), so `lib/flyover/**` stays in the strict island.
 */

export type FlyoverSetting = 'on' | 'off';
export type FlyoverState = 'unsupported' | 'off' | 'loading' | 'entering' | 'active' | 'paused' | 'leaving' | 'failed';
export type FlyoverOffReason =
  | 'unsupported'
  | 'app-route'
  | 'not-a-surface'
  | 'reduced-motion'
  | 'still'
  | 'forced-colors'
  | 'setting'
  | 'page-toggle'
  | 'failed';
export type PauseReason = 'hidden' | 'offscreen' | 'globe-open' | 'dialog' | 'game';
export type SurfaceKind = 'feed' | 'thread' | 'profile' | 'discovery' | 'inbox' | 'collection' | 'reading';
export type PlaneKind = 'row' | 'station' | 'title' | 'heading' | 'key' | 'media' | 'feature' | 'prose' | 'composer';
/** 0 planes only · 1 + floor, rulers, callouts · 2 + marks, formulas, slabs' walls · 3 everything, ambient at 30 Hz. */
export type QualityTier = 0 | 1 | 2 | 3;
export type LayerId = 'floor' | 'under' | 'margin' | 'over' | 'hud';
export type Channel = 'scroll' | 'layout' | 'transition' | 'pointer' | 'physics' | 'ambient';

export interface Viewport {
  w: number;
  h: number;
  dpr: number;
  scrollY: number;
  coarse: boolean;
  rtl: boolean;
  phone: boolean;
}
/** Document px. */
export interface DocRect {
  x: number;
  y: number;
  w: number;
  h: number;
}
/** The reading column, document px. */
export interface Strip {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** px, rad, rad, 0..1. */
export interface Pose {
  lift: number;
  stand: number;
  yaw: number;
  raise: number;
}
export interface Plane {
  readonly id: number;
  readonly el: HTMLElement;
  readonly kind: PlaneKind;
  rect: DocRect;
  pose: Pose;
  /** Index into bands, -1 when none. */
  band: number;
  readonly meta: { label?: string; time?: number; interactive: boolean };
}
export interface Band {
  id: string;
  start: number;
  end: number;
  label: string;
  tone: 0 | 1;
}

export interface Camera {
  /** 0 flat .. 1 settled (04). */
  progress: number;
  /** curves.rise(t), curves.fade(t). */
  rise: number;
  fade: number;
  fov: number;
  pitch: number;
  height: number;
  distance: number;
  focusY: number;
}
/** Viewport px. */
export interface Projection {
  x: number;
  y: number;
  depth: number;
  scale: number;
  visible: boolean;
}
export interface Geometry {
  camera(vp: Viewport, progress: number): Camera;
  ribbonAt(y: number, cam: Camera, vp: Viewport): { wy: number; wz: number; angle: number };
  project(x: number, y: number, lift: number, cam: Camera, vp: Viewport): Projection;
  /** A CSS `matrix3d(...)`. */
  planeMatrix(rect: DocRect, pose: Pose, cam: Camera, vp: Viewport): string;
}
export interface Ink {
  text: string;
  muted: string;
  border: string;
  bg: string;
  subtle: string;
  sans: string;
  mono: string;
}

export interface FrameContext {
  now: number;
  dt: number;
  /** The ambient clock, s (frozen when ambient is off). */
  time: number;
  vp: Viewport;
  cam: Camera;
  geometry: Geometry;
  strip: Strip;
  planes: readonly Plane[];
  bands: readonly Band[];
  ink: Ink;
  tier: QualityTier;
  ambient: boolean;
}
export interface DrawingPlaneSpec {
  layer: LayerId;
  kind: 'svg' | 'canvas' | 'div';
  rect: DocRect;
  pose?: Partial<Pose>;
  billboard?: boolean;
}
export interface DrawingPlane {
  readonly el: HTMLElement | SVGSVGElement | HTMLCanvasElement;
  /** For kind 'canvas'. */
  readonly ctx2d: CanvasRenderingContext2D | null;
  rect: DocRect;
  setPose(p: Partial<Pose>): void;
  setRect(r: DocRect): void;
  remove(): void;
}
export interface MarginRequest {
  family: string;
  side: 'start' | 'end' | 'either';
  y: number;
  h: number;
  w: number;
  minW?: number;
  priority: number;
  /**
   * The height (px) above the sheet the mark floats at. A lane's outer edge is where the sheet meets the viewport edge;
   * a mark standing above the sheet lands further out on the screen, so a floating family (the solids) asks for its
   * lane at its own height and is never granted room that reaches past the screen's edge.
   */
  z?: number;
}
export interface MarginSlot {
  readonly side: 'start' | 'end';
  readonly rect: DocRect;
  release(): void;
}
export interface HitRegion {
  id: string;
  cursor: 'grab' | 'pointer';
  /** Viewport px. */
  contains(vx: number, vy: number): boolean;
  onDown?(e: PointerEvent): boolean;
  onMove?(e: PointerEvent): void;
  onUp?(e: PointerEvent): void;
  onHover?(inside: boolean): void;
}
export interface FamilyContext {
  plane(spec: DrawingPlaneSpec): DrawingPlane;
  margins: { reserve(r: MarginRequest): MarginSlot | null };
  hit: { add(r: HitRegion): () => void };
  keepOut: { add(id: string, rect: () => DOMRect | null): () => void };
  request(ch: Channel): void;
  /** Filled by components/flyover/labels.ts and each feature's labels file. */
  labels: Readonly<Record<string, string>>;
  /** Intl, the page's locale. */
  format: { number(n: number, unit?: 'px' | 'meter' | 'degree'): string };
  on(ev: 'layout' | 'theme' | 'tier' | 'state', fn: () => void): () => void;
  /** sheet-click: a click that hit no content and no region. */
  on(ev: 'pointer' | 'sheet-click', fn: (e: PointerEvent | MouseEvent) => void): () => void;
  /** Publish data for another family (15 shares 'nodes'; 22 reads them). */
  share<T>(key: string, value: T): void;
  read<T>(key: string): T | undefined;
  state(): FlyoverState;
  /**
   * V-5: runs fn inside the next frame's read phase, while every posed plane's transform is cleared, so
   * getBoundingClientRect() and Range rects inside planes are flat document geometry (22's word boxes, 08's anchors).
   */
  measure(fn: () => void): void;
  /**
   * V-5: poses an element INSIDE a content plane relative to that plane (11's keycaps and propped pictures). The engine
   * writes `transform-style: preserve-3d` on the parent while any child is posed and restores both on release/teardown;
   * null when the parent has non-visible overflow (a child would be clipped flat). `setLocal` takes a matrix in the
   * parent's own untransformed coordinates (no perspective: the parent's matrix already projects).
   */
  child(el: HTMLElement, parent: Plane): ChildPlane | null;
}
export interface ChildPlane {
  readonly el: HTMLElement;
  readonly parent: Plane;
  setLocal(m: string | null): void;
  release(): void;
}
export type BandSource = (planes: readonly Plane[], now: number, zone: string) => Band[];
export interface DrawingFamily {
  id: string;
  minTier: QualityTier;
  ambient?: boolean;
  mount(ctx: FamilyContext): void;
  layout?(f: FrameContext): void;
  /** true = keep frames coming (physics or ambient). */
  frame(f: FrameContext): boolean;
  unmount(): void;
}
export interface FlyoverHandle {
  state(): FlyoverState;
  reason(): FlyoverOffReason | null;
  /** Shift + ~ (03). */
  togglePage(): void;
  on(ev: 'state', fn: (s: FlyoverState) => void): () => void;
  stop(): void;
}
