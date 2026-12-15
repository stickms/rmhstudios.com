/**
 * The hero laptop (Home, Orbit 2026-12-14): a modern laptop on a plinth, its screen showing the release the hero names
 * or, while the pointer is on a Stations card, that station. Ported from the laptop study (scratchpad, owner's request:
 * "a modern laptop on a plinth"); everything here is procedural and drawn by the studio, no model, no texture file and no
 * screenshot of any site. The screen is a canvas the module draws itself (`drawScreen`): the release's banner
 * cover-fit (`setImage`), or a station's number, title, sentence and the accent action, in the page's own tokens and
 * face (`setStation`). `setProgress` (lid and camera driven from outside) is kept for a scroll-driven use.
 *
 * Loaded by `HomeObject.tsx` (Home's hero) through a dynamic `import()` once the page is idle, so three.js adds
 * nothing to the first load of `/`.
 *
 * The lid opens once on arrival (`open`, a bounded 1.4s run of frames, the only time a frame asks for the next), and
 * after that it turns toward a fine pointer, up to about 14 degrees (`pointerGain` 4).
 *
 * COST, per frame (stated per design.md section 1): renders ON DEMAND only. A frame is drawn when the lid's opening runs,
 * the pointer (fine pointers, not under Still), the size or the theme changes, at most one per animation frame, and none
 * while the section is off screen, the tab is hidden or nothing changes. Under Still one frame is drawn, lid open, and
 * then only on resize or a theme change. One frame: about 34k triangles in 12 draw calls (the 79 keys are one instanced
 * draw), one directional light plus a hemisphere light and a prefiltered room environment (PMREM, built once at load),
 * no shadow maps (the contact shadow is a baked radial gradient on a plane), no post-processing. The pixel ratio is
 * clamped to 2. The screen texture is redrawn only when the station or the theme changes (a 1024 x 666 2D canvas,
 * under 2 ms). Measured 2026-12-14 on the dev build, headless Chromium with software GL, canvas 640 x 603 CSS px at
 * DPR 1, 121 frames across a full scroll of the first cut's 420svh section (a larger canvas than the hero's 250px): main-thread time per drawn frame median 0.7 ms, p95 4.3 ms,
 * worst 7.9 ms (the worst frames are the screen redraws on a station change). Idle: zero frames.
 */
import {
  ACESFilmicToneMapping,
  CanvasTexture,
  Color,
  CylinderGeometry,
  DirectionalLight,
  Group,
  HemisphereLight,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  PerspectiveCamera,
  PlaneGeometry,
  PMREMGenerator,
  Quaternion,
  Scene,
  SRGBColorSpace,
  Vector3,
  WebGLRenderer,
  type Texture,
} from 'three';
import { lerp } from '@/lib/core/math';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';

/** The page's tokens, read from CSS by the component, so the object follows Day, Night and every bought theme. */
export interface LaptopPalette {
  dark: boolean;
  bg: string;
  surface: string;
  subtle: string;
  border: string;
  text: string;
  muted: string;
  accent: string;
  accentFg: string;
  font: string;
  mono: string;
  rtl: boolean;
}

/** What the screen shows: already translated by the component. */
export interface ScreenStation {
  index: number;
  total: number;
  title: string;
  body: string;
  rows: string[];
  cta: string;
  brand: string;
  /** The small line over the title ("Station 01"). */
  kicker: string;
}

export interface LaptopScene {
  /** `progress` 0..1 through the section; `station` 0..3 (may be fractional between stations for the camera). */
  setProgress(progress: number, station: number): void;
  /**
   * Open the lid and bring the camera round in one bounded move of `ms` milliseconds (the hero's arrival), then stop.
   * The move's clock starts at the first frame actually drawn, `delayMs` after it, never at this call: the first frame
   * can land well after the scene is made (shaders compile), and a clock started here would show the lid already part
   * open, a jump from the closed stand-in. Under Still the lid is simply open.
   */
  open(ms: number, delayMs?: number): void;
  /** Show a picture (a release's banner) on the screen, cover-fit, in place of a station. `null` goes back. */
  setImage(image: CanvasImageSource | null): void;
  setPointer(x: number, y: number): void;
  setStation(screen: ScreenStation): void;
  setPalette(palette: LaptopPalette): void;
  setVisible(visible: boolean): void;
  resize(): void;
  /** Milliseconds the last frame took on the CPU side (submitting it), for the cost note. */
  lastFrameMs(): number;
  dispose(): void;
}

const SCREEN_W = 1024;
const SCREEN_H = 666; // 28.6 : 18.6, the panel's aspect
/** The share of the section that opens the lid before the first station. Mirrors `OPEN_SHARE` in HomeStations. */
const OPEN_END = 0.12;

const ease = (t: number) => (t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t));

export function createLaptopScene(
  canvas: HTMLCanvasElement,
  opts: {
    still: boolean;
    palette: LaptopPalette;
    onFirstFrame?: () => void;
    /** How far the pointer turns the object (1: a nudge, Stations; 4: about 14 degrees, the hero). */
    pointerGain?: number;
    /** Where the camera comes to rest, in radians round and above the object (default: square on, a little above). */
    restAz?: number;
    restEl?: number;
    /** How far the camera stands back from the fitted framing (1: fitted; above 1: more air round the object). */
    air?: number;
  },
): LaptopScene {
  const gain = opts.pointerGain ?? 1;
  const restAz = opts.restAz ?? 0;
  const restEl = opts.restEl ?? 0.17;
  const air = opts.air ?? 1;
  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'low-power' });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.toneMapping = ACESFilmicToneMapping;
  renderer.setClearColor(0x000000, 0);

  const scene = new Scene();
  const pmrem = new PMREMGenerator(renderer);
  const room = new RoomEnvironment();
  const envTex = pmrem.fromScene(room, 0.04).texture;
  scene.environment = envTex;
  room.dispose?.();
  pmrem.dispose();

  const camera = new PerspectiveCamera(30, 1, 1, 600);

  // --- materials (colours set by applyPalette)
  const alu = new MeshPhysicalMaterial({ metalness: 1, roughness: 0.34, clearcoat: 0.3, clearcoatRoughness: 0.4 });
  const wellMat = new MeshPhysicalMaterial({ metalness: 1, roughness: 0.55 });
  const aluDark = new MeshPhysicalMaterial({ color: 0x2a2d33, metalness: 0.6, roughness: 0.5 });
  const keyMat = new MeshStandardMaterial({ color: 0x17181b, roughness: 0.55, metalness: 0.1 });
  const glass = new MeshPhysicalMaterial({ color: 0x050506, roughness: 0.18, metalness: 0, clearcoat: 1, envMapIntensity: 0.35 });
  const padMat = new MeshPhysicalMaterial({ metalness: 0.9, roughness: 0.22 });
  const plinthMat = new MeshStandardMaterial({ roughness: 0.95, metalness: 0 });

  // --- laptop (units: cm). Base 30.4 x 1.1 x 21.2
  const laptop = new Group();
  scene.add(laptop);
  const W = 30.4;
  const D = 21.2;
  const H = 1.1;
  const geos: { dispose(): void }[] = [];
  const geo = <T extends { dispose(): void }>(g: T) => (geos.push(g), g);

  const base = new Mesh(geo(new RoundedBoxGeometry(W, H, D, 4, 0.55)), alu);
  base.position.y = H / 2;
  laptop.add(base);
  const well = new Mesh(geo(new RoundedBoxGeometry(27.2, 0.04, 11.2, 2, 0.02)), wellMat);
  well.position.set(0, H + 0.002, -3.7);
  laptop.add(well);
  // Keys, one instanced draw: a half-height function row, five full rows, a space bar from the bottom row's middle.
  const keys = new InstancedMesh(geo(new RoundedBoxGeometry(1.58, 0.14, 1.52, 2, 0.1)), keyMat, 14 * 6);
  const m = new Matrix4();
  const q = new Quaternion();
  let k = 0;
  for (let r = 0; r < 6; r++) {
    for (let c = 0; c < 14; c++) {
      const z = r === 0 ? -8.95 : -8.55 + r * 1.8;
      if (r === 5 && c > 4 && c < 9) {
        if (c === 5) {
          m.compose(new Vector3(-12.1 + 6.5 * 1.86, H + 0.07, z), q, new Vector3(4.4, 1, 1));
          keys.setMatrixAt(k++, m);
        }
        continue;
      }
      m.compose(new Vector3(-12.1 + c * 1.86, H + 0.07, z), q, new Vector3(1, 1, r === 0 ? 0.5 : 1));
      keys.setMatrixAt(k++, m);
    }
  }
  keys.count = k;
  laptop.add(keys);
  const pad = new Mesh(geo(new RoundedBoxGeometry(12.5, 0.03, 7.6, 2, 0.4)), padMat);
  pad.position.set(0, H + 0.01, 5.6);
  laptop.add(pad);
  // The lid, built standing up from its hinge edge, the screen facing +Z.
  const hinge = new Group();
  hinge.position.set(0, H, -D / 2 + 0.3);
  laptop.add(hinge);
  const lid = new Mesh(geo(new RoundedBoxGeometry(W, 20.6, 0.5, 4, 0.24)), alu);
  lid.position.set(0, 10.3, -0.25);
  hinge.add(lid);
  const bezel = new Mesh(geo(new PlaneGeometry(W - 0.7, 20.0)), glass);
  bezel.position.set(0, 10.3, 0.012);
  hinge.add(bezel);
  const screenCanvas = document.createElement('canvas');
  screenCanvas.width = SCREEN_W;
  screenCanvas.height = SCREEN_H;
  const screenTex = new CanvasTexture(screenCanvas);
  screenTex.colorSpace = SRGBColorSpace;
  screenTex.anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  const displayMat = new MeshBasicMaterial({ map: screenTex, toneMapped: false });
  const display = new Mesh(geo(new PlaneGeometry(28.6, 18.6)), displayMat);
  display.position.set(0, 10.55, 0.02);
  hinge.add(display);
  const hingeBar = new Mesh(geo(new CylinderGeometry(0.45, 0.45, 22, 24)), aluDark);
  hingeBar.rotation.z = Math.PI / 2;
  hingeBar.position.set(0, H - 0.1, -D / 2 + 0.35);
  laptop.add(hingeBar);

  // --- the plinth: one soft block the laptop rests on
  // A block a little larger than the laptop, so the object reads as staged on it, not as a floor.
  const plinth = new Mesh(geo(new RoundedBoxGeometry(39, 60, 28, 4, 1.2)), plinthMat);
  plinth.position.set(0, -30, 0.5);
  scene.add(plinth);
  // A baked contact shadow: a radial gradient on a plane just above the plinth's top.
  const sc = document.createElement('canvas');
  sc.width = sc.height = 256;
  const sg = sc.getContext('2d')!;
  const grd = sg.createRadialGradient(128, 128, 10, 128, 128, 128);
  grd.addColorStop(0, 'rgba(0,0,0,0.55)');
  grd.addColorStop(1, 'rgba(0,0,0,0)');
  sg.fillStyle = grd;
  sg.fillRect(0, 0, 256, 256);
  const shadowTex = new CanvasTexture(sc);
  const shadowMat = new MeshBasicMaterial({ map: shadowTex, transparent: true, depthWrite: false });
  const shadow = new Mesh(geo(new PlaneGeometry(38, 27)), shadowMat);
  shadow.rotation.x = -Math.PI / 2;
  shadow.position.y = 0.02;
  scene.add(shadow);

  const key = new DirectionalLight(0xffffff, 1.8);
  key.position.set(-30, 60, 40);
  scene.add(key);
  const hemi = new HemisphereLight(0xffffff, 0x8890a0, 0.5);
  scene.add(hemi);

  // --- state
  let palette = opts.palette;
  let screen: ScreenStation | null = null;
  let image: CanvasImageSource | null = null;
  let opening: { from: number; to: number; t0: number; ms: number; delay: number } | null = null;
  let progress = opts.still ? 1 : 0;
  let station = 0;
  let px = 0;
  let py = 0;
  let visible = true;
  let queued = false;
  let raf = 0;
  let disposed = false;
  let first = true;
  let frameMs = 0;

  function applyPalette() {
    const dark = palette.dark;
    renderer.toneMappingExposure = dark ? 0.9 : 1.05;
    alu.color.set(dark ? 0x8b9099 : 0xc7cbd1);
    wellMat.color.copy(alu.color).multiplyScalar(0.82);
    padMat.color.set(dark ? 0x7d828a : 0xb8bcc3);
    plinthMat.color.set(new Color(dark ? palette.subtle : palette.surface));
    shadowMat.opacity = dark ? 0.9 : 0.7;
    key.intensity = dark ? 1.2 : 1.8;
    hemi.intensity = dark ? 0.25 : 0.5;
  }

  /** The picture, cover-fit to the panel, under a faint top-to-bottom sheen so it reads as lit glass. */
  function drawImage(g: CanvasRenderingContext2D, img: CanvasImageSource) {
    const iw = (img as { width: number }).width || SCREEN_W;
    const ih = (img as { height: number }).height || SCREEN_H;
    const scale = Math.max(SCREEN_W / iw, SCREEN_H / ih);
    const w = iw * scale;
    const h = ih * scale;
    g.fillStyle = palette.subtle;
    g.fillRect(0, 0, SCREEN_W, SCREEN_H);
    g.drawImage(img, (SCREEN_W - w) / 2, (SCREEN_H - h) / 2, w, h);
    const sheen = g.createLinearGradient(0, 0, SCREEN_W * 0.6, SCREEN_H);
    sheen.addColorStop(0, 'rgba(255,255,255,0.10)');
    sheen.addColorStop(0.45, 'rgba(255,255,255,0)');
    g.fillStyle = sheen;
    g.fillRect(0, 0, SCREEN_W, SCREEN_H);
    screenTex.needsUpdate = true;
  }

  function drawScreen() {
    const g = screenCanvas.getContext('2d');
    if (g && image) {
      drawImage(g, image);
      return;
    }
    if (!g || !screen) return;
    const p = palette;
    const rtl = p.rtl;
    const X = (x: number) => (rtl ? SCREEN_W - x : x);
    g.save();
    g.direction = rtl ? 'rtl' : 'ltr';
    g.textAlign = 'start';
    g.textBaseline = 'alphabetic';
    g.fillStyle = p.surface;
    g.fillRect(0, 0, SCREEN_W, SCREEN_H);

    // The bar: the studio's disc and name, the station's place in mono at the far end.
    g.fillStyle = p.text;
    g.beginPath();
    g.arc(X(52), 44, 14, 0, Math.PI * 2);
    g.fill();
    g.font = `600 22px ${p.font}`;
    g.fillText(screen.brand, X(78), 52);
    g.font = `500 18px ${p.mono}`;
    g.fillStyle = p.muted;
    g.textAlign = 'end';
    g.fillText(`${String(screen.index + 1).padStart(2, '0')} / ${String(screen.total).padStart(2, '0')}`, X(SCREEN_W - 40), 51);
    g.textAlign = 'start';
    g.fillStyle = p.border;
    g.fillRect(0, 86, SCREEN_W, 2);

    // An orbit at the far end: a ring, an inner ring and a satellite in the accent, its place set by the station.
    const cx = X(SCREEN_W - 210);
    const cy = 360;
    g.strokeStyle = p.border;
    g.lineWidth = 3;
    g.beginPath();
    g.arc(cx, cy, 150, 0, Math.PI * 2);
    g.stroke();
    g.beginPath();
    g.arc(cx, cy, 92, 0, Math.PI * 2);
    g.stroke();
    g.fillStyle = p.subtle;
    g.beginPath();
    g.arc(cx, cy, 54, 0, Math.PI * 2);
    g.fill();
    const a = -Math.PI / 2 + (screen.index / screen.total) * Math.PI * 2 + 0.5;
    g.fillStyle = p.accent;
    g.beginPath();
    g.arc(cx + Math.cos(a) * 150 * (rtl ? -1 : 1), cy + Math.sin(a) * 150, 13, 0, Math.PI * 2);
    g.fill();

    // The words.
    const left = 64;
    const measure = 560;
    g.fillStyle = p.accent;
    g.beginPath();
    g.arc(X(left + 6), 150, 6, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = p.muted;
    g.font = `500 20px ${p.mono}`;
    g.fillText(screen.kicker, X(left + 24), 157);
    g.fillStyle = p.text;
    g.font = `650 60px ${p.font}`;
    const titleLines = wrap(g, screen.title, measure, 2);
    let y = 232;
    for (const line of titleLines) {
      g.fillText(line, X(left), y);
      y += 64;
    }
    g.fillStyle = p.muted;
    g.font = `400 25px ${p.font}`;
    y += 2;
    for (const line of wrap(g, screen.body, measure, 3)) {
      g.fillText(line, X(left), y);
      y += 36;
    }

    // Rows: real names where the station has them, quiet bars where it does not.
    y += 14;
    const rows = screen.rows.length > 0 ? screen.rows.slice(0, 3) : ['', '', ''];
    for (let i = 0; i < rows.length && y < SCREEN_H - 130; i++) {
      g.fillStyle = p.subtle;
      roundRect(g, rtl ? SCREEN_W - left - measure : left, y, measure, 40, 10);
      g.fill();
      if (rows[i]) {
        g.fillStyle = p.text;
        g.font = `500 21px ${p.font}`;
        g.fillText(clip(g, rows[i], measure - 40), X(left + 20), y + 27);
      } else {
        g.fillStyle = p.border;
        roundRect(g, rtl ? SCREEN_W - left - 20 - (220 - i * 50) : left + 20, y + 15, 220 - i * 50, 10, 5);
        g.fill();
      }
      y += 50;
    }

    // The action, in the accent, the one filled thing on the screen.
    g.font = `600 24px ${p.font}`;
    const label = clip(g, screen.cta, 420);
    const w = g.measureText(label).width + 64;
    const by = SCREEN_H - 92;
    g.fillStyle = p.accent;
    roundRect(g, rtl ? SCREEN_W - left - w : left, by, w, 56, 28);
    g.fill();
    g.fillStyle = p.accentFg;
    g.fillText(label, X(left + 32), by + 36);
    g.restore();
    screenTex.needsUpdate = true;
  }

  function frame() {
    queued = false;
    raf = 0;
    if (disposed) return;
    const t0 = performance.now();
    if (opening) {
      // The first drawn frame starts the clock (`open`).
      if (opening.t0 < 0) opening.t0 = t0 + opening.delay;
      const k = Math.max(0, Math.min(1, (t0 - opening.t0) / opening.ms));
      progress = lerp(opening.from, opening.to, k);
      if (k >= 1) opening = null;
    }
    const open = ease(progress / OPEN_END);
    hinge.rotation.x = lerp(Math.PI / 2 - 0.02, -0.2, open);
    const dolly = ease(progress / (OPEN_END * 1.6));
    // A slow turn across the stations, so each one is seen from a slightly different place.
    const drift = (Math.min(3, Math.max(0, station)) - 1.5) * 0.07;
    const az = lerp(-0.55, restAz, dolly) + drift * dolly + px * 0.06 * gain;
    const el = lerp(0.5, restEl, dolly) + py * 0.04 * gain;
    // Fit the open laptop on its plinth (about 46 x 34 units with air) to the canvas, then stand back a little while
    // it is closed.
    const tanV = Math.tan((camera.fov * Math.PI) / 360);
    const tanH = tanV * camera.aspect;
    // A narrow canvas (a phone) frames tighter, on the laptop more than the plinth.
    const fit = camera.aspect < 1.4 ? Math.max(19 / tanH, 15 / tanV) : Math.max(23 / tanH, 17 / tanV);
    const dist = fit * air * lerp(1.22, 1, dolly);
    const target = new Vector3(0, lerp(3, 9.2, dolly), lerp(0, -2, dolly));
    camera.position.set(
      target.x + Math.sin(az) * Math.cos(el) * dist,
      target.y + Math.sin(el) * dist,
      target.z + Math.cos(az) * Math.cos(el) * dist,
    );
    camera.lookAt(target);
    renderer.render(scene, camera);
    frameMs = performance.now() - t0;
    if (first) {
      first = false;
      opts.onFirstFrame?.();
    }
    // The opening move is the one place a frame asks for the next: a bounded run that ends when the lid is open.
    if (opening) request();
  }

  function request() {
    if (queued || disposed || !visible || document.hidden) return;
    queued = true;
    raf = requestAnimationFrame(frame);
  }

  const onVisibility = () => request();
  document.addEventListener('visibilitychange', onVisibility);

  function resize() {
    const r = canvas.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return;
    renderer.setSize(r.width, r.height, false);
    camera.aspect = r.width / r.height;
    camera.updateProjectionMatrix();
    request();
  }

  applyPalette();
  resize();

  return {
    setProgress(p, s) {
      if (opts.still) return;
      if (p === progress && s === station) return;
      progress = p;
      station = s;
      request();
    },
    open(ms, delayMs = 0) {
      const to = OPEN_END * 1.6;
      if (opts.still || ms <= 0) {
        progress = to;
        request();
        return;
      }
      opening = { from: 0, to, t0: -1, ms, delay: delayMs };
      request();
    },
    setImage(next) {
      image = next;
      drawScreen();
      request();
    },
    setPointer(x, y) {
      if (opts.still) return;
      px = x;
      py = y;
      request();
    },
    setStation(next) {
      screen = next;
      drawScreen();
      request();
    },
    setPalette(next) {
      palette = next;
      applyPalette();
      drawScreen();
      request();
    },
    setVisible(v) {
      visible = v;
      if (v) request();
    },
    resize,
    lastFrameMs: () => frameMs,
    dispose() {
      disposed = true;
      if (raf) cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVisibility);
      for (const g of geos) g.dispose();
      for (const mat of [alu, wellMat, aluDark, keyMat, glass, padMat, plinthMat, displayMat, shadowMat]) mat.dispose();
      for (const tex of [screenTex, shadowTex, envTex] as Texture[]) tex.dispose();
      keys.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
}

function wrap(g: CanvasRenderingContext2D, text: string, width: number, max: number): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  let line = '';
  for (const word of words) {
    const next = line ? `${line} ${word}` : word;
    if (g.measureText(next).width > width && line) {
      lines.push(line);
      line = word;
      if (lines.length === max) break;
    } else line = next;
  }
  if (lines.length < max && line) lines.push(line);
  if (lines.length === max && words.join(' ') !== lines.join(' ')) lines[max - 1] = clip(g, `${lines[max - 1]}…`, width);
  return lines;
}

function clip(g: CanvasRenderingContext2D, text: string, width: number): string {
  if (g.measureText(text).width <= width) return text;
  let s = text;
  while (s.length > 1 && g.measureText(`${s}…`).width > width) s = s.slice(0, -1);
  return `${s.trimEnd()}…`;
}

function roundRect(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  g.beginPath();
  g.roundRect(x, y, w, h, r);
}
