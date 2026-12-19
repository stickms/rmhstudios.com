/**
 * The silo (RMH Research, 2026-12-17): the reader stands at the bottom of a very tall concrete silo, with white
 * light coming down from the opening far above. Sheets of paper hang on the curved wall, and they are the navigation.
 * Every list of the site is a place on that wall (place.ts), and every page that is read is one of those sheets,
 * brought to the reader and turned over. The page around this file is Room.tsx (and SiloHome.tsx, the room as a document), and the two meet at silo-types.ts. Everything here is
 * drawn by the studio's own code (silo-draw.ts): no model, no picture file, no texture pack.
 *
 * The site's name is painted on the concrete, in the gap between the ring and the row above it (`NAME_Y` in
 * silo-math.ts says why there). It is part of the wall: it does not turn with the sheets when they drift and does not
 * come down with them, and no sheet ever rests over it. It is decoration; the page's `h1` is the name a reader is
 * told. The short words the page sends as `decals` are painted the same way on each side of it, in smaller letters.
 * They are the only paint that answers a click (`onDecal`), a little above and below the strip so the target is 44
 * pixels tall, and the pointer becomes a hand over them.
 *
 * A place (`setPlace`, `fillPlace`, `setBack`). One list hangs at a time: the title sheet straight ahead in the eye row
 * (blank in the lobby, where it is the search sheet; elsewhere it prints the place's title and line), the content in
 * `placeSlot` order (outward from the title sheet: the neighbours, the sheets above them, then up the wall; on a tall
 * window a stack over the title sheet), and the way back in the row under the eye,
 * seen by looking down. The camera never rises: a row is brought to the eye by lowering every sheet by its height
 * (`rowHeight`). Going to another place (`setPlace`, `dir` from `tripDir`) sinks the present sheets and drops the new
 * ones from above, or lifts the present ones out and raises the new from below, in `TRAVEL_S` seconds; at most
 * `LEAVING_MAX` of the near sheets are carried out with shadows off, and the rest are put away at once. Every sheet
 * is at rest within `PLACE_REST_S`, and a sheet can be clicked while it falls. A place whose data has not come hangs
 * blank sheets, and `fillPlace` prints them where they hang, with no second fall. Under Still every change is one
 * frame. A vertical wheel moves the view by rows; pulling past the end leans the wall (`DETENT_LEAN`) and springs
 * back, and never travels (Next and Previous are sheets of the place). A finger, or any drag on a tall window, moves
 * rows when it goes along and turns the room when it goes across, which settles on the nearest sheet. A horizontal
 * wheel turns the room on a spring. A mouse dragging up or down tilts the view inside a clamp worked out from the
 * window's shape (`lookRange` in silo-math.ts), so neither the floor nor the opening comes into the frame, and a tilt
 * up springs back on release. A click on a sheet tells the page (`onGo`), and the page
 * answers with a travel or with `hold`. `face` turns the room to a sheet or a painted word the keyboard has reached.
 *
 * A page (`hold`, `release`). The sheet named by `from` lifts off the wall, travels to the reader and turns over
 * about its upright axis, and its back lands on `rect`, the box of the page's own element, to the pixel. The held
 * place is fixed in front of the camera (`holdPose` in silo-math.ts), so it does not depend on where the room is.
 * Meanwhile the room turns to the sheet and comes to its row, and dims by about a third. A page with no
 * sheet on the wall gets one for the trip, in a bare cell of its row (`guestSlot`). The paper is rigid: its
 * top edge makes the trip and its length grows to the page's length under the wall face before it is edge-on, so
 * nothing is ever squeezed. The front is the wall sheet's own drawing; the back is plain paper with a ruled edge
 * until the page's element takes over. `onPhase` reports `leaving`, `turning`, `arriving`, `held`, and `room` after
 * a `release`, which runs the same trip backwards. A `hold` while another sheet is out sends that one back and
 * brings the next in one movement.
 *
 * The element (`setSheetElement`, `sheetReady`). From edge-on, if the page has said its content is ready, the
 * element is the back of the sheet. Each frame this file writes `transform: matrix3d(...)` on it (`sheetMatrix3d`,
 * origin `0 0`) from the same pose its own back is drawn at, sets `data-silo-live` on it in the same frame and
 * hides its own back, so the swap happens where the sheet is one pixel wide. At `held` it clears the transform, the
 * origin and `will-change`, and the element is an ordinary part of the document. If the page is not ready the sheet
 * waits edge-on for at most 0.9 s and then finishes with its plain back. `dispose` clears whatever was written.
 *
 * Held. Once the sheet has landed and the room has stopped, this file draws one last frame, lets go of every
 * drawing outside the view, and asks for no more frames. The wheel listener is taken off the canvas and its
 * `touch-action` is `auto`, so the document scrolls under the pointer; the pointer is ignored but for a click on
 * the wall, which is `onDismiss`. `setHoldRect` refits in one frame, without a movement.
 *
 * The page owns the words, the data and the keyboard. This file owns the picture, the camera and the pointer, and
 * it is the only one that imports three.js, so the page can load it after first paint.
 *
 * Still (`still: true`, `setStill(true)`): no arrival, no fall, no drift, no spring, no trip and no blinking caret.
 * Every change is drawn finished, in one frame, and then the loop stops until the next change. A `hold` under
 * Still, or with `instant`, reports `held` at once and the element is never transformed.
 *
 * Cost, per frame (stated per design.md section 1). The loop draws only while something moves or changed, and
 * never while `setVisible(false)` or the tab is hidden. With motion on, the room drifts and dust falls at rest,
 * which the owner asked for; while that is all that moves, drawing is held to about 30 frames a second, and a turn, a
 * scroll, a fall, a hover or a travel takes it to the display's rate until it settles. Under Still at rest, and with a
 * leaf held under any setting, it draws nothing. Remeasured 2026-12-19 (sprint S6, the places model) by counting the calls the scene makes to the
 * graphics context (draw calls and the triangles they carry, and the size of every texture image handed over, with
 * mipmaps), on a development bundle in headless Chromium with software GL, 1280 x 800 at pixel ratio 1, with the Fields
 * place (26 field sheets and Topics) and the lobby (five places, twelve papers):
 *  - the lobby at rest: at most 15 draw calls and about 12,000 triangles in a frame; the Fields place at rest: at most
 *    42 calls and about 12,800 triangles;
 *  - the travel from the lobby to Fields under Still, one cut of 2 frames: at most 33 calls and 12,550 triangles in
 *    a frame (budget 94), and from Fields back 41 calls and 12,774 triangles in its one frame; a field (Biochemistry,
 *    eight papers and the way back) 41 calls, 12,774 triangles;
 *  - a leaf held: 0 frames drawn in 4 s (budget 0).
 * Changed after that count (2026-12-19, verification sprint), not remeasured: a held leaf dims the wall to 0.97 (`HOLD_DIM`, one uniform, no
 * new draw), and a window narrower than 0.8 repaints the four wall words once when its size changes (`decalOffsetsFor`), not per frame.
 * Texture memory (the sum of the images handed over, with mipmaps): 61 MB in the lobby, 59 MB at Fields (30 sheets
 * hang there), at most 68 MB at the cut to Fields, 47 MB with a leaf held (budget 80). A place hangs at most 47 sheets (`PLACE_ROWS`) on every device, so a
 * phone reaches every sheet the flat document lists, by scrolling height. On a weak device (`lite`: half-size drawings
 * near the eye, quarter-size far up the wall, no dust) the same Fields place, 27 sheets, measured 2026-12-19 in a 390 x
 * 844 touch window: the lobby at rest 20 calls, 12,286 triangles, 19 MB; the travel from the lobby to Fields at most 25
 * calls, 12,426 triangles, 24 MB; Fields at rest 25 calls and 24 MB; the room looking up at the fifth row 14 calls and
 * 18 MB. That is inside the budget (94 calls, 80 MB) with room to spare, because far sheets are small and the camera's
 * frustum drops what is out of view. The
 * software renderer used here manages only a few frames a second, so the frame counts of a travel (about 60 frames
 * drawn in 25 s) say nothing about a real graphics card; frame time was not measured on one. In main memory the page
 * keeps three sheet-sized canvases, one for each size; every sheet is drawn on one of them and sent to the graphics
 * card at once, six sheets a frame. One hemisphere light and one directional light, no shadow maps (each sheet's
 * shadow is a soft box drawn once and shared), no post-processing, no environment map. The pixel ratio is capped at 2
 * and again so the drawing buffer stays near 2.5 megapixels; under `lite` it is 1.
 */
import {
  ACESFilmicToneMapping,
  BackSide,
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  CircleGeometry,
  Color,
  CylinderGeometry,
  DirectionalLight,
  DoubleSide,
  Euler,
  FogExp2,
  FrontSide,
  Frustum,
  Group,
  HemisphereLight,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  PerspectiveCamera,
  PlaneGeometry,
  Points,
  PointsMaterial,
  Quaternion,
  Raycaster,
  RepeatWrapping,
  RingGeometry,
  SRGBColorSpace,
  Scene,
  Sphere,
  Sprite,
  SpriteMaterial,
  TorusGeometry,
  Vector2,
  Vector3,
  WebGLRenderer,
  type Material,
  type Texture,
} from 'three';
import type {
  CreateSiloScene,
  Place,
  PlaceSheet,
  PlaceState,
  SiloDecal,
  SiloFacing,
  SiloHold,
  SiloOptions,
  SiloPalette,
  SiloPhase,
  SiloRecord,
  SiloRect,
  SiloScene,
  SiloSearch,
} from './silo-types';
import { clamp } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import {
  ARRIVAL_PITCH,
  backFor,
  DECAL_FILL,
  DECAL_HIT_H,
  DECAL_PX_W,
  DECAL_W,
  EYE,
  FLOOR_Y,
  HEIGHT,
  HOLD_EDGE,
  HOLD_LIFT,
  DECAL_OFFSETS,
  NAME_COPIES,
  NAME_H,
  NAME_PX_H,
  NAME_PX_W,
  NAME_W,
  NAME_Y,
  PITCH,
  RADIUS as R,
  READ_FORWARD,
  SHEET_H,
  SHEET_OFF,
  SHEET_PX_H,
  SHEET_PX_W,
  SHEET_W,
  DETENT,
  DETENT_LEAN,
  LEAVING_MAX,
  TAU,
  TRAVEL_S,
  approach,
  backSlot,
  colAngle,
  cubicBezier,
  decalTheta,
  decalOffsetsFor,
  facingTurn,
  fovFor,
  guestSlot,
  holdPhase,
  holdPose,
  lookRange,
  pixelRatioFor,
  placeCapacity,
  placeDrop,
  PLACE_ROWS,
  PLACE_ROWS_LITE,
  rowAt,
  rowHeight,
  placeSlot,
  sheetMatrix3d,
  springStep,
  titleSlot,
  turnByColumns,
  viewHeightAt,
  wrapAngle,
  type Slot,
  RING_Y,
} from './silo-math';
import {
  concreteMaps,
  cssColour,
  cssLuminance,
  drawSearchSheet,
  drawSheet,
  drawFocusRing,
  drawTitleSheet,
  drawWallName,
  drawWordRing,
  fontSpecs,
  glowCanvas,
  hazeCanvas,
  makeCanvas,
  shadowCanvas,
  stainsCanvas,
  vignetteCanvas,
  type Ctx,
  type SheetRole,
  type SheetStyle,
} from './silo-draw';

const UP = Math.PI / 2;
/** The address of the lobby, whose title sheet is the blank one. */
const LOBBY = '/rmh-research';
/** How far the leaving place's sheets travel, in metres, while the travel's own curve runs. */
const LEAVE_DISTANCE = 16;
/** The room's own colours: the haze the shaft fades into, the steel of the hoops, the lights. */
const HAZE = 0xe9edf0;
const STEEL = 0x6a7077;
/** How much of the light the painted name gives back. The wall's own share at the eye is about a tenth. */
const NAME_TONE = 0xf2f0e8;
/** The light the paint gives back, and how little of its wear is left in the stroke (4.5:1 against the concrete, as drawn). */
const PAINT_GLOW = 0.3;
const PAINT_WEAR = 0.3;
const SLAB = 0x8e9499;
const FLOOR = 0x1b1c1d;
const SKY_LIGHT = 0xffffff;
const GROUND_LIGHT = 0x2c2f33;
const SUN = 0xfff8ee;
/** The white-out on arrival lifts over this long, on the CSS `ease` curve. */
const ARRIVAL_S = 3.6;
const ARRIVAL_LOOK_S = 2.6;
const easeOut = cubicBezier(0.25, 0.1, 0.25, 1);
/** How much of its own colour a sheet gives off, so its ink stays readable in the dim foot of the silo. */
const GLOW_PALE = 0.32;
const GLOW_DARK = 0.6;
/**
 * A sheet's trip from the wall to the reader, in seconds, and its trip back, which is quicker. Both run on one
 * symmetric curve, so the sheet is edge-on at the middle of the trip and at the middle of the time.
 */
const FLIGHT_S = 0.95;
const RETURN_S = 0.7;
const easeTrip = cubicBezier(0.45, 0, 0.55, 1);
/** The longest a sheet waits edge-on for the page's content. */
const EDGE_WAIT_S = 0.9;
/** How long the scene's own sheet stays at the held pose after `held` is reported, so the page's element is up first. */
const LINGER_MS = 250;
/** The turn spring while a sheet is out: stiffer than the room's own and critically damped. */
const HOLD_TURN_K = 60;
const HOLD_TURN_C = 15.5;
/** How much of the room's light is taken away behind a held sheet: nearly all, so no sheet or word of the wall shows beside or below it at 1280 (a word at 0.88 still read). */
const HOLD_DIM = 0.97;
/** The title sheet stands this far off the wall toward the reader, so it is the clearest sheet in the frame. */
const TITLE_STAND = 0.2;
/** The resting tilt on a tall window: higher, so the title sheet and the sheets stacked over it are in the frame. */
const TALL_PITCH = 0.42;
/** The attribute the scene sets on the live sheet element while that element is what the reader sees. */
const LIVE_ATTR = 'data-silo-live';
/**
 * The order things are drawn in after the concrete: the darkened edges of the frame, then the sheets, then the
 * haze, glow and dust, then the white-out. The sheets go after the darkening so their ink keeps its contrast out to
 * the corners of the frame. To be drawn there they sit in the blended pass, though nothing of them is see-through.
 * The painted name goes first of all the blended things, so the weathering and the sheets' shadows fall across it.
 */
const ORDER_PAINT = -1;
const ORDER_EDGES = 20;
const ORDER_SHEET = 22;
const ORDER_AIR = 24;
/** The dimming behind a held sheet goes over the room and its air; the travelling sheet is drawn after it. */
const ORDER_DIM = 26;
const ORDER_HELD = 27;
const ORDER_VEIL = 30;
const OVER_EDGES = { transparent: true, forceSinglePass: true } as const;

type SheetGfx = {
  group: Group;
  mesh: Mesh<BufferGeometry, MeshStandardMaterial>;
  shadow: Mesh<BufferGeometry, MeshBasicMaterial>;
  tex: CanvasTexture;
  /** The size its drawing was sent at, as a share of the full sheet. 0 when the graphics card holds none. */
  scale: number;
  /** False until its drawing has been sent to the graphics card; it stays hidden until then. */
  painted: boolean;
};

type Sheet = {
  /**
   * `title` is the blank sheet straight ahead. `content` hangs in a place by `placeSlot`, `back` on the way back, and
   * `guest` is a sheet hung for a page that has none of its own on the wall; it is gone when it returns.
   */
  kind: 'title' | 'content' | 'back' | 'guest';
  /** The place's slot number (content), or the cell of the way back. */
  index: number;
  slot: Slot;
  record: SiloRecord | null;
  current: boolean;
  /** What the sheet is to the reader (`SheetRole`); a leaf has none. */
  role: SheetRole | undefined;
  gfx: SheetGfx | null;
  y: number;
  delay: number;
  /** How fast it closes the gap to its slot, per second. */
  rate: number;
  lift: number;
  /** A small fixed lean, so the sheets do not hang like tiles. */
  lean: number;
  theta: number;
  /** A sheet of the place that left, on its way out: how far through the travel it is, and which way it goes. */
  out: { t: number; sink: 1 | -1; y0: number } | null;
};

const inert = (): SiloScene => ({
  setSearch() {},
  setName() {},
  setPalette() {},
  setDir() {},
  setStill() {},
  setVisible() {},
  face() {},
  blur() {},
  turnBy() {},
  hold() {},
  release() {},
  setSheetElement() {},
  sheetReady() {},
  setHoldRect() {},
  setDecals() {},
  resize() {},
  dispose() {},
  setPlace() {},
  fillPlace() {},
  setBack() {},
  rowBy() {},
});

export const createSiloScene: CreateSiloScene = (canvas: HTMLCanvasElement, options: SiloOptions): SiloScene => {
  let renderer: WebGLRenderer;
  try {
    renderer = new WebGLRenderer({ canvas, antialias: !options.lite, powerPreference: 'high-performance' });
  } catch {
    // no WebGL at all: the page shows its flat form
    queueMicrotask(() => options.onLost());
    return inert();
  }
  // What the build has made so far, as steps that take it back. A build that throws part way (no 2D canvas for a
  // drawing, say) runs them and gives the graphics card back before the error reaches the page.
  const undo: (() => void)[] = [];
  try {
    return build(canvas, options, renderer, undo);
  } catch (err) {
    for (const step of undo.splice(0).reverse()) step();
    renderer.dispose();
    renderer.forceContextLoss();
    throw err;
  }
};

function build(canvas: HTMLCanvasElement, options: SiloOptions, renderer: WebGLRenderer, undo: (() => void)[]): SiloScene {
  const lite = options.lite;
  renderer.toneMapping = ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.02;

  const scene = new Scene();
  scene.background = new Color(HAZE);
  scene.fog = new FogExp2(HAZE, 0.017);
  const camera = new PerspectiveCamera(62, 1, 0.05, 140);
  camera.rotation.order = 'YXZ';
  scene.add(camera);

  const geos: BufferGeometry[] = [];
  const mats: Material[] = [];
  const texs: Texture[] = [];
  const extras: { dispose(): void }[] = [];
  const geo = <T extends BufferGeometry>(g: T): T => (geos.push(g), g);
  const mat = <T extends Material>(m: T): T => (mats.push(m), m);
  const tex = (c: HTMLCanvasElement, srgb = true): CanvasTexture => {
    const t = new CanvasTexture(c);
    if (srgb) t.colorSpace = SRGBColorSpace;
    t.anisotropy = lite ? 2 : 8;
    texs.push(t);
    return t;
  };
  undo.push(() => {
    for (const g of geos) g.dispose();
    for (const m of mats) m.dispose();
    for (const t of texs) t.dispose();
    for (const x of extras) x.dispose();
    scene.clear();
  });

  /* ---------- state ---------- */
  let still = options.still;
  let visible = true;
  let disposed = false;
  let lost = false;
  let palette: SiloPalette = options.palette;
  let style: SheetStyle = { ...palette, rtl: options.dir === 'rtl' };
  let glow = GLOW_PALE;
  let search: SiloSearch = { ...options.search };
  let name = options.name;
  let searching = false;
  let caret = true;
  let caretT0 = 0;
  let dismissing = false;
  undo.push(() => {
    disposed = true;
  });

  let turn = 0;
  let vel = 0;
  let target = 0;
  let free = false;
  let orb = 0;
  let h = EYE;
  let hTo = EYE;
  let hv = 0;
  let hFree = false;
  /** The row of the place the room rests at when no sheet is held (0 is the eye row). */
  let home = 0;
  let rowReported = 0;
  /** The deepest row that holds a sheet, and the unclamped height while the wheel pulls past either end. */
  let rowMax = 0;
  let hRaw = EYE;
  /** The resting tilt: `PITCH`, or `TALL_PITCH` on a tall window. */
  let rest = PITCH;
  let pitch = PITCH;
  let pitchTo = rest;
  let pitchRate = 3.2;
  let look = 0;
  let standBack = backFor(1.6);
  let lookMin = -0.4;
  let lookMax = 1.25;
  /** 0 on the wall, 1 with a sheet held at the reader. */
  let rd = 0;
  let hover: Sheet | null = null;
  let hoverRecord: SiloRecord | null = null;
  let hoverDecal = -1;
  let mx = 0;
  let my = 0;
  let wheelT = 0;
  // The white-out and the long first fall belong to the lobby: a deep link to another place, or to a page, is settled.
  let arriving = !still && !options.hold && (!options.place || options.place.id === LOBBY);
  let arrivalT0 = -1;
  let firstFrame = false;

  const rnd = mulberry32(12);

  /* ---------- the room ---------- */
  const arc = (r: number, height: number, seg: number, fu: (u: number) => number, hs = 1): CylinderGeometry => {
    const g = geo(new CylinderGeometry(r, r, height, seg, hs, true, 0, TAU));
    const uv = g.getAttribute('uv');
    for (let i = 0; i < uv.count; i++) uv.setX(i, fu(uv.getX(i)));
    return g;
  };
  const wallH = HEIGHT - FLOOR_Y;
  const wallY = FLOOR_Y + wallH / 2;
  const tile = lite ? 512 : 1024;
  const maps = concreteMaps(tile);
  const concrete = tex(maps.albedo);
  const relief = tex(maps.normal, false);
  for (const t of [concrete, relief]) {
    t.wrapS = t.wrapT = RepeatWrapping;
    t.repeat.set(6, (23 * wallH) / HEIGHT);
  }
  {
    // the wall: dark at the foot, lit toward the top
    const g = arc(R, wallH, 120, (u) => 0.5 - u, 48);
    const pos = g.getAttribute('position');
    const col = new Float32Array(pos.count * 3);
    for (let i = 0; i < pos.count; i++) {
      const t = clamp((pos.getY(i) + wallY) / 84, 0, 1);
      const v = 0.1 + 0.9 * t * t * (3 - 2 * t);
      col[i * 3] = v;
      col[i * 3 + 1] = v;
      col[i * 3 + 2] = v * 1.02;
    }
    g.setAttribute('color', new BufferAttribute(col, 3));
    const wall = new Mesh(
      g,
      mat(
        new MeshStandardMaterial({
          map: concrete,
          normalMap: relief,
          normalScale: new Vector2(0.8, 0.8),
          roughness: 0.93,
          vertexColors: true,
          side: BackSide,
        }),
      ),
    );
    wall.position.y = wallY;
    scene.add(wall);
  }
  {
    const st = tex(stainsCanvas(lite ? 256 : 512, lite ? 512 : 1024));
    st.wrapS = RepeatWrapping;
    const stains = new Mesh(
      arc(R - 0.012, wallH, 96, (u) => u * 2),
      mat(new MeshBasicMaterial({ map: st, transparent: true, depthWrite: false, side: BackSide, fog: false })),
    );
    stains.position.y = wallY;
    scene.add(stains);
  }
  // The site's name, painted on the concrete long ago: a skin of pale paint a few millimetres inside the wall, lit
  // by the room's own lights and carrying the wall's own relief (the same normal map, laid as the wall lays it), so
  // the lift lines and tie holes run through the letters. Its drawing is worn by the concrete's tone under it
  // (`paintName`). At the eye the wall stands in near darkness, so the paint is pale: dark paint would not show.
  // The words beside it (`decals`) are the same paint in smaller letters, each on a patch of its own.
  const half = lite ? 0.5 : 1;
  const nameCanvas = makeCanvas(NAME_PX_W * half, NAME_PX_H * half, true);
  const nameTex = tex(nameCanvas.canvas);
  const nameArc = NAME_W / R;
  const decalArc = DECAL_W / R;
  /** Where a point of the wall falls on the concrete tile: `theta` round the wall, `y` above the old floor line. */
  const tileU = (theta: number): number => concrete.repeat.x * (0.5 - theta / TAU);
  const tileV = (y: number): number => ((y - FLOOR_Y) / wallH) * concrete.repeat.y;
  const reliefOnPaint = relief.clone();
  // the same picture on the graphics card as the wall's; only where it is read from differs
  reliefOnPaint.channel = 1;
  reliefOnPaint.repeat.set(1, 1);
  reliefOnPaint.needsUpdate = true;
  texs.push(reliefOnPaint);
  const wallPaint = (map: CanvasTexture): MeshStandardMaterial =>
    mat(
      new MeshStandardMaterial({
        map,
        normalMap: reliefOnPaint,
        normalScale: new Vector2(0.8, 0.8),
        roughness: 0.93,
        color: NAME_TONE,
        emissive: SKY_LIGHT,
        emissiveIntensity: PAINT_GLOW,
        side: BackSide,
        transparent: true,
        depthWrite: false,
      }),
    );
  /** A patch of the name's strip, `arc` radians wide about `theta`, with the wall's relief laid under it. */
  const wallPatch = (theta: number, arc: number, segments: number): CylinderGeometry => {
    const start = theta - arc / 2;
    const g = new CylinderGeometry(R - 0.006, R - 0.006, NAME_H, segments, 1, true, start, arc);
    const pos = g.getAttribute('position');
    const uv = g.getAttribute('uv');
    const onTile = new Float32Array(uv.count * 2);
    for (let i = 0; i < uv.count; i++) {
      const u = uv.getX(i);
      onTile[i * 2] = tileU(start + u * arc);
      onTile[i * 2 + 1] = tileV(NAME_Y + pos.getY(i));
      // seen from inside, the angle grows to the left
      uv.setX(i, 1 - u);
    }
    g.setAttribute('uv1', new BufferAttribute(onTile, 2));
    return g;
  };
  const painted = (g: BufferGeometry, m: MeshStandardMaterial): Mesh<BufferGeometry, MeshStandardMaterial> => {
    const patch = new Mesh(g, m);
    patch.position.y = NAME_Y;
    patch.renderOrder = ORDER_PAINT;
    scene.add(patch);
    return patch;
  };
  {
    const paint = wallPaint(nameTex);
    // the first is straight ahead on arrival, over the blank sheet
    for (let k = 0; k < NAME_COPIES; k++) painted(geo(wallPatch(Math.PI + (k * TAU) / NAME_COPIES, nameArc, 12)), paint);
  }
  /** The concrete tile's tone, kept only while a run of patches reads it. */
  let tileTone: Uint8ClampedArray | null = null;
  /** The concrete's tone under each point of a patch `arc` wide about `theta`, read from the tile. 214 is plain concrete. */
  const grainUnder = (theta: number, arc: number, w: number, hh: number): Uint8Array => {
    const side = maps.albedo.width;
    if (!tileTone) {
      tileTone = maps.albedo.getContext('2d')?.getImageData(0, 0, side, side).data ?? null;
      queueMicrotask(() => {
        tileTone = null;
      });
    }
    const tone = tileTone;
    const frac = (v: number): number => v - Math.floor(v);
    const out = new Uint8Array(w * hh).fill(184);
    for (let y = 0; tone && y < hh; y++) {
      const py = Math.min(side - 1, Math.floor((1 - frac(tileV(NAME_Y + (0.5 - (y + 0.5) / hh) * NAME_H))) * side));
      for (let x = 0; x < w; x++) {
        const px = Math.min(side - 1, Math.floor(frac(tileU(theta + (0.5 - (x + 0.5) / w) * arc)) * side));
        out[y * w + x] = tone[(py * side + px) * 4] ?? 184;
      }
    }
    return out;
  };
  const grainOf =
    (under: Uint8Array, c: HTMLCanvasElement) =>
    (u: number, v: number): number =>
      (under[Math.min(c.height - 1, Math.floor(v * c.height)) * c.width + Math.min(c.width - 1, Math.floor(u * c.width))] ?? 184) / 214;
  // the other patches of the name stand whole tiles away, so the first one's reading fits them
  let nameGrain: Uint8Array | null = null;
  const paintName = (): void => {
    if (lost) return;
    const { canvas: c, ctx } = nameCanvas;
    nameGrain ??= grainUnder(Math.PI, nameArc, c.width, c.height);
    drawWallName(ctx, c.width, c.height, name, palette.font, style.rtl, grainOf(nameGrain, c), undefined, PAINT_WEAR);
    nameTex.needsUpdate = true;
    touch();
  };

  type DecalGfx = {
    canvas: HTMLCanvasElement;
    ctx: Ctx;
    tex: CanvasTexture;
    paint: MeshStandardMaterial;
    /** One patch beside each painting of the name. */
    patches: Mesh<BufferGeometry, MeshStandardMaterial>[];
    grain: Uint8Array | null;
  };
  let decals: SiloDecal[] = options.decals.slice(0, DECAL_OFFSETS.length);
  /** Where each word stands: `DECAL_OFFSETS`, brought in on a tall window so no word is cut by the frame's side. */
  let decalOffs: readonly number[] = DECAL_OFFSETS;
  let decalGeos: BufferGeometry[] = [];
  undo.push(() => {
    for (const g of decalGeos) g.dispose();
  });
  const noGeo = geo(new BufferGeometry());
  const decalGfx: DecalGfx[] = DECAL_OFFSETS.map(() => {
    const { canvas: c, ctx } = makeCanvas(DECAL_PX_W * half, NAME_PX_H * half, true);
    const t = tex(c);
    const paint = wallPaint(t);
    const patches = Array.from({ length: NAME_COPIES }, () => painted(noGeo, paint));
    for (const m of patches) m.visible = false;
    return { canvas: c, ctx, tex: t, paint, patches, grain: null };
  });
  /** Put every word's patches where the reading direction wants them. The order mirrors under 'rtl'. */
  const placeDecals = (): void => {
    for (const g of decalGeos) g.dispose();
    decalGeos = [];
    decalGfx.forEach((d, i) => {
      d.grain = null;
      d.patches.forEach((m, k) => {
        const g = wallPatch(decalTheta(i, k, style.rtl, decalOffs), decalArc, 5);
        decalGeos.push(g);
        m.geometry = g;
      });
    });
  };
  placeDecals();
  const paintDecals = (): void => {
    if (lost) return;
    decalGfx.forEach((d, i) => {
      const decal = decals[i];
      for (const m of d.patches) m.visible = !!decal;
      if (!decal) return;
      const { canvas: c, ctx } = d;
      d.grain ??= grainUnder(decalTheta(i, 0, style.rtl, decalOffs), decalArc, c.width, c.height);
      drawWallName(ctx, c.width, c.height, decal.text, palette.font, style.rtl, grainOf(d.grain, c), DECAL_FILL, PAINT_WEAR);
      if (i === focusedDecal) drawWordRing(ctx, c.width, c.height);
      d.tex.needsUpdate = true;
    });
    touch();
  };
  {
    // steel hoops high in the shaft, one draw
    const ys: number[] = [];
    for (let y = 66; y < HEIGHT - 4; y += 9.5) ys.push(y);
    const hoops = new InstancedMesh(
      geo(new TorusGeometry(R - 0.05, 0.075, 6, lite ? 64 : 128).rotateX(UP).scale(1, 1.6, 1)),
      mat(new MeshStandardMaterial({ color: STEEL, metalness: 0.25, roughness: 0.5 })),
      ys.length,
    );
    const m4 = new Matrix4();
    ys.forEach((y, i) => hoops.setMatrixAt(i, m4.makeTranslation(0, y, 0)));
    hoops.instanceMatrix.needsUpdate = true;
    hoops.computeBoundingSphere();
    extras.push(hoops);
    scene.add(hoops);
  }
  {
    // the floor is never in the frame (the tilt clamp sees to it); it only closes the room
    const floor = new Mesh(geo(new CircleGeometry(R, 48)), mat(new MeshBasicMaterial({ color: FLOOR })));
    floor.rotation.x = -UP;
    floor.position.y = FLOOR_Y;
    scene.add(floor);
    // the opening, and the light it lets in
    const slab = new Mesh(
      geo(new RingGeometry(R * 0.66, R, 64)),
      mat(new MeshBasicMaterial({ color: SLAB, side: DoubleSide })),
    );
    slab.rotation.x = UP;
    slab.position.y = HEIGHT;
    scene.add(slab);
    const sky = new Mesh(geo(new CircleGeometry(R * 0.66, 64)), mat(new MeshBasicMaterial({ color: SKY_LIGHT, fog: false })));
    sky.rotation.x = UP;
    sky.position.y = HEIGHT + 0.2;
    scene.add(sky);
  }
  const glowTex = tex(glowCanvas(lite ? 128 : 256));
  for (const [y, s, o] of [
    [HEIGHT - 4, 60, 1],
    [82, 40, 0.6],
    [56, 26, 0.3],
    [30, 15, 0.12],
  ] as const) {
    const sp = new Sprite(
      mat(new SpriteMaterial({ map: glowTex, transparent: true, opacity: o, depthWrite: false, depthTest: false, fog: false })),
    );
    sp.position.y = y;
    sp.scale.setScalar(s);
    sp.renderOrder = ORDER_AIR;
    scene.add(sp);
  }
  {
    const shaft = new Mesh(
      geo(new CylinderGeometry(R * 0.66, R * 0.62, HEIGHT, 48, 1, true)),
      mat(
        new MeshBasicMaterial({
          map: tex(hazeCanvas()),
          transparent: true,
          opacity: 0.34,
          depthWrite: false,
          side: DoubleSide,
          fog: false,
        }),
      ),
    );
    shaft.position.y = HEIGHT / 2;
    shaft.renderOrder = ORDER_AIR;
    scene.add(shaft);
  }
  scene.add(new HemisphereLight(SKY_LIGHT, GROUND_LIGHT, 1.15));
  {
    const sun = new DirectionalLight(SUN, 5);
    sun.position.set(3.5, 100, 2.5);
    scene.add(sun);
  }
  let dust: Points<BufferGeometry, PointsMaterial> | null = null;
  if (!lite) {
    const n = 420;
    const dp = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) {
      const a = rnd() * TAU;
      const r = Math.sqrt(rnd()) * 3.4;
      dp[i * 3] = Math.cos(a) * r;
      dp[i * 3 + 1] = rnd() * 40;
      dp[i * 3 + 2] = Math.sin(a) * r;
    }
    const dg = geo(new BufferGeometry());
    dg.setAttribute('position', new BufferAttribute(dp, 3));
    dust = new Points(
      dg,
      mat(new PointsMaterial({ map: glowTex, color: SKY_LIGHT, size: 0.07, transparent: true, opacity: 0.75, depthWrite: false })),
    );
    dust.frustumCulled = false;
    dust.renderOrder = ORDER_AIR + 1;
    scene.add(dust);
  }

  // two flat layers fixed to the camera: the darkening toward the frame's edges, and the white-out on arrival
  const quad = geo(new PlaneGeometry(1, 1));
  const overlay = (m: MeshBasicMaterial, order: number): Mesh<BufferGeometry, MeshBasicMaterial> => {
    const q = new Mesh(quad, mat(m));
    q.position.z = -1;
    q.renderOrder = order;
    q.frustumCulled = false;
    camera.add(q);
    return q;
  };
  const flat = { transparent: true, depthTest: false, depthWrite: false, fog: false, toneMapped: false } as const;
  const vignette = overlay(new MeshBasicMaterial({ map: tex(vignetteCanvas()), ...flat }), ORDER_EDGES);
  const veil = overlay(new MeshBasicMaterial({ color: SKY_LIGHT, opacity: 1, ...flat }), ORDER_VEIL);
  veil.visible = arriving;

  /* ---------- the sheets ---------- */
  const curve = (w: number, height: number): PlaneGeometry => {
    const g = geo(new PlaneGeometry(w, height, 14, 1));
    const p = g.getAttribute('position');
    for (let i = 0; i < p.count; i++) p.setZ(i, R - Math.sqrt(R * R - p.getX(i) ** 2));
    g.computeVertexNormals();
    return g;
  };
  const sheetGeo = curve(SHEET_W, SHEET_H);
  const shadowGeo = curve(SHEET_W * 1.16, SHEET_H * 1.1);
  const shadowTex = tex(shadowCanvas());
  // Three sizes of drawing. The blank sheet and a sheet on its way to the reader are drawn at full size, since they
  // are seen close up. A sheet near the eye is drawn at three quarters, which is still more pixels than it covers on
  // the wall. A sheet far up the shaft is drawn at three eighths, and one that hangs under the floor keeps no
  // drawing at all. A weak device gets half, half and a quarter.
  const fullScale = lite ? 0.5 : 1;
  const nearScale = lite ? 0.5 : 0.75;
  const farScale = lite ? 0.25 : 0.375;
  /** Rows whose centre hangs lower than this are near: the three rows from the eye up. */
  const NEAR_Y = 10.6;
  const scratch = new Map<number, { canvas: HTMLCanvasElement; ctx: Ctx }>();
  const scratchFor = (scale: number): { canvas: HTMLCanvasElement; ctx: Ctx } => {
    let c = scratch.get(scale);
    if (!c) {
      c = makeCanvas(SHEET_PX_W * scale, SHEET_PX_H * scale);
      scratch.set(scale, c);
    }
    return c;
  };

  /**
   * A sheet off the wall. `p` runs from 0 on the wall to 1 held (`holdPhase` in silo-math.ts names the stretches),
   * and `dir` says which way it is going.
   */
  type Flight = {
    sheet: Sheet;
    target: SiloHold;
    p: number;
    dir: 1 | -1;
    /** The box the sheet lands on, from the viewport's top left: the target's, or the live element's once measured. */
    rect: SiloRect;
    /** Seconds spent waiting edge-on for the page. */
    wait: number;
    /** The wait ran out: the scene's own sheet finishes this trip. */
    meshOnly: boolean;
    /** The live element is being driven, and the scene's own sheet is hidden. */
    dom: boolean;
    /** Until this time the scene's own sheet stays at the held pose, under the page's element. */
    lingerUntil: number;
  };
  let flight: Flight | null = null;
  /** The next sheet, waiting for the one that is out to get back to the wall. */
  let pending: { target: SiloHold; sheet: Sheet; aimed: boolean } | null = null;
  let phase: SiloPhase = 'room';
  let phaseLive = false;
  let sheetEl: HTMLElement | null = null;
  /** `sheetReady` was called for the latest `hold`. */
  let holdReady = false;
  /** The next frame draws everything where it is going (`instant`). */
  let snap = false;
  /** A sheet is held and nothing is left to move: no frame is drawn until something changes. */
  let resting = false;
  let dim = 0;
  /** 1 while a sheet is out: the view stops leaning toward the pointer and stops swaying. */
  let calm = 0;
  /** True while the canvas is the wall beside a held sheet: no wheel listener, the browser's own touch handling. */
  let heldInput = false;
  let lingerTimer = 0;
  undo.push(() => window.clearTimeout(lingerTimer));

  /**
   * The size a sheet should be drawn at when its resting place is `wy` above the old floor line. `now` is the size
   * it has, so a sheet near a boundary does not go back and forth.
   */
  const scaleAt = (s: Sheet, wy: number, now: number): number => {
    if (flight?.sheet === s) return fullScale;
    if (wy + SHEET_H / 2 < FLOOR_Y - (now === 0 ? 1 : 1.5)) return 0;
    if (s.kind === 'title') return fullScale;
    return wy < NEAR_Y + (now === farScale ? -0.5 : 0.5) ? nearScale : farScale;
  };

  const sheets: Sheet[] = [];
  const settled = still || !!options.hold || !arriving;
  const rows = lite ? PLACE_ROWS_LITE : PLACE_ROWS;
  const capacity = placeCapacity(rows);
  /** The first arrival's fall: from far above, one row after another, as it has always been. */
  const arrivalDrop = (slot: Slot): { y: number; delay: number; rate: number } => ({
    y: slot.y + 42 + ((slot.col * 5) % 7) * 3,
    delay: 1 + Math.max(0, slot.row) * 0.55 + ((slot.col * 7) % 12) * 0.09,
    rate: 0.75,
  });
  const hang = (
    kind: Sheet['kind'],
    index: number,
    slot: Slot,
    record: SiloRecord | null,
    drop?: { y: number; delay: number; rate: number } | null,
  ): Sheet => {
    const s: Sheet = {
      kind,
      index,
      slot,
      record,
      current: false,
      role: kind === 'back' ? 'back' : undefined,
      gfx: null,
      y: drop ? drop.y : slot.y,
      delay: drop ? drop.delay : 0,
      rate: drop ? drop.rate : 0.75,
      lift: 0,
      lean: kind === 'guest' ? 0 : Math.sin(rnd() * 9) * 0.03,
      theta: colAngle(slot.col),
      out: null,
    };
    sheets.push(s);
    return s;
  };
  const unhang = (s: Sheet): void => {
    if (focused === s) focused = null;
    release(s, true);
    const i = sheets.indexOf(s);
    if (i >= 0) sheets.splice(i, 1);
  };
  const titleSheet = hang('title', 0, titleSlot(), null);
  /** The sheet the keyboard has reached: it is drawn with a ring on it, in the room. Only one at a time. */
  let focused: Sheet | null = null;
  let focusedDecal = -1;
  /** The place on the wall, its sheets by slot number, the way back by cell, and the sheets of the last place on their way out. */
  let place: Place | null = null;
  const content: (Sheet | null)[] = [];
  const backs: (Sheet | null)[] = [];
  let leaving: Sheet[] = [];
  /** Seconds until the title sheet is drawn again with the new place's words (the middle of a travel). */
  let titleDue = 0;

  /** Whether a sheet has anything to show. The title sheet always has: it is blank or it prints the place. */
  const shown = (s: Sheet): boolean => s.kind === 'title' || !!s.record;
  /** The title sheet is the blank sheet in the lobby, while it is typed on, and while it travels as the question. */
  const titleIsSearch = (): boolean => !place || place.id === LOBBY || searching || search.active || flight?.sheet === titleSheet;
  /** A tall window (a phone) hangs a place as a stack over the title sheet (`placeSlot`). */
  const isTall = (): boolean => camera.aspect < 0.8;
  let tall = false;
  const slotFor = (kind: 'content' | 'back', i: number): Slot | null =>
    kind === 'content' ? placeSlot(i, { rtl: style.rtl, rows, tall }) : backSlot(i, style.rtl);
  /** The sheet that shows a record id, in the place or on the way back. */
  const findRecord = (id: string): Sheet | undefined =>
    content.find((s) => s?.record?.id === id) ?? backs.find((s) => s?.record?.id === id) ?? undefined;

  const gfxOf = (s: Sheet): SheetGfx => {
    if (s.gfx) return s.gfx;
    // its own texture and materials, kept off the shared lists: they go when the sheet's record goes
    const t = new CanvasTexture(scratchFor(nearScale).canvas);
    t.colorSpace = SRGBColorSpace;
    t.anisotropy = lite ? 2 : 8;
    const group = new Group();
    group.rotation.order = 'YXZ';
    group.visible = false;
    const mesh = new Mesh(
      sheetGeo,
      new MeshStandardMaterial({
        map: t,
        roughness: 0.88,
        side: DoubleSide,
        emissive: SKY_LIGHT,
        emissiveMap: t,
        emissiveIntensity: glow,
        ...OVER_EDGES,
      }),
    );
    mesh.renderOrder = ORDER_SHEET;
    const shadow = new Mesh(
      shadowGeo,
      new MeshBasicMaterial({ map: shadowTex, transparent: true, opacity: 0.6, depthWrite: false, fog: false }),
    );
    group.add(shadow, mesh);
    scene.add(group);
    s.gfx = { group, mesh, shadow, tex: t, scale: 0, painted: false };
    return s.gfx;
  };
  /** Take a sheet's drawing off the graphics card. With `all` its mesh and materials go too: the slot is empty. */
  function release(s: Sheet, all: boolean): void {
    const g = s.gfx;
    if (!g) return;
    g.tex.dispose();
    g.scale = 0;
    g.painted = false;
    g.group.visible = false;
    waiting.delete(s);
    if (!all) return;
    scene.remove(g.group);
    g.mesh.material.dispose();
    g.shadow.material.dispose();
    s.gfx = null;
    if (hover === s) setHover(null);
  }
  undo.push(() => {
    for (const s of sheets) release(s, true);
  });

  /**
   * Every sheet is drawn on a shared canvas, one for each size, and sent to the graphics card at once, so the page
   * holds three sheets' worth of canvas, not one for each of the 84.
   */
  const paintNow = (s: Sheet): void => {
    if (!shown(s) || lost) return;
    const g = gfxOf(s);
    const scale = scaleAt(s, s.slot.y - (h - EYE), g.scale);
    if (scale === 0) {
      if (g.scale !== 0) release(s, false);
      return;
    }
    const { canvas: c, ctx } = scratchFor(scale);
    if (s.kind === 'title') {
      if (titleIsSearch() || !place) drawSearchSheet(ctx, scale, style, search, searching ? caret : true);
      else drawTitleSheet(ctx, scale, style, place.title, place.line);
    } else if (s.record) drawSheet(ctx, scale, style, s.record, s.current, s.role);
    if (s === focused) drawFocusRing(ctx, scale, style);
    if (g.scale !== scale) {
      // a texture keeps the size it was first sent at, so a new size is a new texture
      g.tex.dispose();
      g.tex.image = c;
      g.scale = scale;
    }
    g.tex.needsUpdate = true;
    renderer.initTexture(g.tex);
    g.painted = true;
  };
  /** Sheets waiting to be drawn. The loop takes a few each frame, or all of them at once under Still. */
  const waiting = new Set<Sheet>();
  const paint = (s: Sheet): void => {
    if (!shown(s)) return;
    gfxOf(s);
    waiting.add(s);
    touch();
  };

  const paintAll = (): void => {
    // the rows the reader sees first are drawn first
    paint(titleSheet);
    for (const s of content) if (s) paint(s);
    for (const s of backs) if (s) paint(s);
    if (flight?.sheet.kind === 'guest') paint(flight.sheet);
    if (pending?.sheet.kind === 'guest') paint(pending.sheet);
    paintName();
    paintDecals();
  };

  // The back of a travelling sheet, which is the side the page is on: a flat sheet in the page's own ground with a
  // rule one CSS pixel wide round it, unlit, so it is the colour the page's element will be. The travelling sheet's
  // shadow stays on the wall where it hung and fades as the sheet lifts.
  const backFlat = { side: FrontSide, fog: false, toneMapped: false, ...OVER_EDGES } as const;
  const backRule = new Mesh(quad, mat(new MeshBasicMaterial(backFlat)));
  const backPaper = new Mesh(quad, mat(new MeshBasicMaterial(backFlat)));
  backRule.renderOrder = ORDER_HELD;
  backPaper.renderOrder = ORDER_HELD + 1;
  backPaper.position.z = 0.0008;
  const back = new Group();
  back.add(backRule, backPaper);
  back.visible = false;
  scene.add(back);
  // The front of a travelling sheet is its wall face. Where the page is longer, plain paper carries on under it,
  // bent and lit as the face is.
  const paperTone = new Color();
  const foot = new Mesh(
    curve(SHEET_W, 1),
    mat(new MeshStandardMaterial({ roughness: 0.88, side: FrontSide, emissive: SKY_LIGHT, emissiveIntensity: GLOW_PALE, ...OVER_EDGES })),
  );
  foot.renderOrder = ORDER_HELD;
  foot.visible = false;
  scene.add(foot);
  const ghost = new Mesh(
    shadowGeo,
    mat(new MeshBasicMaterial({ map: shadowTex, transparent: true, opacity: 0, depthWrite: false, fog: false })),
  );
  ghost.visible = false;
  scene.add(ghost);
  const dimmer = overlay(new MeshBasicMaterial({ color: 0x000000, opacity: 0, ...flat }), ORDER_DIM);
  dimmer.visible = false;
  const setBack = (b: SiloHold['back']): void => {
    const paper = cssColour(b.paper);
    const rule = cssColour(b.rule);
    backPaper.material.color.setRGB(paper[0] / 255, paper[1] / 255, paper[2] / 255, SRGBColorSpace);
    backRule.material.color.setRGB(rule[0] / 255, rule[1] / 255, rule[2] / 255, SRGBColorSpace);
  };

  /* ---------- the loop ---------- */
  let raf = 0;
  let last = 0;
  let lastDraw = 0;
  /** True when the next frame has more to do than the idle drift. */
  let active = true;
  const canRun = (): boolean => !disposed && !lost && visible && !document.hidden;
  const schedule = (): void => {
    if (!raf && canRun()) raf = requestAnimationFrame(frame);
  };
  /** Something changed: draw at the next frame. */
  function touch(): void {
    active = true;
    schedule();
  }
  const stop = (): void => {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  };
  undo.push(stop);

  const face = (s: Sheet): void => {
    target = facingTurn(s.theta + orb, turn);
    free = false;
    touch();
  };

  /** Put the ring on a sheet (or a painted word) and take it off the one that had it. */
  function setFocus(next: Sheet | null, decal: number): void {
    const was = focused;
    const wasDecal = focusedDecal;
    focused = next;
    focusedDecal = decal;
    if (was && was !== next) paint(was);
    if (next && next !== was) paint(next);
    if (wasDecal !== decal) paintDecals();
  }

  const report = (): void => {
    const r = searching ? 0 : flight ? home : rowAt(h, rowMax);
    if (r !== rowReported) {
      rowReported = r;
      options.onRow(r);
    }
  };

  /** Bring row `r` of the place to the eye. */
  function setRow(r: number): void {
    home = clamp(Math.round(r), 0, rowMax);
    look = 0;
    hFree = false;
    over = 0;
    if (!searching) {
      hTo = rowHeight(home);
      pitchTo = rest;
    }
    // A tall window shows one column whole. The rows alternate columns, so the room turns to the nearest sheet of
    // the row that comes to the eye, and the reader does not land facing the gap between two.
    if (tall && !searching) {
      let best = Infinity;
      for (const s of sheets) {
        const sameRow = s.kind === 'content' ? s.slot.row === home : s.kind === 'title' && home === 0;
        if (!sameRow || s.out || !shown(s)) continue;
        const to = facingTurn(s.theta + orb, target);
        if (Math.abs(to - target) < Math.abs(best - target)) best = to;
      }
      if (best !== Infinity) {
        target = best;
        free = false;
      }
    }
    touch();
  }

  /**
   * One row by a wheel tick under Still. Past either end nothing happens: the neighbouring pages (Next, Previous) are
   * sheets of the place like any other, and a pull past the end never travels (owner's critique, 2026-12-19).
   */
  const stepRow = (n: number): void => {
    const to = home + n;
    if (to >= 0 && to <= rowMax) setRow(to);
  };
  /** The camera's overshoot, in metres, while the wheel pulls past either end of the place. */
  let over = 0;

  /** The reader moved on while the blank sheet was held: ask the page to close it. True when it did. */
  const leaveSearch = (): boolean => {
    if (!searching) return true;
    if (!dismissing) {
      dismissing = true;
      options.onDismiss();
      dismissing = false;
    }
    return !searching;
  };

  const act = (s: Sheet): void => {
    setHover(null);
    // a sheet of the place that left is on its way out
    if (s.out) return;
    if (s.kind === 'title') {
      options.onSearchRequest();
      return;
    }
    if (!leaveSearch()) return;
    if (s.record && !s.record.blank) options.onGo(s.record);
  };

  function setHover(s: Sheet | null): void {
    if (hover === s) return;
    hover = s;
    const record = s && !s.out && (s.kind === 'content' || s.kind === 'back') && !s.record?.blank ? s.record : null;
    if (record !== hoverRecord) {
      hoverRecord = record;
      options.onHover(record);
    }
    touch();
  }
  const setHoverDecal = (i: number): void => {
    if (hoverDecal === i) return;
    hoverDecal = i;
    // the paint under the pointer gives back a little more light
    decalGfx.forEach((d, k) => {
      d.paint.emissiveIntensity = k === i ? PAINT_GLOW + 0.15 : PAINT_GLOW;
    });
    touch();
  };

  const applySearch = (next: SiloSearch): void => {
    const was = searching;
    const blank = titleSheet;
    const changed =
      next.active !== search.active || next.text !== search.text || next.label !== search.label || next.busy !== search.busy;
    if (next.text !== search.text) {
      caret = true;
      caretT0 = performance.now();
    }
    search = { ...next };
    // a sheet that is out has the reader: the blank sheet stays on the wall until it is back
    searching = next.active && !flight;
    if (searching && !was) {
      caret = true;
      caretT0 = performance.now();
      home = 0;
      face(blank);
      hTo = blank.slot.y;
      hFree = false;
      pitchTo = 0;
      pitchRate = 3.2;
    } else if (!searching && was && !flight) {
      hTo = rowHeight(home);
      pitchTo = rest + look;
    }
    if (changed || searching !== was) paint(blank);
    touch();
  };

  /* ---------- a sheet brought to the reader ---------- */
  const view = { width: 1, height: 1 };
  /** The canvas's own corner in the viewport: a hold rectangle is measured from the viewport, the camera from here. */
  let boxX = 0;
  let boxY = 0;
  const inFrameOf = (r: SiloRect): SiloRect => ({ x: r.x - boxX, y: r.y - boxY, width: r.width, height: r.height });
  const wallPos = new Vector3();
  const heldPos = new Vector3();
  const wallQ = new Quaternion();
  const flip = new Quaternion();
  const facing = new Quaternion();
  const upright = new Vector3();
  const UPRIGHT = new Vector3(0, 1, 0);
  const lean = new Euler(0, 0, 0, 'YXZ');
  const viewProjection = new Matrix4();
  const frustum = new Frustum();
  const ball = new Sphere();

  const setPhase = (next: SiloPhase, live: boolean): void => {
    if (next === phase && live === phaseLive) return;
    phase = next;
    phaseLive = live;
    options.onPhase(next, live);
  };

  /**
   * The canvas between the room's input and a held sheet's. Held, the canvas is only the wall beside the page: the
   * wheel listener comes off so the document scrolls without waiting for this file, and a finger scrolls it too.
   */
  const syncInput = (): void => {
    const want = !!flight && flight.p >= 1 && flight.dir > 0;
    if (want === heldInput) return;
    heldInput = want;
    if (want) {
      canvas.removeEventListener('wheel', onWheel);
      canvas.style.touchAction = 'auto';
      cursor('default');
    } else {
      canvas.addEventListener('wheel', onWheel, { passive: false });
      canvas.style.touchAction = 'pinch-zoom';
      cursor('grab');
    }
  };

  /** Give the live element back to the page: no transform of ours is left on it. */
  const letGo = (el: HTMLElement, live: boolean): void => {
    el.style.transform = '';
    el.style.transformOrigin = '';
    el.style.willChange = '';
    if (live) el.setAttribute(LIVE_ATTR, '');
    else el.removeAttribute(LIVE_ATTR);
  };
  /** The live element's box as it is laid out now, when it has one and no transform of ours is on it. */
  const measure = (f: Flight): void => {
    if (!sheetEl || f.dom) return;
    const box = sheetEl.getBoundingClientRect();
    if (box.width > 0 && box.height > 0) f.rect = { x: box.left, y: box.top, width: box.width, height: box.height };
  };
  /** Take the live element over: measure its box once, then every frame writes its transform. */
  const takeOver = (f: Flight, el: HTMLElement): void => {
    el.style.transform = '';
    measure(f);
    el.style.transformOrigin = '0 0';
    el.style.willChange = 'transform';
    el.setAttribute(LIVE_ATTR, '');
    f.dom = true;
  };
  undo.push(() => {
    if (sheetEl) letGo(sheetEl, false);
  });

  const sheetFor = (to: SiloFacing | null): Sheet | undefined => {
    if (!to || to.kind === 'decal') return undefined;
    const s = to.kind === 'title' ? titleSheet : to.kind === 'back' ? (backs[to.index] ?? undefined) : findRecord(to.id);
    return s && !s.out && shown(s) ? s : undefined;
  };
  const sameGuest = (a: SiloHold, b: SiloHold): boolean =>
    a.row === b.row && a.below === b.below && a.face.kind === b.face.kind && a.face.title === b.face.title && a.face.meta === b.face.meta;
  /** The sheet a hold travels on: the one it names, or a guest hung in a bare cell of its section. */
  const travellerFor = (t: SiloHold): Sheet => {
    const named = sheetFor(t.from);
    if (named) return named;
    if (flight && flight.sheet.kind === 'guest' && sameGuest(flight.target, t)) return flight.sheet;
    const s = hang('guest', 0, guestSlot(Math.min(t.row, rowMax), t.below, turn + orb, tall), {
      id: `guest:${t.face.title}`,
      kind: t.face.kind,
      title: t.face.title,
      meta: t.face.meta,
      open: 'go',
    });
    paint(s);
    return s;
  };
  const dropGuest = (s: Sheet): void => {
    if (s.kind === 'guest') unhang(s);
  };

  /** Turn the room to a hold's sheet and bring its row to the eye. The way back is seen by looking down. */
  const aim = (t: SiloHold, s: Sheet): void => {
    // a sheet of the place is brought up from the row it hangs in, whatever the page was told
    home = clamp(Math.round(s.kind === 'content' ? s.slot.row : t.row), 0, rowMax);
    look = t.below ? lookMin : 0;
    hFree = false;
    over = 0;
    hv = 0;
    hTo = rowHeight(home);
    pitchRate = 3.2;
    pitchTo = rest + look;
    face(s);
  };

  const begin = (t: SiloHold, s: Sheet, aimed: boolean): Flight => {
    setBack(t.back);
    if (!aimed) aim(t, s);
    flight = { sheet: s, target: t, p: 0, dir: 1, rect: t.rect, wait: 0, meshOnly: false, dom: false, lingerUntil: 0 };
    waiting.delete(s);
    paintNow(s);
    return flight;
  };

  /** A sheet is back on the wall: it is an ordinary sheet again, and a guest is gone. */
  const land = (f: Flight): void => {
    const g = f.sheet.gfx;
    if (g) {
      g.group.scale.set(1, 1, 1);
      g.mesh.position.y = 0;
      g.mesh.scale.y = 1;
      g.mesh.renderOrder = ORDER_SHEET;
      g.mesh.material.side = DoubleSide;
      g.mesh.material.opacity = 1;
      g.mesh.material.color.setScalar(1);
      g.shadow.visible = true;
    }
    if (sheetEl) letGo(sheetEl, false);
    back.visible = false;
    foot.visible = false;
    ghost.visible = false;
    dropGuest(f.sheet);
    flight = null;
    // the title sheet that carried a question is the place's title again
    if (f.sheet === titleSheet) paint(titleSheet);
  };

  function hold(t: SiloHold, instant: boolean): void {
    setFocus(null, -1);
    if (searching) leaveSearch();
    if (searching) {
      // the page kept the blank sheet open: the sheet that is coming has the reader all the same
      searching = false;
    }
    setHover(null);
    setHoverDecal(-1);
    dragging = false;
    pointers.clear();
    const s = travellerFor(t);
    if (flight && flight.sheet === s) {
      // the same sheet, perhaps on its way back: it comes (or stays) with the new target
      if (pending) dropGuest(pending.sheet);
      pending = null;
      flight.target = t;
      if (!flight.dom) flight.rect = t.rect;
      flight.dir = 1;
      setBack(t.back);
      aim(t, s);
    } else if (flight) {
      if (pending && pending.sheet !== s) dropGuest(pending.sheet);
      pending = { target: t, sheet: s, aimed: false };
      if (flight.dir > 0 && flight.p >= 1) measure(flight);
      flight.dir = -1;
      holdReady = false;
    } else {
      begin(t, s, false);
      holdReady = false;
    }
    if (instant) snap = true;
    resting = false;
    touch();
  }

  function letReturn(instant: boolean): void {
    if (pending) dropGuest(pending.sheet);
    pending = null;
    if (!flight) return;
    // the page may have been scrolled since it landed
    if (flight.dir > 0 && flight.p >= 1) measure(flight);
    flight.dir = -1;
    if (instant) snap = true;
    resting = false;
    touch();
  }

  // ── places ──
  /** A sheet that goes out of its slot: it stays if a trip is using it (it becomes a guest), else it is let go. */
  const retire = (s: Sheet): void => {
    if (s === flight?.sheet || s === pending?.sheet) {
      s.kind = 'guest';
      s.index = 0;
    } else unhang(s);
  };
  const roleOf = (ps: PlaceSheet): SheetRole | undefined => (ps.role === 'place' ? 'place' : ps.role === 'choice' ? 'choice' : undefined);
  const deepest = (count: number): number => {
    let row = 0;
    for (let i = 0; i < Math.min(count, capacity); i++) row = Math.max(row, slotFor('content', i)?.row ?? 0);
    return row;
  };
  const hangContent = (i: number, ps: PlaceSheet, drop: { y: number; delay: number; rate: number } | null): Sheet | null => {
    const slot = slotFor('content', i);
    if (!slot) return null;
    const s = hang('content', i, slot, ps.record, drop);
    s.current = !!ps.current;
    s.role = roleOf(ps);
    paint(s);
    return s;
  };
  /** Where a new sheet starts and how it closes: `dir` +1 falls from above, -1 comes up from below. */
  const dropIn = (i: number, slot: Slot, dir: 1 | -1, first: boolean): { y: number; delay: number; rate: number } => {
    if (first) return arrivalDrop(slot);
    const d = placeDrop(slot, i);
    return { ...d, y: dir > 0 ? d.y : 2 * slot.y - d.y };
  };

  /**
   * Hang a place. The sheets of the present place that are near the eye (`LEAVING_MAX`) sink, or rise, for `TRAVEL_S`
   * and are let go; the new place's sheets fall in by `placeDrop`. The camera does not move. A sheet held at the
   * reader goes back to the wall in the same motion. Under Still, or `instant`, the end is drawn in one frame.
   */
  function hangPlace(next: Place, o: { dir: -1 | 0 | 1; instant?: boolean; first?: boolean }): void {
    // a leaf that was queued behind the one returning is not wanted any more: the reader is going to a place
    if (pending) {
      dropGuest(pending.sheet);
      pending = null;
    }
    if (flight && flight.dir > 0) letReturn(!!o.instant);
    const quick = still || !!o.instant;
    // read through a function: the narrowing above (pending is null here) must not hide what letReturn may queue
    const queued = (): Sheet | undefined => pending?.sheet;
    const dir: 1 | -1 = o.dir < 0 ? -1 : 1;
    for (const l of leaving) unhang(l);
    leaving = [];
    const old = content.splice(0, content.length).filter((x): x is Sheet => !!x);
    const shift = h - EYE;
    const near = new Set(
      [...old]
        .sort((a, b) => Math.abs(a.slot.y - shift - RING_Y) - Math.abs(b.slot.y - shift - RING_Y))
        .slice(0, LEAVING_MAX),
    );
    for (const s of old) {
      if (!quick && near.has(s) && s.gfx?.painted && s !== flight?.sheet && s !== queued()) {
        s.out = { t: 0, sink: dir, y0: s.y };
        s.delay = 0;
        if (s.gfx) s.gfx.shadow.visible = false;
        leaving.push(s);
      } else retire(s);
    }
    place = next;
    rowMax = deepest(next.sheets.length);
    next.sheets.slice(0, capacity).forEach((ps, i) => {
      const slot = slotFor('content', i);
      content[i] = slot ? hangContent(i, ps, quick ? null : dropIn(i, slot, dir, !!o.first && arriving)) : null;
    });
    // the view comes back to the eye row, facing the title sheet
    home = 0;
    look = 0;
    over = 0;
    hFree = false;
    hv = 0;
    if (!searching) {
      hTo = rowHeight(0);
      pitchTo = rest;
    }
    target = facingTurn(titleSheet.theta + orb, turn);
    free = false;
    if (quick || o.first) {
      titleDue = 0;
      paint(titleSheet);
    } else titleDue = TRAVEL_S / 2;
    if (o.instant) snap = true;
    loadFaces();
    touch();
  }

  function fillPlace(id: string, list: PlaceSheet[], state: PlaceState, head?: Partial<Pick<Place, 'title' | 'line' | 'back' | 'prev' | 'next'>>): void {
    if (!place || place.id !== id) return;
    const titled = !!head && ((head.title ?? place.title) !== place.title || (head.line ?? place.line) !== place.line);
    place = { ...place, ...head, sheets: list, state };
    const n = Math.min(list.length, capacity);
    for (let i = 0; i < n; i++) {
      const ps = list[i]!;
      const had = content[i];
      if (had) {
        // the sheet that is out keeps the face the reader took: a refresh of the same place may order its records anew
        if (had === flight?.sheet || had === pending?.sheet) continue;
        const same = !!had.record && had.current === !!ps.current && had.role === roleOf(ps) && JSON.stringify(had.record) === JSON.stringify(ps.record);
        had.record = ps.record;
        had.current = !!ps.current;
        had.role = roleOf(ps);
        if (!same) paint(had);
        continue;
      }
      const slot = slotFor('content', i);
      content[i] = slot ? hangContent(i, ps, still ? null : dropIn(i, slot, 1, false)) : null;
    }
    for (let i = n; i < content.length; i++) {
      const gone = content[i];
      if (gone) retire(gone);
    }
    content.length = n;
    rowMax = deepest(n);
    if (home > rowMax) {
      home = rowMax;
      if (!searching && !hFree) hTo = rowHeight(home);
    }
    if (titled) paint(titleSheet);
    loadFaces();
    touch();
  }

  function setWayBack(records: SiloRecord[]): void {
    for (let i = 0; i < 6; i++) {
      const rec = records[i];
      const had = backs[i];
      if (!rec) {
        if (had) retire(had);
        backs[i] = null;
        continue;
      }
      if (had) {
        const same = JSON.stringify(had.record) === JSON.stringify(rec);
        had.record = rec;
        if (!same) paint(had);
        continue;
      }
      const slot = slotFor('back', i);
      if (!slot) continue;
      const s = hang('back', i, slot, rec);
      backs[i] = s;
      paint(s);
    }
    loadFaces();
    touch();
  }

  /** The reading direction changed: every sheet hangs in the mirrored cell. */
  const relayout = (): void => {
    for (const s of sheets) {
      if (s.kind !== 'content' && s.kind !== 'back') continue;
      const slot = slotFor(s.kind, s.index);
      if (!slot) continue;
      s.slot = slot;
      s.theta = colAngle(slot.col);
      if (!s.out && s !== flight?.sheet) s.y = slot.y;
    }
    rowMax = deepest(content.length);
    if (home > rowMax) home = rowMax;
    if (!searching && !flight) hTo = rowHeight(home);
    touch();
  };

  /**
   * One frame of the travelling sheet's progress, and of whatever follows it. Returns true while it has further to
   * go. `jump` draws the end at once (Still, `instant`).
   */
  const stepFlight = (dt: number, now: number, jump: boolean): boolean => {
    for (let guard = 0; flight && guard < 3; guard++) {
      const f = flight;
      const el = lite ? null : sheetEl;
      const was = f.p;
      const cameLive = f.dom;
      if (jump) f.p = f.dir > 0 ? 1 : 0;
      else if (f.dir > 0) {
        // the sheet does not report `held` before the page can be read, with or without an element to carry it
        const waits = !f.meshOnly && !holdReady;
        if (waits && f.p >= HOLD_EDGE) {
          f.wait += dt;
          if (f.wait >= EDGE_WAIT_S) f.meshOnly = true;
        } else if (waits && f.p < HOLD_EDGE) {
          // the page is not in yet: come up to edge-on slowly, not at the middle of the trip's speed
          f.p = Math.min(HOLD_EDGE, f.p + (dt / FLIGHT_S) * clamp((HOLD_EDGE - f.p) / 0.1, 0.15, 1));
        } else f.p = Math.min(1, f.p + dt / FLIGHT_S);
      } else f.p = Math.max(0, f.p - dt / RETURN_S);

      // who shows the sheet: the live element from edge-on to the held pose, the scene's own sheet otherwise
      const wantDom = !jump && !!el && !f.meshOnly && f.p >= HOLD_EDGE && f.p < 1 && (f.dir < 0 || holdReady);
      if (wantDom && !f.dom && el) takeOver(f, el);
      else if (!wantDom && f.dom) {
        if (sheetEl) letGo(sheetEl, f.p >= 1);
        f.dom = false;
      } else if (el && !f.dom && f.dir > 0 && f.p >= HOLD_LIFT && f.p < HOLD_EDGE && el.style.willChange !== 'transform') {
        // ready a layer for the element before it is asked to move
        el.style.willChange = 'transform';
      }
      // the page is in: its box is the one to land on, whoever carries the last leg
      if (f.dir > 0 && was < HOLD_EDGE && f.p >= HOLD_EDGE && holdReady) measure(f);

      if (f.p >= 1 && f.dir > 0) {
        if (was < 1) {
          // landed. A sheet that came as the live element is already the page; the scene's own stays a moment
          f.lingerUntil = cameLive ? 0 : now + LINGER_MS;
          // under Still nothing else asks for the frame that takes the scene's own sheet away
          if (!cameLive) lingerTimer = window.setTimeout(touch, LINGER_MS + 20);
          f.meshOnly = false;
          f.wait = 0;
          if (sheetEl) letGo(sheetEl, true);
          f.dom = false;
        }
        setPhase('held', true);
        syncInput();
        return false;
      }
      if (f.p <= 0 && f.dir < 0) {
        land(f);
        const next = pending;
        pending = null;
        if (!next) {
          hTo = rowHeight(home);
          setPhase('room', false);
          syncInput();
          return false;
        }
        begin(next.target, next.sheet, next.aimed);
        continue;
      }
      // the room starts for the next sheet once this one is past edge-on, on its way back
      if (pending && !pending.aimed && f.dir < 0 && f.p < HOLD_EDGE) {
        pending.aimed = true;
        aim(pending.target, pending.sheet);
      }
      setPhase(holdPhase(f.p), f.dom);
      syncInput();
      return true;
    }
    return false;
  };

  /**
   * Put the travelling sheet where its progress says, between its place on the wall and the held pose.
   *
   * The paper is rigid. A page is usually longer than a wall sheet, so on the first half of the trip the paper
   * grows at its foot: the wall face keeps its size at the head and plain paper comes out under it. By edge-on it
   * is the page's length, and from there to the held pose nothing changes size, so the live element is never
   * squeezed. The head of the sheet is what travels from the wall to the reader; the foot follows from the length.
   */
  const placeFlight = (f: Flight, shift: number, now: number): void => {
    const s = f.sheet;
    const e = easeTrip(f.p);
    const th = s.theta + orb;
    const r = R - SHEET_OFF - (s === titleSheet ? TITLE_STAND : 0);
    const box = inFrameOf(f.rect);
    wallPos.set(Math.sin(th) * r, s.y - shift, Math.cos(th) * r);
    wallQ.setFromEuler(lean.set(0, th + Math.PI, s.lean));
    // the held pose is fixed to the camera, so it is right wherever the room has got to
    const pose = holdPose(box, view, camera.fov);
    const grown = clamp(e / HOLD_EDGE, 0, 1);
    const tall = SHEET_H + (pose.height - SHEET_H) * grown * grown * (3 - 2 * grown);
    // the paper turns over about its upright axis as it comes; under 'rtl' it turns the other way
    const over = (style.rtl ? -1 : 1) * Math.PI * e;
    const out = !f.dom && !(f.p >= 1 && f.dir > 0 && now >= f.lingerUntil);

    facing.slerpQuaternions(wallQ, camera.quaternion, e);
    upright.set(0, 1, 0).applyQuaternion(wallQ);
    wallPos.addScaledVector(upright, SHEET_H / 2);
    heldPos.set(pose.x, pose.y + pose.height / 2, -pose.distance).applyMatrix4(camera.matrixWorld);
    upright.set(0, 1, 0).applyQuaternion(facing);
    // the middle of the paper, from its head
    back.position.lerpVectors(wallPos, heldPos, e).addScaledVector(upright, -tall / 2);
    back.quaternion.copy(facing).multiply(flip.setFromAxisAngle(UPRIGHT, over + Math.PI));
    back.scale.set(SHEET_W, tall, 1);
    back.visible = out && f.p > 0;
    back.updateMatrix();
    backPaper.scale.set(1 - 2 / Math.max(4, box.width), 1 - 2 / Math.max(4, box.height), 1);

    const g = s.gfx;
    // a guest comes out of the wall's own tone as it lifts, and goes back into it
    const there = s.kind === 'guest' ? clamp(f.p / HOLD_LIFT, 0, 1) : 1;
    // on the wall it is under the dimming like its neighbours; off it, it has its own light
    const tone = 1 - dim * (1 - clamp(e * 4, 0, 1));
    // a page shorter than a wall sheet: the face is pressed to the paper's length
    const press = Math.min(1, tall / SHEET_H);
    flip.setFromAxisAngle(UPRIGHT, over);
    const bend = Math.max(0.001, 1 - e * 5);
    if (g) {
      g.group.position.copy(back.position);
      g.group.quaternion.copy(facing).multiply(flip);
      // the sheet is bent to the wall where it hangs, and flat soon after it lifts
      g.group.scale.set(1, 1, bend);
      g.group.visible = g.painted && out;
      g.mesh.position.y = (tall - SHEET_H * press) / 2;
      g.mesh.scale.y = press;
      g.mesh.renderOrder = ORDER_HELD;
      g.mesh.material.side = FrontSide;
      g.mesh.material.opacity = there;
      g.mesh.material.color.setScalar(tone);
      g.mesh.material.emissiveIntensity = glow * tone;
      g.shadow.visible = false;
    }
    // the plain paper under the wall face
    foot.visible = out && !!g && g.painted && tall - SHEET_H > 0.002;
    if (foot.visible) {
      foot.position.copy(back.position).addScaledVector(upright, -SHEET_H / 2);
      foot.quaternion.copy(facing).multiply(flip);
      foot.scale.set(1, tall - SHEET_H, bend);
      foot.material.opacity = there;
      foot.material.color.copy(paperTone).multiplyScalar(tone);
      foot.material.emissiveIntensity = glow * tone;
    }
    const shade = 0.62 * (1 - clamp(e / 0.25, 0, 1)) * there;
    ghost.visible = shade > 0.01;
    ghost.material.opacity = shade;
    ghost.position.set(Math.sin(th) * (r + 0.02), s.y - shift - 0.07, Math.cos(th) * (r + 0.02));
    ghost.rotation.set(0, th + Math.PI, 0);

    if (f.dom && sheetEl) {
      viewProjection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      sheetEl.style.transform = sheetMatrix3d(viewProjection.elements, back.matrix.elements, box, view);
    }
  };

  /** Whether any of a sheet is in the camera's frame, for a sheet hanging at `wy`. */
  const inFrame = (s: Sheet, wy: number): boolean => {
    const th = s.theta + orb;
    ball.center.set(Math.sin(th) * (R - SHEET_OFF), wy, Math.cos(th) * (R - SHEET_OFF));
    ball.radius = 1.65;
    return frustum.intersectsSphere(ball);
  };

  function frame(now: number): void {
    raf = 0;
    if (!canRun()) return;
    const moving = !still && !resting;
    // while only the drift moves, every other display frame is enough
    if (moving && !active && now - lastDraw < 30) {
      schedule();
      return;
    }
    const dt = last ? Math.min(0.05, (now - last) / 1000) : 0.016;
    last = now;
    lastDraw = now;
    const t = now / 1000;
    const jump = !moving || snap;
    snap = false;
    const ex = (rate: number): number => (jump ? 1 : approach(dt, rate));
    let busy = false;

    if (arriving) {
      if (arrivalT0 < 0) arrivalT0 = now;
      const e = (now - arrivalT0) / 1000;
      veil.material.opacity = 1 - easeOut(e / ARRIVAL_S);
      if (e >= ARRIVAL_LOOK_S && pitchTo === ARRIVAL_PITCH) {
        pitchRate = 0.8;
        pitchTo = rest + look;
      }
      if (e >= ARRIVAL_S) {
        arriving = false;
        veil.visible = false;
      }
      busy = true;
    }

    // the sheet that is out, before the room: where it has got to decides what the room does
    const flying = flight ? stepFlight(dt, now, jump) : false;
    if (flying) busy = true;
    const out = !!flight;
    /** A sheet is at the reader and will stay: the room behind it is drawn finished. */
    const landed = !!flight && flight.p >= 1 && flight.dir > 0;

    // the turn
    if (free && !dragging && now - wheelT > 150) {
      free = false;
      target = turn + vel * 0.3;
    }
    if (jump) {
      turn = target;
      vel = 0;
      free = false;
    } else if (!dragging && !free) {
      // with a sheet out the room comes round quickly and without swinging past, and stops when it is there
      const s = out ? springStep(turn, vel, target, dt, HOLD_TURN_K, HOLD_TURN_C) : springStep(turn, vel, target, dt);
      turn = s.x;
      vel = s.v;
      if (out && Math.abs(target - turn) < 0.002 && Math.abs(vel) < 0.02) {
        turn = target;
        vel = 0;
      }
    }
    if (moving && (free || dragging || Math.abs(target - turn) > 0.0004 || Math.abs(vel) > 0.0004)) busy = true;

    // the height
    if (hFree && (jump || now - wheelT > 180)) {
      hFree = false;
      home = rowAt(h + hv * 0.3, rowMax);
      hTo = rowHeight(home);
      hv = 0;
      over = 0;
    }
    if (hFree) busy = true;
    else if (Math.abs(hTo - h) > 0.002) {
      const gap = hTo - h;
      // with a sheet out the last of the way is walked at a steady pace, so the room is at rest soon after it lands
      const step = out && !jump ? Math.max(Math.abs(gap) * ex(5), Math.min(Math.abs(gap), dt * 0.6)) : Math.abs(gap) * ex(2.3);
      h += Math.sign(gap) * step;
      busy = true;
    } else h = hTo;
    if (Math.abs(pitchTo - pitch) > (out ? 0.002 : 0.0005)) {
      pitch += (pitchTo - pitch) * ex(out ? 5 : pitchRate);
      busy = true;
    } else pitch = pitchTo;
    const rdTo = searching ? 1 : 0;
    if (Math.abs(rdTo - rd) > 0.001) {
      rd += (rdTo - rd) * ex(3);
      busy = true;
    } else rd = rdTo;
    const dimTo = flight && (flight.dir > 0 || pending) ? HOLD_DIM : 0;
    if (Math.abs(dimTo - dim) > 0.002) {
      dim += (dimTo - dim) * ex(5);
      busy = true;
    } else dim = dimTo;
    const calmTo = out ? 1 : 0;
    if (Math.abs(calmTo - calm) > 0.002) {
      calm += (calmTo - calm) * ex(6);
      busy = true;
    } else calm = calmTo;
    dimmer.visible = dim > 0;
    dimmer.material.opacity = dim;
    report();

    // a sheet that came near, went far or sank under the floor is drawn again at the size its place wants. Behind
    // a held sheet the picture does not change, so a sheet outside the frame gives its drawing up until the
    // reader is back in the room.
    const shift = h - EYE;
    if (resting) frustum.setFromProjectionMatrix(viewProjection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    for (const s of sheets) {
      const g = s.gfx;
      if (!g || !shown(s) || s.out) continue;
      const unseen = resting && (s === flight?.sheet || !inFrame(s, s.slot.y - shift));
      if (waiting.has(s)) {
        if (unseen) waiting.delete(s);
        continue;
      }
      const want = unseen ? 0 : scaleAt(s, s.slot.y - shift, g.scale);
      if (want === g.scale) continue;
      if (want === 0) release(s, false);
      else waiting.add(s);
    }
    // draw the sheets that are waiting: six a frame, so a full wall does not hold up the first frames
    let room = jump ? Infinity : 6;
    for (const s of waiting) {
      if (room-- <= 0) break;
      waiting.delete(s);
      paintNow(s);
    }
    if (waiting.size) busy = true;

    // the caret blinks while the blank sheet is held
    if (searching && moving) {
      const on = Math.floor((now - caretT0) / 530) % 2 === 0;
      if (on !== caret) {
        caret = on;
        paint(titleSheet);
      }
    }
    // the title sheet prints the new place's words once the old place has half left
    if (titleDue > 0) {
      titleDue -= dt;
      if (titleDue <= 0 || jump) {
        titleDue = 0;
        paint(titleSheet);
      } else busy = true;
    }

    const par = moving ? (1 - rd) * (1 - calm) : 0;
    const yaw = -turn;
    const off = -standBack * (1 - rd) + READ_FORWARD * rd;
    camera.position.set(-Math.sin(yaw) * off, EYE, -Math.cos(yaw) * off);
    camera.rotation.set(
      pitch - my * 0.05 * par + par * Math.sin(t * 0.17) * 0.004,
      yaw - mx * 0.07 * par + par * Math.sin(t * 0.21) * 0.006,
      0,
    );
    camera.updateMatrixWorld();
    // the room drifts while nothing is held or pointed at
    if (moving && !out && !searching && !hover && hoverDecal < 0 && !dragging) orb += dt * 0.022;

    for (const s of sheets) {
      const g = s.gfx;
      if (s === flight?.sheet) {
        s.y = s.slot.y;
        s.delay = 0;
        s.lift = 0;
        continue;
      }
      if (!g) continue;
      // a guest waiting for the sheet before it is not on the wall yet
      if (!shown(s) || s.kind === 'guest') {
        g.group.visible = false;
        continue;
      }
      if (s.out) {
        // a sheet of the place that left: it sinks (or rises) on the travel's own curve and is let go at the end
        s.out.t = jump ? 1 : Math.min(1, s.out.t + dt / TRAVEL_S);
        s.y = s.out.y0 - s.out.sink * LEAVE_DISTANCE * easeTrip(s.out.t);
        busy = true;
      }
      const held = searching && s === titleSheet;
      const hot = hover === s ? 1 : 0;
      if (s.out) {
        // already placed above
      } else if (jump || landed) {
        s.y = s.slot.y;
        s.delay = 0;
      } else if (s.delay > 0) {
        s.delay -= dt;
        busy = true;
      } else if (Math.abs(s.slot.y - s.y) > 0.004) {
        s.y += (s.slot.y - s.y) * ex(s.rate);
        busy = true;
      }
      const liftTo = hot * 0.42;
      if (Math.abs(liftTo - s.lift) > 0.002) {
        s.lift += (liftTo - s.lift) * ex(7);
        busy = true;
      }
      const th = s.theta + orb;
      const stand = s === titleSheet ? TITLE_STAND : 0;
      const r = R - SHEET_OFF - s.lift - stand;
      const slide = Math.min(1, Math.abs(s.y - s.slot.y) / 6);
      const flatten = (1 - Math.min(1, s.lift / 0.4)) * (held ? 1 - rd : 1);
      const wy = s.y - shift;
      // under the floor a sheet is out of the room
      g.group.visible = g.painted && wy + SHEET_H / 2 > FLOOR_Y;
      g.group.position.set(Math.sin(th) * r, wy, Math.cos(th) * r);
      g.group.rotation.set(
        -s.lift * 0.4,
        th + Math.PI,
        (s.lean + (moving ? Math.sin(t * 2.3 + s.index + s.slot.col) * 0.03 * slide : 0)) * flatten,
      );
      g.mesh.material.emissiveIntensity = glow + (held ? rd * 0.45 : 0);
      g.shadow.position.set(0, -0.07 - s.lift * 0.5, -0.02 - s.lift - stand);
      g.shadow.scale.setScalar(1 + s.lift * 0.35);
      g.shadow.material.opacity = 0.62 / (1 + s.lift * 2.4);
    }
    // the sheets that have left are let go
    if (leaving.length) {
      const done = leaving.filter((s) => s.out && s.out.t >= 1);
      if (done.length) {
        for (const s of done) unhang(s);
        leaving = leaving.filter((s) => !done.includes(s));
      }
    }
    if (flight) placeFlight(flight, shift, now);
    if (moving && dust) {
      const p = dust.geometry.getAttribute('position');
      for (let i = 0; i < p.count; i++) {
        let y = p.getY(i) - dt * (0.07 + (i % 7) * 0.016);
        if (y < 0) y = 40;
        p.setY(i, y);
      }
      p.needsUpdate = true;
      dust.rotation.y += dt * 0.012;
    }

    renderer.render(scene, camera);
    active = busy;
    if (!firstFrame) {
      firstFrame = true;
      options.onFirstFrame();
    }
    if (landed && !busy && !resting && flight && now >= flight.lingerUntil) {
      // The page has the reader and the room has stopped. One more frame, drawn as a still, lets go of the drawings
      // nobody can see; after it nothing asks for a frame until something changes.
      resting = true;
      schedule();
      return;
    }
    // With motion on the drift keeps the loop alive. Under Still, and behind a held sheet, it stops here until the
    // next change.
    if (moving || busy) schedule();
  }

  /* ---------- the pointer ---------- */
  const ray = new Raycaster();
  const ndc = new Vector2();
  type Hit = { sheet: Sheet | null; decal: number };
  const NONE: Hit = { sheet: null, decal: -1 };
  /** The painted word under a ray, by where the ray meets the wall. -1 when there is none. */
  const decalAt = (): number => {
    const o = ray.ray.origin;
    const d = ray.ray.direction;
    const a = d.x * d.x + d.z * d.z;
    const b = 2 * (o.x * d.x + o.z * d.z);
    const c = o.x * o.x + o.z * o.z - R * R;
    const disc = b * b - 4 * a * c;
    if (a < 1e-9 || disc < 0) return -1;
    const k = (-b + Math.sqrt(disc)) / (2 * a);
    if (k <= 0 || Math.abs(o.y + d.y * k - NAME_Y) > DECAL_HIT_H / 2) return -1;
    const theta = Math.atan2(o.x + d.x * k, o.z + d.z * k);
    for (let i = 0; i < decals.length && i < decalGfx.length; i++) {
      for (let copy = 0; copy < NAME_COPIES; copy++) {
        if (Math.abs(wrapAngle(theta - decalTheta(i, copy, style.rtl, decalOffs))) * R <= DECAL_W / 2) return i;
      }
    }
    return -1;
  };
  const pick = (e: { clientX: number; clientY: number }): Hit => {
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return NONE;
    ndc.set(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
    ray.setFromCamera(ndc, camera);
    const list: Mesh[] = [];
    for (const s of sheets) if (s.gfx && s.gfx.group.visible && !s.out) list.push(s.gfx.mesh);
    const hit = ray.intersectObjects(list, false)[0];
    // a sheet has the click wherever it hangs; the paint has the wall between them
    if (hit) return { sheet: sheets.find((s) => s.gfx?.mesh === hit.object) ?? null, decal: -1 };
    return { sheet: null, decal: decalAt() };
  };

  const pointers = new Map<number, { x: number; y: number }>();
  let dragging = false;
  let twoFinger = false;
  let gestureDone = false;
  let moved = 0;
  let lastX = 0;
  let lastY = 0;
  let lastT = 0;
  let downX = 0;
  let downY = 0;
  /** A press that began on the wall beside a held sheet. */
  let pressed = false;
  const cursor = (c: string): void => {
    if (canvas.style.cursor !== c) canvas.style.cursor = c;
  };
  /**
   * Move the place by `k` metres, as the wheel and a finger do, and let it settle on the nearest row afterwards. Past
   * either end the wall leans a little with the pull (`DETENT_LEAN`, at most `DETENT` metres) and springs back when it
   * lets go. A pull never travels: Next and Previous are sheets (owner's critique, 2026-12-19).
   */
  /** The same, under Still, where a wheel tick is a row. */
  const scrollRows = (k: number, now: number): void => {
    const lo = rowHeight(0);
    const hi = rowHeight(rowMax);
    if (!hFree) {
      hRaw = h;
      over = 0;
    }
    hRaw = clamp(hRaw + k, lo - 2 * DETENT, hi + 2 * DETENT);
    const c = clamp(hRaw, lo, hi);
    over = hRaw - c;
    h = c + clamp(over, -DETENT, DETENT) * DETENT_LEAN;
    hv = hv * 0.6 + (k / 0.016) * 0.4;
    hTo = h;
    hFree = true;
    wheelT = now;
    touch();
  };
  /** A finger moves rows when the window is tall or the pointer is a touch; a mouse tilts the view (`look`). */
  let axis: 'x' | 'y' | null = null;
  const rowsByFinger = (e: PointerEvent): boolean => e.pointerType === 'touch' || tall;
  /** The sheet of the row at the eye that a turn to `ahead` would leave nearest the middle of the frame. */
  const snapTurn = (ahead: number): void => {
    let best = Infinity;
    for (const s of sheets) {
      const sameRow = s.kind === 'content' ? s.slot.row === home : s.kind === 'title' && home === 0;
      if (!sameRow || s.out || !shown(s)) continue;
      const to = facingTurn(s.theta + orb, ahead);
      if (Math.abs(to - ahead) < Math.abs(best - ahead)) best = to;
    }
    target = best === Infinity ? turnByColumns(ahead, 0) : best;
    free = false;
  };
  const onDown = (e: PointerEvent): void => {
    if (flight) {
      // With a sheet out the room takes no input. Held, a press on the wall beside the page may become a click.
      pressed = heldInput && e.isPrimary;
      moved = 0;
      lastX = e.clientX;
      lastY = e.clientY;
      return;
    }
    // A first finger means none was down before it. One the browser took for a pinch without saying so goes here.
    if (e.isPrimary) pointers.clear();
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // a pointer that is already gone cannot be captured
    }
    if (pointers.size === 1) {
      dragging = true;
      twoFinger = false;
      gestureDone = false;
      axis = null;
      moved = 0;
      lastX = downX = e.clientX;
      lastY = downY = e.clientY;
      lastT = performance.now();
      cursor('grabbing');
    } else if (pointers.size === 2) {
      // a second finger: the browser takes the pair for its pinch, and the room stays where it is
      twoFinger = true;
      moved = 99;
      vel = 0;
    }
    touch();
  };

  const onMove = (e: PointerEvent): void => {
    if (flight) {
      if (pressed) {
        moved += Math.abs(e.clientX - lastX) + Math.abs(e.clientY - lastY);
        lastX = e.clientX;
        lastY = e.clientY;
      }
      return;
    }
    const rect = canvas.getBoundingClientRect();
    if (e.pointerType !== 'touch' && rect.width && rect.height) {
      mx = (e.clientX - rect.left) / rect.width - 0.5;
      my = (e.clientY - rect.top) / rect.height - 0.5;
    }
    const p = pointers.get(e.pointerId);
    if (p) {
      p.x = e.clientX;
      p.y = e.clientY;
    }
    const now = performance.now();
    if (twoFinger) return;
    if (dragging && p && !gestureDone) {
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      const k = -dx * 0.0034;
      moved += Math.abs(dx) + Math.abs(dy);
      if (moved > 6 && leaveSearch()) {
        // a finger (or any drag in a tall window) is one thing at a time: across turns the room, which settles on the
        // nearest sheet when it lets go; along moves the rows
        if (rowsByFinger(e) && !axis) axis = Math.abs(e.clientX - downX) > Math.abs(e.clientY - downY) ? 'x' : 'y';
        if (axis === 'y') {
          // the wall follows the finger: a metre of wall is about as many pixels as the frame shows per metre
          const perPx = viewHeightAt(R + standBack, camera.fov) / Math.max(1, view.height);
          scrollRows(dy * perPx, now);
        } else {
          if (still) {
            target += k;
            turn = target;
          } else {
            turn += k;
            vel = k / Math.max(0.008, (now - lastT) / 1000);
            target = turn;
            free = true;
            wheelT = now;
          }
          if (!axis) {
            look = clamp(look + dy * 0.0034, lookMin, lookMax);
            pitchRate = 3.2;
            pitchTo = rest + look;
            if (still) pitch = pitchTo;
          }
        }
      }
      lastX = e.clientX;
      lastY = e.clientY;
      lastT = now;
      touch();
      return;
    }
    if (!dragging && e.pointerType !== 'touch') {
      const hit = pick(e);
      setHover(hit.sheet);
      setHoverDecal(hit.decal);
      cursor(hit.sheet || hit.decal >= 0 ? 'pointer' : 'grab');
      // the view leans a little toward the pointer, so a move is a change
      if (!still) touch();
    }
  };

  const onUp = (e: PointerEvent): void => {
    if (flight) {
      const click = pressed && heldInput && moved <= 6 && e.type !== 'pointercancel';
      pressed = false;
      pointers.clear();
      // the wall beside a held sheet: the reader wants the room back
      if (click) options.onDismiss();
      return;
    }
    const had = pointers.delete(e.pointerId);
    if (!had) return;
    if (twoFinger) {
      // the gesture ends when either finger lifts; the one left does not start a drag or a click
      gestureDone = true;
      if (pointers.size === 0) {
        twoFinger = false;
        dragging = false;
        cursor('grab');
      }
      wheelT = performance.now();
      touch();
      return;
    }
    if (!dragging) return;
    dragging = false;
    cursor('grab');
    touch();
    if (e.type === 'pointercancel') return;
    if (moved <= 6) {
      const hit = pick(e);
      const decal = decals[hit.decal];
      if (hit.sheet) act(hit.sheet);
      else if (decal) options.onDecal(decal.id);
      else options.onDismiss();
      return;
    }
    // A drag lets go. Along: the rows settle on the nearest row (the frame loop) with the finger's own momentum.
    // Across: the room settles on the nearest sheet of the row at the eye. A tilt up springs back, so the frame never
    // rests passing the opening.
    if (axis === 'y') {
      axis = null;
      return;
    }
    if (look > 0) {
      look = 0;
      pitchRate = 3.2;
      pitchTo = rest;
    }
    if (axis === 'x' || (tall && !still)) {
      snapTurn(still ? turn : turn + vel * 0.3);
      axis = null;
      touch();
      return;
    }
    if (!still) {
      free = false;
      target = turn + vel * 0.3;
    }
  };

  const onLeave = (): void => {
    setHover(null);
    setHoverDecal(-1);
  };

  function onWheel(e: WheelEvent): void {
    // Ctrl or Cmd with the wheel, and a pinch on a trackpad, zoom the page: that is the browser's.
    if (e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    // a sheet on its way has the reader; once it is held this listener is off and the document scrolls
    if (flight) return;
    const u = e.deltaMode === 1 ? 32 : 1;
    const dx = e.deltaX * u;
    const dy = e.deltaY * u;
    const now = performance.now();
    if (!leaveSearch()) return;
    if (still) {
      // A pull that went to another place has a tail (a trackpad's momentum): it moves nothing in the new place, and
      // the gesture ends at the first quiet moment, as it does with motion on.
      if (now - wheelT > 380 && Math.abs(dy) > 8 && Math.abs(dy) >= Math.abs(dx)) {
        stepRow(dy < 0 ? 1 : -1);
        wheelT = now;
      } else if (now - wheelT > 380 && Math.abs(dx) > 8 && Math.abs(dx) > Math.abs(dy)) {
        target = turnByColumns(target, dx > 0 ? 1 : -1);
        wheelT = now;
        touch();
      }
      return;
    }
    if (Math.abs(dy) >= Math.abs(dx)) scrollRows(-clamp(dy, -160, 160) * 0.014, now);
    else {
      const k = clamp(dx, -140, 140) * 0.0019;
      turn += k;
      vel = vel * 0.6 + (k / 0.016) * 0.4;
      target = turn;
      free = true;
      wheelT = now;
      touch();
    }
  }

  const onVisibility = (): void => {
    stop();
    if (!document.hidden) {
      last = 0;
      touch();
    }
  };
  const onLost = (): void => {
    lost = true;
    stop();
    // no further frame will finish a sheet's trip: the page's element is left as the page laid it out
    if (sheetEl) letGo(sheetEl, !!flight && flight.dir > 0);
    options.onLost();
  };

  const prevTouchAction = canvas.style.touchAction;
  const prevCursor = canvas.style.cursor;
  undo.push(() => {
    canvas.removeEventListener('pointerdown', onDown);
    canvas.removeEventListener('pointermove', onMove);
    canvas.removeEventListener('pointerup', onUp);
    canvas.removeEventListener('pointercancel', onUp);
    canvas.removeEventListener('pointerleave', onLeave);
    canvas.removeEventListener('wheel', onWheel);
    canvas.removeEventListener('webglcontextlost', onLost);
    document.removeEventListener('visibilitychange', onVisibility);
    for (const id of pointers.keys()) {
      try {
        canvas.releasePointerCapture(id);
      } catch {
        // already released
      }
    }
    pointers.clear();
    canvas.style.touchAction = prevTouchAction;
    canvas.style.cursor = prevCursor;
  });
  // One finger is the room's: it turns the room and flicks a level. Two are the browser's, so the page can be
  // zoomed with a pinch. Beside a held sheet every finger is the browser's (`syncInput`).
  canvas.style.touchAction = 'pinch-zoom';
  cursor('grab');
  canvas.addEventListener('pointerdown', onDown);
  canvas.addEventListener('pointermove', onMove);
  canvas.addEventListener('pointerup', onUp);
  canvas.addEventListener('pointercancel', onUp);
  canvas.addEventListener('pointerleave', onLeave);
  canvas.addEventListener('wheel', onWheel, { passive: false });
  canvas.addEventListener('webglcontextlost', onLost);
  document.addEventListener('visibilitychange', onVisibility);

  /* ---------- size, type, start ---------- */
  function resize(): void {
    if (disposed) return;
    const w = canvas.clientWidth || canvas.width;
    const hh = canvas.clientHeight || canvas.height;
    if (!w || !hh) return;
    renderer.setPixelRatio(pixelRatioFor(w, hh, window.devicePixelRatio || 1, lite));
    renderer.setSize(w, hh, false);
    camera.aspect = w / hh;
    camera.fov = fovFor(camera.aspect);
    standBack = backFor(camera.aspect, camera.fov);
    camera.updateProjectionMatrix();
    view.width = w;
    view.height = hh;
    const box = canvas.getBoundingClientRect();
    boxX = box.left;
    boxY = box.top;
    const wasTall = tall;
    tall = isTall();
    const wasRest = rest;
    rest = tall ? TALL_PITCH : PITCH;
    // the range is worked out from the resting tilt `PITCH`; it is kept as an offset from the tilt this window rests at
    const range = lookRange(camera.fov, camera.aspect, standBack);
    lookMin = Math.min(0, range.min + PITCH - rest);
    lookMax = Math.max(0, range.max + PITCH - rest);
    if (wasTall !== tall) relayout();
    const offs = decalOffsetsFor(camera.aspect, camera.fov, standBack);
    if (offs.some((o, i) => o !== decalOffs[i])) {
      decalOffs = offs;
      placeDecals();
      paintDecals();
    }
    if (rest !== wasRest && !searching && !arriving && !flight) pitchTo = rest + look;
    const was = look;
    look = clamp(look, lookMin, lookMax);
    if (flight?.target.below) look = lookMin;
    if (look !== was && !searching && !arriving) pitchTo = rest + look;
    // the flat layers sit one metre ahead and cover the frame
    const qh = viewHeightAt(1, camera.fov) * 1.02;
    vignette.scale.set(qh * camera.aspect, qh, 1);
    veil.scale.set(qh * camera.aspect, qh, 1);
    dimmer.scale.set(qh * camera.aspect, qh, 1);
    touch();
  }

  /** Ask for the faces the sheets are set in, and draw them again when one arrives. */
  const loadFaces = (): void => {
    const fonts = document.fonts;
    if (!fonts || typeof fonts.load !== 'function') return;
    const family = palette.font;
    const mono = palette.mono;
    const sample = sheets
      .map((s) => (s.record ? `${s.record.kind} ${s.record.title}` : ''))
      .concat(
        place ? [`${place.title} ${place.line}`] : [],
        decals.map((d) => d.text),
        [search.label, name],
      )
      .join(' ')
      .slice(0, 600);
    for (const spec of fontSpecs(family, mono)) {
      let ready: boolean;
      try {
        ready = fonts.check(spec, sample);
      } catch {
        return;
      }
      if (ready) continue;
      fonts.load(spec, sample).then(
        (faces) => {
          if (!disposed && faces.length && palette.font === family && palette.mono === mono) paintAll();
        },
        () => {},
      );
    }
  };

  const setPalette = (p: SiloPalette): void => {
    palette = p;
    style = { ...p, rtl: style.rtl };
    glow = cssLuminance(p.paper) < 0.18 ? GLOW_DARK : GLOW_PALE;
    const paper = cssColour(p.paper);
    paperTone.setRGB(paper[0] / 255, paper[1] / 255, paper[2] / 255, SRGBColorSpace);
    foot.material.emissive.copy(paperTone);
    paintAll();
    loadFaces();
  };

  setPalette(palette);
  resize();
  if (arriving) {
    pitch = ARRIVAL_PITCH;
    pitchTo = ARRIVAL_PITCH;
  } else {
    pitch = rest;
    pitchTo = rest;
  }
  setWayBack(options.back);
  if (options.place) hangPlace(options.place, { dir: 0, instant: settled, first: true });
  if (options.hold) {
    // a deep link: the page is already the document, and the room is drawn once behind it
    const f = begin(options.hold, travellerFor(options.hold), false);
    f.p = 1;
    snap = true;
  } else if (search.active) {
    const first = search;
    search = { ...first, active: false };
    applySearch(first);
  }
  touch();

  return {
    setPlace(next, opts) {
      if (disposed) return;
      if (place && place.id === next.id && opts.dir === 0) fillPlace(next.id, next.sheets, next.state, next);
      else {
        setFocus(null, -1);
        hangPlace(next, opts);
      }
    },
    fillPlace(id, list, state, head) {
      if (!disposed) fillPlace(id, list, state, head);
    },
    setBack(records) {
      if (!disposed) setWayBack(records);
    },
    rowBy(n) {
      // a sheet that is out keeps the room where its page wants it. Down from the eye row goes up the list as well
      // (there is nothing below it), so either arrow reads the list on.
      if (!disposed && !flight && !searching) setRow(home === 0 && n < 0 ? -n : home + n);
    },
    setSearch(next) {
      if (!disposed) applySearch(next);
    },
    setName(next) {
      if (disposed || next === name) return;
      name = next;
      paintName();
      loadFaces();
    },
    setDecals(next) {
      if (disposed) return;
      decals = next.slice(0, DECAL_OFFSETS.length);
      if (hoverDecal >= decals.length) setHoverDecal(-1);
      paintDecals();
      loadFaces();
    },
    setPalette(p) {
      if (!disposed) setPalette(p);
    },
    setDir(dir) {
      const rtl = dir === 'rtl';
      if (disposed || style.rtl === rtl) return;
      style = { ...style, rtl };
      relayout();
      placeDecals();
      paintAll();
    },
    setStill(v) {
      if (disposed || still === v) return;
      still = v;
      if (v) {
        if (arriving) {
          arriving = false;
          veil.visible = false;
          if (!searching && !flight) pitchTo = rest + look;
        }
        if (hFree) {
          hFree = false;
          home = rowAt(h, rowMax);
          hTo = rowHeight(home);
          over = 0;
        }
        // the frame that follows draws everything where it was going
        caret = true;
        if (searching) paint(titleSheet);
      } else {
        last = 0;
        caretT0 = performance.now();
      }
      touch();
    },
    setVisible(v) {
      if (disposed || visible === v) return;
      visible = v;
      if (v) {
        last = 0;
        touch();
      } else stop();
    },
    blur() {
      if (disposed) return;
      setFocus(null, -1);
    },
    face(to) {
      if (disposed || flight) return;
      if (to.kind === 'decal') {
        const i = decals.findIndex((d) => d.id === to.id);
        if (i < 0) return;
        setFocus(null, i);
        // the nearest of the places it is painted
        let best = Infinity;
        for (let copy = 0; copy < NAME_COPIES; copy++) {
          const at = facingTurn(decalTheta(i, copy, style.rtl, decalOffs), turn);
          if (Math.abs(at - turn) < Math.abs(best - turn)) best = at;
        }
        home = 0;
        look = 0;
        hFree = false;
        hv = 0;
        over = 0;
        if (!searching) {
          hTo = rowHeight(0);
          pitchRate = 3.2;
          pitchTo = rest;
        }
        target = best;
        free = false;
        touch();
        return;
      }
      const s = sheetFor(to);
      if (!s) return;
      setFocus(s, -1);
      home = s.kind === 'content' ? s.slot.row : 0;
      look = s.kind === 'back' ? lookMin : 0;
      hFree = false;
      hv = 0;
      over = 0;
      if (!searching) {
        hTo = rowHeight(home);
        pitchRate = 3.2;
        pitchTo = rest + look;
      }
      face(s);
    },
    turnBy(columns) {
      // a sheet held at the reader stays put
      if (disposed || searching || flight) return;
      target = turnByColumns(target, columns);
      free = false;
      touch();
    },
    hold(t, opts) {
      if (!disposed && !lost) hold(t, !!opts?.instant);
    },
    release(opts) {
      if (!disposed && !lost) letReturn(!!opts?.instant);
    },
    setSheetElement(el) {
      if (disposed || el === sheetEl) return;
      const f = flight;
      if (sheetEl) {
        letGo(sheetEl, false);
        if (f) f.dom = false;
      }
      sheetEl = el;
      // a page that is already held is live from the start
      if (el && f && f.p >= 1 && f.dir > 0) el.setAttribute(LIVE_ATTR, '');
      if (f && !resting) touch();
    },
    sheetReady() {
      if (disposed) return;
      holdReady = true;
      if (flight && !resting) touch();
    },
    setHoldRect(rect) {
      const f = flight;
      if (disposed || !f) return;
      f.target = { ...f.target, rect };
      f.rect = rect;
      touch();
    },
    resize,
    dispose() {
      if (disposed) return;
      for (const step of undo.splice(0).reverse()) step();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
}
