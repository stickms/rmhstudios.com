/**
 * The silo (RMH Research home, 2026-12-17): the reader stands at the bottom of a very tall concrete silo, with
 * white light coming down from the opening far above. Sheets of paper fall and settle on the curved wall in a ring
 * at eye level, and they are the navigation. Ported from the approved single-file study; the page around it is
 * SiloHome.tsx, and the two meet at silo-types.ts. Everything here is drawn by the studio's own code (silo-draw.ts):
 * no model, no picture file, no texture pack.
 *
 * How it answers the reader. A vertical wheel brings the next section's stack of sheets down to the eye: the
 * camera never rises, every sheet is lowered by the level's height instead. A horizontal wheel or a drag turns the
 * room on a spring. Dragging up or down tilts the view inside a clamp worked out from the window's shape
 * (`minPitch` in silo-math.ts), so the floor never comes into the frame and the row of six sheets under the ring is
 * seen by looking down. A click on a record brings the reader to it and swaps the small sheet for a strip three
 * sheets long, drawn in full and unlit so its ink keeps the page's own contrast; the wheel, a drag or `scrollRead`
 * moves the strip. The first sheet of the ring is blank: while the page says the search is active it is held at the
 * reader and shows what the page says was typed. On a phone a quick vertical flick that starts on the wall, or two
 * fingers dragged up or down, changes level.
 *
 * The page owns the words, the data and the keyboard. This file owns the picture, the camera and the pointer, and
 * it is the only one that imports three.js, so the page can load it after first paint.
 *
 * Still (`still: true`, `setStill(true)`): no arrival, no fall, no drift, no spring and no blinking caret. Every
 * change is drawn finished, in one frame, and then the loop stops until the next change.
 *
 * Cost, per frame (stated per design.md section 1). The loop draws only while something moves or changed, and
 * never while `setVisible(false)` or the tab is hidden. With motion on, the room drifts and dust falls at rest,
 * which the owner asked for; while that is all that moves, drawing is held to about 30 frames a second (measured:
 * a frame every 33 ms on a 60 Hz display), and a turn, a scroll, a fall or a hover takes it to the display's rate
 * until it settles. Under Still at rest it draws nothing (measured: 0 frames). Measured 2026-12-17 from
 * `renderer.info` on a development bundle (headless Chromium, software GL, 1280 x 800 at pixel ratio 1, six
 * sections of twelve records and six sheets below, so all 84 sheets hung): the ring at rest is 28 draw calls and
 * 12,522 triangles; a sheet being read is 15 calls and 12,158 triangles; the most in one frame was 157 calls and
 * 23,818 triangles, looking straight up the stacks (two calls a sheet, the sheet and its shadow). Up to 12
 * geometries and 93 textures. Texture memory, worked out from the canvas sizes with their mipmaps: 15 MB for the
 * room (two 1024 concrete tiles, the weathering, glow, haze and shadow), 2.3 MB for each of the ring's six sheets
 * and 1.3 MB for each other sheet, so 129 MB with all 84 hung, and 27 MB more once a sheet has been read (the
 * strip). The sheets are most of it, and the figure falls with the number of records the page sends. On a weak
 * device (`lite`) every drawing is half the size each way and the dust is left out: 52 MB, and 7 MB for the
 * strip. In main memory the page keeps two sheet-sized canvases; every sheet is drawn on one of them and sent to
 * the graphics card at once, six sheets a frame. One hemisphere light and one directional light, no shadow maps
 * (each sheet's shadow is a soft box drawn once and shared), no post-processing, no environment map. The pixel
 * ratio is capped at 2 and again so the drawing buffer stays near 2.5 megapixels (a 2560 x 1440 window draws
 * 2108 x 1185); under `lite` it is 1. Building the scene took 0.7 to 0.9 s on that machine (0.2 to 0.3 s under
 * `lite`), most of it the concrete tile, once. Frame time was not measured on a real graphics card: the software
 * renderer used here manages 4 frames a second at this size and says nothing about one.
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
  FogExp2,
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
  Raycaster,
  RepeatWrapping,
  RingGeometry,
  SRGBColorSpace,
  Scene,
  Sprite,
  SpriteMaterial,
  TorusGeometry,
  Vector2,
  WebGLRenderer,
  type Material,
  type Texture,
} from 'three';
import type {
  CreateSiloScene,
  SiloAction,
  SiloBlock,
  SiloOptions,
  SiloPalette,
  SiloRecord,
  SiloScene,
  SiloSearch,
} from './silo-types';
import { clamp } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import {
  ARRIVAL_PITCH,
  BACK,
  EYE,
  FLOOR_Y,
  HEIGHT,
  PITCH,
  RADIUS as R,
  READ_FORWARD,
  SCROLL_MAX,
  SECTIONS,
  SECTION_SLOTS,
  SHEET_H,
  SHEET_OFF,
  SHEET_PX_H,
  SHEET_PX_W,
  SHEET_W,
  STRIP_OFF,
  STRIP_PX_H,
  STRIP_PX_W,
  STRIP_SHEETS,
  TAU,
  approach,
  arrivalDrop,
  belowSlot,
  colAngle,
  cubicBezier,
  facingTurn,
  fovFor,
  levelHeight,
  levelOf,
  lookRange,
  pixelRatioFor,
  readScrollMax,
  refillDrop,
  ringSlot,
  sectionSlot,
  springStep,
  turnByColumns,
  viewHeightAt,
  type Slot,
} from './silo-math';
import {
  concreteMaps,
  cssLuminance,
  drawReadingStrip,
  drawSearchSheet,
  drawSectionSheet,
  drawSheet,
  fontSpecs,
  glowCanvas,
  hazeCanvas,
  makeCanvas,
  shadowCanvas,
  stainsCanvas,
  vignetteCanvas,
  type ActionBox,
  type Ctx,
  type SheetStyle,
} from './silo-draw';

const UP = Math.PI / 2;
/** The room's own colours: the haze the shaft fades into, the steel of the hoops, the lights. */
const HAZE = 0xe9edf0;
const STEEL = 0x6a7077;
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
const GLOW_PALE = 0.2;
const GLOW_DARK = 0.6;
/** The reading strip is unlit. It starts at the tone the lit sheet had and comes up to full as it arrives. */
const STRIP_TONE = 0.8;
/**
 * The order things are drawn in after the concrete: the darkened edges of the frame, then the sheets, then the
 * haze, glow and dust, then the white-out. The sheets go after the darkening so their ink keeps its contrast out to
 * the corners of the frame. To be drawn there they sit in the blended pass, though nothing of them is see-through.
 */
const ORDER_EDGES = 20;
const ORDER_SHEET = 22;
const ORDER_AIR = 24;
const ORDER_VEIL = 30;
const OVER_EDGES = { transparent: true, forceSinglePass: true } as const;

type SheetGfx = {
  group: Group;
  mesh: Mesh<BufferGeometry, MeshStandardMaterial>;
  shadow: Mesh<BufferGeometry, MeshBasicMaterial>;
  tex: CanvasTexture;
  /** False until its drawing has been sent to the graphics card; it stays hidden until then. */
  painted: boolean;
};

type Sheet = {
  kind: 'ring' | 'record' | 'below';
  /** The section it belongs to (its own index for a ring sheet), or -1 for the row below. */
  sec: number;
  index: number;
  slot: Slot;
  record: SiloRecord | null;
  gfx: SheetGfx | null;
  y: number;
  delay: number;
  lift: number;
  /** A small fixed lean, so the sheets do not hang like tiles. */
  lean: number;
  theta: number;
};

const inert = (): SiloScene => ({
  setRecords() {},
  setBelow() {},
  setBody() {},
  setSearch() {},
  setPalette() {},
  setStill() {},
  setVisible() {},
  setLevel() {},
  turnBy() {},
  read() {},
  unread() {},
  scrollRead() {},
  resize() {},
  dispose() {},
});

export const createSiloScene: CreateSiloScene = (canvas: HTMLCanvasElement, options: SiloOptions): SiloScene => {
  const lite = options.lite;
  let renderer: WebGLRenderer;
  try {
    renderer = new WebGLRenderer({ canvas, antialias: !lite, powerPreference: 'high-performance' });
  } catch {
    // no WebGL at all: the page shows its flat form
    queueMicrotask(() => options.onLost());
    return inert();
  }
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

  /* ---------- state ---------- */
  let still = options.still;
  let visible = true;
  let disposed = false;
  let lost = false;
  let palette: SiloPalette = options.palette;
  let style: SheetStyle = { ...palette, rtl: options.dir === 'rtl' };
  let glow = GLOW_PALE;
  let search: SiloSearch = { ...options.search };
  let searching = false;
  let caret = true;
  let caretT0 = 0;
  let dismissing = false;

  let turn = 0;
  let vel = 0;
  let target = 0;
  let free = false;
  let orb = 0;
  let h = EYE;
  let hTo = EYE;
  let hv = 0;
  let hFree = false;
  /** The level the room rests at when no sheet is held. */
  let home = 0;
  let level = 0;
  let pitch = PITCH;
  let pitchTo = PITCH;
  let pitchRate = 3.2;
  let look = 0;
  let lookMin = -0.4;
  let lookMax = 1.25;
  /** 0 on the wall, 1 with a sheet held at the reader. */
  let rd = 0;
  let reading: Sheet | null = null;
  let rs = 0;
  let rsNow = 0;
  let rsMax = 0;
  let boxes: ActionBox[] = [];
  let hover: Sheet | null = null;
  let mx = 0;
  let my = 0;
  let wheelT = 0;
  let arriving = !still;
  let arrivalT0 = -1;
  let firstFrame = false;

  const bodies = new Map<string, { body: SiloBlock[]; actions: SiloAction[] | undefined }>();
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
  // the ring's six sheets are drawn at full size, since the blank one is read close up; the rest at three quarters,
  // which is still more pixels than a sheet on the wall covers. A weak device gets half for both.
  const ringScale = lite ? 0.5 : 1;
  const recordScale = lite ? 0.5 : 0.75;
  const ringScratch = makeCanvas(SHEET_PX_W * ringScale, SHEET_PX_H * ringScale);
  const recordScratch = lite ? ringScratch : makeCanvas(SHEET_PX_W * recordScale, SHEET_PX_H * recordScale);

  const sheets: Sheet[] = [];
  const hang = (kind: Sheet['kind'], sec: number, index: number, slot: Slot, record: SiloRecord | null): Sheet => {
    const drop = arrivalDrop(slot);
    const s: Sheet = {
      kind,
      sec,
      index,
      slot,
      record,
      gfx: null,
      y: still ? slot.y : drop.y,
      delay: still ? 0 : drop.delay,
      lift: 0,
      lean: Math.sin(rnd() * 9) * 0.03,
      theta: colAngle(slot.col),
    };
    sheets.push(s);
    return s;
  };
  const ring: Sheet[] = [];
  const stacks: Sheet[][] = [];
  const below: Sheet[] = [];
  for (let k = 0; k < SECTIONS; k++) ring.push(hang('ring', k, k, ringSlot(k), null));
  for (let k = 0; k < SECTIONS; k++) {
    const list: Sheet[] = [];
    for (let i = 0; i < SECTION_SLOTS; i++) {
      list.push(hang('record', k, i, sectionSlot(k, i), options.sections[k]?.records[i] ?? null));
    }
    stacks.push(list);
  }
  for (let i = 0; i < SECTIONS; i++) below.push(hang('below', -1, i, belowSlot(i), options.below[i] ?? null));

  /** Whether a sheet has anything to show. A ring sheet shows its section; the others show a record. */
  const shown = (s: Sheet): boolean => (s.kind === 'ring' ? !!options.sections[s.sec] : !!s.record);
  const homeOf = (s: Sheet): number => (s.kind === 'record' ? s.sec + 1 : 0);

  const gfxOf = (s: Sheet): SheetGfx => {
    if (s.gfx) return s.gfx;
    const t = tex((s.kind === 'ring' ? ringScratch : recordScratch).canvas);
    const group = new Group();
    group.rotation.order = 'YXZ';
    const mesh = new Mesh(
      sheetGeo,
      mat(
        new MeshStandardMaterial({
          map: t,
          roughness: 0.88,
          side: DoubleSide,
          emissive: SKY_LIGHT,
          emissiveMap: t,
          emissiveIntensity: glow,
          ...OVER_EDGES,
        }),
      ),
    );
    mesh.renderOrder = ORDER_SHEET;
    const shadow = new Mesh(
      shadowGeo,
      mat(new MeshBasicMaterial({ map: shadowTex, transparent: true, opacity: 0.6, depthWrite: false, fog: false })),
    );
    group.add(shadow, mesh);
    scene.add(group);
    s.gfx = { group, mesh, shadow, tex: t, painted: false };
    return s.gfx;
  };

  /**
   * Every sheet is drawn on a shared canvas and sent to the graphics card at once, so the page holds two sheets'
   * worth of canvas, not one for each of the 84.
   */
  const paintNow = (s: Sheet): void => {
    if (!shown(s) || lost) return;
    const g = gfxOf(s);
    const section = options.sections[s.sec];
    if (s.kind === 'ring' && s.index === 0) {
      drawSearchSheet(ringScratch.ctx, ringScale, style, search, searching ? caret : true);
    } else if (s.kind === 'ring' && section) {
      drawSectionSheet(ringScratch.ctx, ringScale, style, section.name, section.line);
    } else if (s.record) drawSheet(recordScratch.ctx, recordScale, style, s.record);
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

  // the reading strip: made at the first read, since it is the largest drawing here. Its canvas is emptied once
  // the drawing is on the graphics card and sized again for the next one.
  let strip: {
    mesh: Mesh<BufferGeometry, MeshBasicMaterial>;
    canvas: HTMLCanvasElement;
    ctx: Ctx;
    tex: CanvasTexture;
    scale: number;
  } | null = null;
  const stripOf = () => {
    if (strip) return strip;
    const scale = Math.min(lite ? 0.5 : 1, renderer.capabilities.maxTextureSize / STRIP_PX_H);
    const { canvas: c, ctx } = makeCanvas(1, 1);
    const t = tex(c);
    const mesh = new Mesh(
      curve(SHEET_W, SHEET_H * STRIP_SHEETS),
      mat(new MeshBasicMaterial({ map: t, side: DoubleSide, fog: false, toneMapped: false, ...OVER_EDGES })),
    );
    mesh.renderOrder = ORDER_SHEET;
    mesh.visible = false;
    scene.add(mesh);
    strip = { mesh, canvas: c, ctx, tex: t, scale };
    return strip;
  };
  const paintStrip = (): void => {
    if (!reading || !reading.record || lost) return;
    const st = stripOf();
    const rec = reading.record;
    const sent = bodies.get(rec.id);
    st.canvas.width = Math.round(STRIP_PX_W * st.scale);
    st.canvas.height = Math.round(STRIP_PX_H * st.scale);
    const out = drawReadingStrip(st.ctx, st.scale, style, rec, sent?.body ?? rec.body, sent?.actions ?? rec.actions);
    boxes = out.actions;
    rsMax = readScrollMax(out.height);
    rs = clamp(rs, 0, rsMax);
    st.tex.needsUpdate = true;
    renderer.initTexture(st.tex);
    st.canvas.width = 1;
    st.canvas.height = 1;
    touch();
  };

  const paintAll = (): void => {
    // the rows the reader sees first are drawn first
    for (const s of ring) paint(s);
    for (const s of below) paint(s);
    for (const list of stacks) for (const s of list) paint(s);
    paintStrip();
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

  const face = (s: Sheet): void => {
    target = facingTurn(s.theta + orb, turn);
    free = false;
    touch();
  };

  const report = (): void => {
    const l = searching ? 0 : reading ? homeOf(reading) : levelOf(h);
    if (l !== level) {
      level = l;
      options.onLevel(l);
    }
  };

  function unread(): void {
    if (!reading) return;
    const s = reading;
    reading = null;
    boxes = [];
    if (strip) strip.mesh.visible = false;
    home = homeOf(s);
    if (!searching) {
      hTo = levelHeight(home);
      pitchTo = PITCH + look;
    }
    hFree = false;
    touch();
    options.onRead(null);
  }

  function read(s: Sheet): void {
    if (!s.record || reading === s) return;
    if (reading) unread();
    reading = s;
    rs = 0;
    rsNow = 0;
    paintStrip();
    stripOf().mesh.visible = true;
    face(s);
    hTo = s.slot.y;
    hFree = false;
    pitchTo = 0;
    pitchRate = 3.2;
    touch();
    options.onRead(s.record);
  }

  function setLevel(l: number): void {
    unread();
    home = clamp(Math.round(l), 0, SECTIONS);
    look = 0;
    hFree = false;
    if (!searching) {
      hTo = levelHeight(home);
      pitchTo = PITCH;
    }
    touch();
  }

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
    if (s.kind === 'ring' && s.index === 0) {
      options.onSearchRequest();
      return;
    }
    if (!leaveSearch()) return;
    if (s.kind === 'ring') setLevel(s.index + 1);
    else if (!s.record) return;
    else if (s.kind === 'below' || s.record.open === 'go') options.onGo(s.record);
    else read(s);
  };

  function setHover(s: Sheet | null): void {
    if (hover === s) return;
    hover = s;
    touch();
  }

  const applySearch = (next: SiloSearch): void => {
    const was = searching;
    const blank = ring[0];
    const changed =
      next.active !== search.active || next.text !== search.text || next.label !== search.label || next.busy !== search.busy;
    if (next.text !== search.text) {
      caret = true;
      caretT0 = performance.now();
    }
    search = { ...next };
    searching = next.active && !!blank && shown(blank);
    if (searching && !was && blank) {
      unread();
        caret = true;
      caretT0 = performance.now();
      home = 0;
      face(blank);
      hTo = blank.slot.y;
      hFree = false;
      pitchTo = 0;
      pitchRate = 3.2;
    } else if (!searching && was) {
      hTo = levelHeight(home);
      pitchTo = PITCH + look;
    }
    if (changed && blank) paint(blank);
    touch();
  };

  function frame(now: number): void {
    raf = 0;
    if (!canRun()) return;
    const moving = !still;
    // while only the drift moves, every other display frame is enough
    if (moving && !active && now - lastDraw < 30) {
      schedule();
      return;
    }
    const dt = last ? Math.min(0.05, (now - last) / 1000) : 0.016;
    last = now;
    lastDraw = now;
    const t = now / 1000;
    const ex = (rate: number): number => (still ? 1 : approach(dt, rate));
    let busy = false;

    // draw the sheets that are waiting: six a frame, so a full wall does not hold up the first frames
    let room = still ? Infinity : 6;
    for (const s of waiting) {
      if (room-- <= 0) break;
      waiting.delete(s);
      paintNow(s);
    }
    if (waiting.size) busy = true;

    if (arriving) {
      if (arrivalT0 < 0) arrivalT0 = now;
      const e = (now - arrivalT0) / 1000;
      veil.material.opacity = 1 - easeOut(e / ARRIVAL_S);
      if (e >= ARRIVAL_LOOK_S && pitchTo === ARRIVAL_PITCH) {
        pitchRate = 0.8;
        pitchTo = PITCH + look;
      }
      if (e >= ARRIVAL_S) {
        arriving = false;
        veil.visible = false;
      }
      busy = true;
    }

    // the turn
    if (free && !dragging && now - wheelT > 150) {
      free = false;
      target = turn + vel * 0.3;
    }
    if (still) {
      turn = target;
      vel = 0;
      free = false;
    } else if (!dragging && !free) {
      const s = springStep(turn, vel, target, dt);
      turn = s.x;
      vel = s.v;
    }
    if (moving && (free || dragging || Math.abs(target - turn) > 0.0004 || Math.abs(vel) > 0.0004)) busy = true;

    // the height
    if (hFree && (still || now - wheelT > 180)) {
      hFree = false;
      home = levelOf(h + hv * 0.3);
      hTo = levelHeight(home);
      hv = 0;
    }
    if (hFree) busy = true;
    else if (Math.abs(hTo - h) > 0.002) {
      h += (hTo - h) * ex(2.3);
      busy = true;
    } else h = hTo;
    if (Math.abs(pitchTo - pitch) > 0.0005) {
      pitch += (pitchTo - pitch) * ex(pitchRate);
      busy = true;
    }
    const rdTo = reading || searching ? 1 : 0;
    if (Math.abs(rdTo - rd) > 0.001) {
      rd += (rdTo - rd) * ex(3);
      busy = true;
    } else rd = rdTo;
    report();

    // the caret blinks while the blank sheet is held
    if (searching && moving) {
      const on = Math.floor((now - caretT0) / 530) % 2 === 0;
      const blank = ring[0];
      if (on !== caret && blank) {
        caret = on;
        paint(blank);
      }
    }

    const par = moving ? 1 - rd : 0;
    const yaw = -turn;
    const off = -BACK * (1 - rd) + READ_FORWARD * rd;
    camera.position.set(-Math.sin(yaw) * off, EYE, -Math.cos(yaw) * off);
    camera.rotation.set(
      pitch - my * 0.05 * par + par * Math.sin(t * 0.17) * 0.004,
      yaw - mx * 0.07 * par + par * Math.sin(t * 0.21) * 0.006,
      0,
    );
    // the room drifts while nothing is held or pointed at
    if (moving && !reading && !searching && !hover && !dragging) orb += dt * 0.022;

    const shift = h - EYE;
    for (const s of sheets) {
      const g = s.gfx;
      if (!g) continue;
      if (!shown(s)) {
        g.group.visible = false;
        continue;
      }
      const held = reading === s || (searching && s === ring[0]);
      const hot = hover === s && reading !== s ? 1 : 0;
      if (still) {
        s.y = s.slot.y;
        s.delay = 0;
      } else if (s.delay > 0) {
        s.delay -= dt;
        busy = true;
      } else if (Math.abs(s.slot.y - s.y) > 0.004) {
        s.y += (s.slot.y - s.y) * ex(0.75);
        busy = true;
      }
      const liftTo = hot * 0.42;
      if (Math.abs(liftTo - s.lift) > 0.002) {
        s.lift += (liftTo - s.lift) * ex(7);
        busy = true;
      }
      const th = s.theta + orb;
      const r = R - SHEET_OFF - s.lift;
      const slide = Math.min(1, Math.abs(s.y - s.slot.y) / 6);
      const flatten = (1 - Math.min(1, s.lift / 0.4)) * (held ? 1 - rd : 1);
      const wy = s.y - shift;
      // under the floor a sheet is out of the room
      g.group.visible = g.painted && wy + SHEET_H / 2 > FLOOR_Y && reading !== s;
      if (reading === s && strip) {
        if (Math.abs(rs - rsNow) > 0.001) {
          rsNow += (rs - rsNow) * ex(9);
          busy = true;
        }
        strip.mesh.position.set(Math.sin(th) * (R - STRIP_OFF), wy - SHEET_H + rsNow, Math.cos(th) * (R - STRIP_OFF));
        strip.mesh.rotation.set(0, th + Math.PI, 0);
        strip.mesh.material.color.setScalar(STRIP_TONE + (1 - STRIP_TONE) * rd);
      }
      g.group.position.set(Math.sin(th) * r, wy, Math.cos(th) * r);
      g.group.rotation.set(
        -s.lift * 0.4,
        th + Math.PI,
        (s.lean + (moving ? Math.sin(t * 2.3 + s.index + s.slot.col) * 0.03 * slide : 0)) * flatten,
      );
      g.mesh.material.emissiveIntensity = glow + (searching && s === ring[0] ? rd * 0.45 : 0);
      g.shadow.position.set(0, -0.07 - s.lift * 0.5, -0.02 - s.lift);
      g.shadow.scale.setScalar(1 + s.lift * 0.35);
      g.shadow.material.opacity = 0.62 / (1 + s.lift * 2.4);
    }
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
    // with motion on the drift keeps the loop alive; under Still it stops here until the next change
    if (moving || busy) schedule();
  }

  /* ---------- the pointer ---------- */
  const ray = new Raycaster();
  const ndc = new Vector2();
  type Hit = { sheet: Sheet | null; strip: boolean; action: string | null };
  const NONE: Hit = { sheet: null, strip: false, action: null };
  const pick = (e: { clientX: number; clientY: number }): Hit => {
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return NONE;
    ndc.set(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
    ray.setFromCamera(ndc, camera);
    const list: Mesh[] = [];
    for (const s of sheets) if (s.gfx && s.gfx.group.visible) list.push(s.gfx.mesh);
    if (strip && strip.mesh.visible) list.push(strip.mesh);
    const hit = ray.intersectObjects(list, false)[0];
    if (!hit) return NONE;
    if (strip && hit.object === strip.mesh) {
      let action: string | null = null;
      if (hit.uv) {
        const px = hit.uv.x * STRIP_PX_W;
        const py = (1 - hit.uv.y) * STRIP_PX_H;
        for (const b of boxes) if (px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h) action = b.id;
      }
      return { sheet: null, strip: true, action };
    }
    return { sheet: sheets.find((s) => s.gfx?.mesh === hit.object) ?? null, strip: false, action: null };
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
  let downT = 0;
  let downOnWall = false;
  let midY = 0;
  let stepAcc = 0;
  const cursor = (c: string): void => {
    if (canvas.style.cursor !== c) canvas.style.cursor = c;
  };
  const scrollRead = (metres: number): void => {
    rs = clamp(rs + metres, 0, rsMax);
    touch();
  };
  /** Move the stacks by `k` metres, as the wheel does, and let them settle on the nearest level afterwards. */
  const scrollLevels = (k: number, now: number): void => {
    h = clamp(h + k, levelHeight(0), SCROLL_MAX);
    hv = hv * 0.6 + (k / 0.016) * 0.4;
    hTo = h;
    hFree = true;
    wheelT = now;
    touch();
  };
  const meanY = (): number => {
    let sum = 0;
    for (const p of pointers.values()) sum += p.y;
    return pointers.size ? sum / pointers.size : 0;
  };

  const onDown = (e: PointerEvent): void => {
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
      moved = 0;
      lastX = downX = e.clientX;
      lastY = downY = e.clientY;
      lastT = downT = performance.now();
      const hit = pick(e);
      downOnWall = !hit.sheet && !hit.strip;
      cursor('grabbing');
    } else if (pointers.size === 2) {
      twoFinger = true;
      midY = meanY();
      stepAcc = 0;
      moved = 99;
    }
    touch();
  };

  const onMove = (e: PointerEvent): void => {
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
    if (twoFinger && pointers.size >= 2) {
      const y = meanY();
      const dy = y - midY;
      midY = y;
      if (reading) scrollRead(-dy * 0.006);
      else if (leaveSearch()) {
        if (still) {
          stepAcc += dy;
          if (Math.abs(stepAcc) > 60) {
            setLevel(home + (stepAcc > 0 ? 1 : -1));
            stepAcc = 0;
          }
        } else scrollLevels(dy * 0.012, now);
      }
      return;
    }
    if (dragging && p && !gestureDone) {
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      const k = -dx * 0.0034;
      moved += Math.abs(dx) + Math.abs(dy);
      if (moved > 6 && reading) scrollRead(-dy * 0.006);
      else if (moved > 6 && leaveSearch()) {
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
        look = clamp(look + dy * 0.0034, lookMin, lookMax);
        pitchRate = 3.2;
        pitchTo = PITCH + look;
        if (still) pitch = pitchTo;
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
      cursor(hit.sheet || hit.action ? 'pointer' : 'grab');
      // the view leans a little toward the pointer, so a move is a change
      if (!still) touch();
    }
  };

  const onUp = (e: PointerEvent): void => {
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
      if (hit.action && reading?.record) options.onAction(reading.record, hit.action);
      else if (hit.sheet) act(hit.sheet);
      else if (!hit.strip) {
        unread();
        options.onDismiss();
      }
      return;
    }
    // a quick vertical flick on the wall changes level: a phone has no wheel
    const dx = e.clientX - downX;
    const dy = e.clientY - downY;
    const quick = performance.now() - downT < 400;
    if (e.pointerType === 'touch' && downOnWall && !reading && !searching && quick && Math.abs(dy) > 70 && Math.abs(dy) > 1.6 * Math.abs(dx)) {
      vel = 0;
      target = turn;
      free = false;
      setLevel(home + (dy > 0 ? 1 : -1));
      return;
    }
    if (!still) {
      free = false;
      target = turn + vel * 0.3;
    }
  };

  const onLeave = (): void => setHover(null);

  const onWheel = (e: WheelEvent): void => {
    e.preventDefault();
    const u = e.deltaMode === 1 ? 32 : 1;
    const dx = e.deltaX * u;
    const dy = e.deltaY * u;
    const now = performance.now();
    if (reading) {
      scrollRead(clamp(dy, -160, 160) * 0.005);
      return;
    }
    if (!leaveSearch()) return;
    if (still) {
      if (now - wheelT > 380 && Math.abs(dy) > 8 && Math.abs(dy) >= Math.abs(dx)) {
        setLevel(home + (dy < 0 ? 1 : -1));
        wheelT = now;
      } else if (now - wheelT > 380 && Math.abs(dx) > 8 && Math.abs(dx) > Math.abs(dy)) {
        target = turnByColumns(target, dx > 0 ? 1 : -1);
        wheelT = now;
        touch();
      }
      return;
    }
    if (Math.abs(dy) >= Math.abs(dx)) scrollLevels(-clamp(dy, -160, 160) * 0.014, now);
    else {
      const k = clamp(dx, -140, 140) * 0.0019;
      turn += k;
      vel = vel * 0.6 + (k / 0.016) * 0.4;
      target = turn;
      free = true;
      wheelT = now;
        touch();
    }
  };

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
    options.onLost();
  };

  const prevTouchAction = canvas.style.touchAction;
  const prevCursor = canvas.style.cursor;
  canvas.style.touchAction = 'none';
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
    camera.updateProjectionMatrix();
    const range = lookRange(camera.fov, camera.aspect);
    lookMin = range.min;
    lookMax = range.max;
    const was = look;
    look = clamp(look, lookMin, lookMax);
    if (look !== was && !reading && !searching && !arriving) pitchTo = PITCH + look;
    // the two flat layers sit one metre ahead and cover the frame
    const qh = viewHeightAt(1, camera.fov) * 1.02;
    vignette.scale.set(qh * camera.aspect, qh, 1);
    veil.scale.set(qh * camera.aspect, qh, 1);
    touch();
  }

  /** Ask for the faces the sheets are set in, and draw them again when one arrives. */
  const loadFaces = (): void => {
    const fonts = document.fonts;
    if (!fonts || typeof fonts.load !== 'function') return;
    const family = palette.font;
    const sample = sheets
      .map((s) => (s.record ? `${s.record.kind} ${s.record.title}` : ''))
      .concat(options.sections.map((s) => s.name), [search.label])
      .join(' ')
      .slice(0, 600);
    for (const spec of fontSpecs(family)) {
      let ready: boolean;
      try {
        ready = fonts.check(spec, sample);
      } catch {
        return;
      }
      if (ready) continue;
      fonts.load(spec, sample).then(
        (faces) => {
          if (!disposed && faces.length && palette.font === family) paintAll();
        },
        () => {},
      );
    }
  };

  const setPalette = (p: SiloPalette): void => {
    palette = p;
    style = { ...p, rtl: options.dir === 'rtl' };
    glow = cssLuminance(p.paper) < 0.18 ? GLOW_DARK : GLOW_PALE;
    paintAll();
    loadFaces();
  };

  if (arriving) {
    pitch = ARRIVAL_PITCH;
    pitchTo = ARRIVAL_PITCH;
  }
  setPalette(palette);
  resize();
  if (search.active) {
    const first = search;
    search = { ...first, active: false };
    applySearch(first);
  }
  touch();

  const findRecord = (id: string): Sheet | undefined => sheets.find((s) => s.kind !== 'ring' && s.record?.id === id);

  return {
    setRecords(sectionIndex, records, fall) {
      const list = stacks[sectionIndex];
      if (disposed || !list) return;
      if (reading && reading.kind === 'record' && reading.sec === sectionIndex && records[reading.index]?.id !== reading.record?.id) {
        unread();
      }
      list.forEach((s, i) => {
        const had = !!s.record;
        s.record = records[i] ?? null;
        if (!s.record) return;
        if (fall && !still) {
          const drop = refillDrop(s.slot, i);
          s.y = drop.y;
          s.delay = drop.delay;
        } else if (!had || still) {
          s.y = s.slot.y;
          s.delay = 0;
        }
        paint(s);
      });
      if (reading && reading.kind === 'record' && reading.sec === sectionIndex) paintStrip();
      loadFaces();
      touch();
    },
    setBelow(records) {
      if (disposed) return;
      below.forEach((s, i) => {
        const had = !!s.record;
        s.record = records[i] ?? null;
        if (s.record && !had) {
          s.y = s.slot.y;
          s.delay = 0;
        }
        paint(s);
      });
      loadFaces();
      touch();
    },
    setBody(recordId, body, actions) {
      if (disposed) return;
      bodies.set(recordId, { body, actions });
      if (reading?.record?.id === recordId) paintStrip();
    },
    setSearch(next) {
      if (!disposed) applySearch(next);
    },
    setPalette(p) {
      if (!disposed) setPalette(p);
    },
    setStill(v) {
      if (disposed || still === v) return;
      still = v;
      if (v) {
        if (arriving) {
          arriving = false;
          veil.visible = false;
          if (!reading && !searching) pitchTo = PITCH + look;
        }
        if (hFree) {
          hFree = false;
          home = levelOf(h);
          hTo = levelHeight(home);
        }
        // the frame that follows draws everything where it was going
        caret = true;
        const blank = ring[0];
        if (blank && searching) paint(blank);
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
    setLevel(l) {
      if (!disposed) setLevel(l);
    },
    turnBy(columns) {
      if (disposed || searching) return;
      unread();
      target = turnByColumns(target, columns);
      free = false;
        touch();
    },
    read(recordId) {
      if (disposed) return;
      const s = findRecord(recordId);
      if (s && s.record) read(s);
    },
    unread() {
      if (!disposed) unread();
    },
    scrollRead(pages) {
      if (disposed || !reading) return;
      scrollRead(pages * Math.min(SHEET_H, viewHeightAt(R - STRIP_OFF - READ_FORWARD, camera.fov)));
    },
    resize,
    dispose() {
      if (disposed) return;
      disposed = true;
      stop();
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
      for (const g of geos) g.dispose();
      for (const m of mats) m.dispose();
      for (const t of texs) t.dispose();
      for (const x of extras) x.dispose();
      scene.clear();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
};
