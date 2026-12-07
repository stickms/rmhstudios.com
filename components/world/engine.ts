/**
 * The world's renderer (docs/world.md): three.js over one canvas, plus a 2D canvas over it for the lines and words,
 * loaded only when the world opens.
 *
 * The camera does not travel. The page lies on a sheet bent into a fixed side profile in front of it: flat near the
 * camera, curling up into a wall far away. Scrolling slides the page along that bend, so what has been read climbs
 * the wall and what comes next arrives from under the camera. Opening animates from the flat page, seen straight down
 * at one sheet pixel per screen pixel, to the bend, either on a clock (`open`) or in step with the reader's scrolling
 * (`take`, `scroll`: bend.ts); closing plays it backwards. One world unit is one CSS pixel.
 *
 * It is built out of sight before it is shown: `createWorld` makes the renderer and the scene's ground, and the blocks,
 * their faces' upload and the shaders follow in slices of at most `SLICE_MS` while the main thread is idle (`ready`),
 * so a page that arrives armed gains no long task.
 *
 * On the sheet: every block is a slab that grows thicker the farther up the bend it is, with walls, an outline and a
 * shadow from a key light. Headings stand up as extruded letters that turn when the pointer touches them, and the
 * page's title lies flat as extruded letters. Rulers tick off distance along the path down both edges of its ribbon,
 * and posts carry labels on leader lines. Beside the sheet: a black floor with a scrolling grid and travelling
 * pulses, wireframe solids, rolling cubes and plotted curves.
 *
 * Its frame loop runs only while the world is shown and the tab is visible: not while it is prepared out of sight,
 * and not once scrolling has brought it back flat. It stops on `dispose()` (the rAF allowlist,
 * lib/__tests__/raf-loop-allowlist.test.ts).
 */
import * as THREE from 'three';
import { clamp, lerp } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';
import { BEND_RANGE, bendOf, FADE_TO, fadeOf, inkOf, rowOf, settle, settleDelta, smooth, spring, stillFadeOf, trackOf, travel } from './bend';
import { deviceCarries, FACE_TEXTURE } from '@/lib/world/where';
import { FrameWatch, GpuWatch, holdFor, lowerRatio, pixelRatio, tallOf, UNFIT } from './budget';
import { BODY, BODY_TOUCH, faceType, fitFace, insetOf, RADIUS, type FaceType } from './face';
import { keyInWorld } from './layer';
import { firstAt, insertByRow, LAY_ABOVE, LAY_AHEAD, makePath, makeWalk, type Path, type PathPoint, type Tile, type Walk } from './path';
import { Gesture, isTap, pressCaught } from './touch';
import { Lift, LIFT_BY } from './lift';
import type { WorldBlock, WorldPage } from './page';

export interface WorldState {
  /** The page row at the middle of the window. */
  row: number;
  /** The last page row the camera can reach, in the same units as `row`; it moves on as `extend` adds to the page. */
  end: number;
}

export interface World {
  /**
   * Add the page's next blocks (ids continuing the page's) as it loads more, and move the page's end, its run-out and
   * the floor to `length`. A long page keeps at most CAP blocks: the lowest go once they are far behind the camera.
   */
  extend(blocks: WorldBlock[], length: number): void;
  /** Settles once every block is built, its face uploaded and the shaders compiled; rejects if building threw. */
  ready: Promise<void>;
  /**
   * Show the world flat at page row `view` (the row at the layer's middle) and give its bend to scroll input
   * (`scroll`): its first frame is the flat page. False, and nothing shown, while it is still being built, already
   * shown, or when the rows the bend would show from there were let go (the caller builds a new world).
   */
  take(view: number): boolean;
  /** As `take`, then open on the clock (800 ms), or under reduced motion fade in over 150 ms with no bend. */
  open(view: number, still: boolean): boolean;
  /**
   * A scroll of `delta` px from outside the canvas (the reader's first scroll, and a touch that began on the page).
   * `fine` is a trackpad or a finger, followed more tightly than a wheel's notches or a key.
   */
  scroll(delta: number, fine: boolean): void;
  /**
   * A finger moved the page `delta` px (positive down) at `ms` (the event's time stamp), in a gesture the world owns: it
   * drives the track in step and is measured for the fling (touch.ts).
   */
  drag(delta: number, ms: number): void;
  /**
   * The finger lifted at `ms`: a fling carries on from its velocity, decaying as native scrolling does. `cancelled` (a
   * touchcancel): it lets go with no fling.
   */
  release(ms: number, cancelled?: boolean): void;
  /** A new touch: a fling in flight stops at once, and a touch that caught the world moving is never a tap. */
  grab(): void;
  /**
   * Hide the world at once, with no unbending, and stop its loop (the window turned, or the GPU's context was lost):
   * the camera's page row, for the flat page to be put there. False when it was not shown.
   */
  halt(): number | false;
  /** Play the opening backwards, then call `done`. */
  leave(done: () => void): void;
  /**
   * A link was followed out of the world: fade the world out over the page that replaces it (320 ms), as the clicked
   * tile goes on lifting toward the camera, then call `done`.
   */
  depart(done: () => void): void;
  /**
   * A post opened over the world (WorldOverlay): from now on nothing the reader does reaches it (no wheel, touch, key or
   * pointer), a fling stops, a glide stops where the camera is, and the decoration holds still; once the tapped tile has
   * lifted the loop stops.
   */
  hold(): void;
  /**
   * Take the tiles whose blocks `gone` names out of the world, built or still to be built (a post deleted, or an author
   * blocked or muted, from a post open over the world). Their places on the path stay empty.
   */
  drop(gone: (b: WorldBlock) => boolean): void;
  /** The post over the world closed: input reaches the world again, and the lifted tile settles back (lift.ts). */
  unhold(): void;
  dispose(): void;
}

export interface WorldOptions {
  canvas: HTMLCanvasElement;
  /** The 2D canvas over the 3D one, for rulers, labels and plots. */
  ink: HTMLCanvasElement;
  host: HTMLElement;
  page: WorldPage;
  onState: (s: WorldState) => void;
  /**
   * A slab with a link was clicked or tapped: its link, its title (a post's author) and the pointer's type (`mouse`,
   * `touch` or `pen`). Its tile is lifting.
   */
  onLink: (href: string, title: string, pointerType: string) => void;
  /**
   * The world is about to show the flat page again (scrolling up nearly undid the bend, or closing is about to fade
   * it out): put the flat page at the camera's page row `row` now, while the world still covers it. From here to the
   * end the camera holds that row.
   */
  onNearFlat?: (row: number) => void;
  /** Scrolling up brought the world back to flat at page row `row`: it is hidden (fully transparent) and its loop has stopped. */
  onFlat?: (row: number) => void;
  /** The seed the path wanders by (path.ts): a fresh one per visit, so no two match; fixed in tests. */
  seed?: number;
  /**
   * The canvas's WebGL 2 context, made beforehand (`worldContext`) in a task of its own, so making the renderer is not
   * one long task with it. Made here when not given.
   */
  context?: WebGL2RenderingContext;
  /** The renderer, made beforehand (`worldRenderer`) in a task of its own; made here when not given. */
  renderer?: THREE.WebGLRenderer;
  /** The page's colours and the layer's size, read beforehand (`measureWorld`) in a task of its own; read here when not given. */
  look?: WorldLook;
  /**
   * The GPU's context was lost (a backgrounded phone, a GPU reset): the world is hidden at once, and the flat page
   * should be put at the camera's page row `row` (-1 if it was not shown). Nothing is drawn until `onRestored`.
   */
  onLost?: (row: number) => void;
  /** The context came back: the world can be built again. */
  onRestored?: () => void;
  /**
   * Called at the start of every frame while the world is shown, before anything is drawn: the overlay settles the
   * flat page under the layer there (its windowed lists laid out whole), before the browser paints it. True while it is
   * still waiting to: the loop does not stop at rest until it is done.
   */
  onFrame?: () => boolean;
  /**
   * Where the page's column starts now, in px from the layer's start edge (its left): read at each showing and each
   * resize, so the first frame and the hand-back still lie over the column after the window was resized (`shift`).
   * The build's own measure when not given.
   */
  columnLeft?: () => number;
  /**
   * The shell's sidebar beside the layer: it hovers over the world's floor as the page bends (world.css). Each gets
   * `--world-hover`, 0 flat to 1 at the full bend, and none at all once the world is flat again.
   */
  beside?: readonly HTMLElement[];
}

/** The largest side a face's texture is drawn at: a GPU whose textures are smaller cannot carry the world (`deviceCarries`). */
const faceSide = FACE_TEXTURE;

// The bend and the camera. Strip length, the reference camera the far end turns to face, the exponential ramp that
// keeps most of the strip flat, the camera's resting pitch and field of view, the opening's length, when slabs start
// to rise, and how much the curled part darkens.
const BELOW = 4;
const REF_HEIGHT = 1.015;
const REF_BACK = -1;
const SHARPNESS = 6.54;
// The resting camera looks down at PITCH_WIDE through a long FOV_BENT lens from BENT_BACK times as far back as a
// 45-degree lens would rest (owner, 2026-12-06: the near tiles' text sheared like italics on a desktop). A shallow,
// wide camera made the posts' sides lean in toward the horizon, up to 23 degrees on a tile in view; this one keeps every
// tile in view within about 8 degrees of upright, and the post being read level and upright at its middle.
const PITCH_WIDE = THREE.MathUtils.degToRad(-45);
const FOV_FLAT = 50;
const FOV_BENT = 16;
/** The tangent of half a lens of `fov` degrees. */
const halfTan = (fov: number) => Math.tan(THREE.MathUtils.degToRad(fov / 2));
/** The camera's near plane, as a share of its distance from where it aims. */
const NEAR_PLANE = 0.1;
const BENT_BACK = halfTan(45) / halfTan(FOV_BENT);
const DURATION = 0.8;
const RISE_AT = 0.35;
const SHADE = 0.215;
const DARK = 0.73;
const SEGMENTS = 64;
// Readability (owner, 2026-12-06: "ensure pure readability"): the resting camera comes in to NEAR of the distance at
// which the reference camera's central ray meets the bend, so the posts being read are larger; and the faces' type is
// sized from the reading scale at READ_AT of the window's height (face.ts `faceType`), so body text there renders the
// flat page's body size. READ_AT is as high as it goes while a 150px post still shows two body lines (docs/world.md
// "Readable first"): higher makes the type larger and the posts shorter.
const NEAR_WIDE = 0.85;
// A tall, narrow window (a phone held upright; owner, 2026-12-06: "ensure the 3d works fully on mobile"): the column
// is the window's full width, so the camera looks down more steeply (PITCH_TALL) from a little farther back (NEAR_TALL).
// The posts being read are less foreshortened, so a face holds more of a post at the same size on screen, and the
// nearest post stays inside the window's width. Eased in by the layer's aspect, from square (1) to 1.8 tall
// (budget.ts `tallOf`): a phone upright is all tall, a tablet upright a quarter, anything wider none. Measured in a
// harness at 390 by 844: the reading scale goes from 0.56 to 0.75 down the page and 0.87 to 0.88 across it.
const PITCH_TALL = THREE.MathUtils.degToRad(-50);
const NEAR_TALL = 1.15;
// Off the straight start a tall window's camera comes in to WANDER_TALL of the wide one's wandering distance, so its
// posts read as large as on the straight start there (measured at 412 by 915: a 17.4px body on screen, from 14.2).
const WANDER_TALL = 0.83;
const READ_AT = 0.66;
// Off the straight start (docs/world.md "The path wanders"): the camera looks down at WANDER_PITCH, from WANDER_NEAR of
// its resting distance through a WANDER_FOV lens, so the sheet still recedes in depth, the slabs show their walls and
// shadows, and two posts side by side fit the window. The post being read keeps its text upright and level whichever
// way the path heads (`applyCamera`), a little larger than the flat page's type (measured in a harness: 1.04 times).
// Its reading place moves READ_SIDE of the window's width toward the side posts arrive from as the path heads across
// the page, so more of the window shows the posts already read, smaller as they recede. It tilts there over TILT_SPAN
// windows of arc before the path's heading starts to change, and back over the same once it heads down the page again.
const WANDER_PITCH = THREE.MathUtils.degToRad(-68);
const WANDER_NEAR = 1.07;
const WANDER_FOV = 55;
// On a window 1.1 times as wide as tall or taller, the wandering lens's reach along the window's longer side, as a share
// of a square window's (`createWorld`).
const LONG_LENS = 0.6;
// The loop stops once the world has been at rest REST_S (owner, 2026-12-06), the decoration's motion easing to a stop
// over that second and back in over DECOR_WAKE_S when it wakes. False: the loop runs, and the decoration moves, for as
// long as the world is shown.
const REST_STOPS = true;
const REST_S = 1;
const DECOR_WAKE_S = 0.5;
const READ_SIDE = 0.1;
const TILT_SPAN = 1;
// The key light: azimuth -41deg, elevation 35deg. A shadow falls this far across and down the page per pixel of height.
const LIGHT_AZ = THREE.MathUtils.degToRad(-41);
const LIGHT_EL = THREE.MathUtils.degToRad(35);
const SHADOW_X = (Math.sin(LIGHT_AZ) * Math.cos(LIGHT_EL)) / Math.sin(LIGHT_EL);
const SHADOW_ROW = (Math.cos(LIGHT_AZ) * Math.cos(LIGHT_EL)) / Math.sin(LIGHT_EL);
/** The bend's spring for a trackpad or finger, and for a wheel's notches or a key (bend.ts `spring`). */
const SPRING_FINE = 70;
const SPRING_COARSE = 30;
/** Reduced motion: the world fades in and out over this long, with no bend. */
const STILL_FADE = 0.15;
/** Following a link: the clicked tile lifts toward the camera (lift.ts), and the world fades out over the next page in DEPART_FOR s. */
const DEPART_FOR = 0.32;

const easeInOutCubic = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
const easeOutCubic = (x: number) => 1 - (1 - x) ** 3;
const easeOutQuart = (x: number) => 1 - (1 - x) ** 4;
const ramp = (u: number) => Math.expm1(SHARPNESS * u) / Math.expm1(SHARPNESS);

/** A CSS colour (any syntax the browser knows, oklch included) as a three.js colour, through a 1px canvas. */
function cssColor(css: string): THREE.Color {
  const c = document.createElement('canvas');
  c.width = c.height = 1;
  const g = c.getContext('2d')!;
  g.fillStyle = css;
  g.fillRect(0, 0, 1, 1);
  const [r, gr, b] = g.getImageData(0, 0, 1, 1).data;
  return new THREE.Color().setRGB(r / 255, gr / 255, b / 255, THREE.SRGBColorSpace);
}

/** A three.js colour (linear) as a CSS colour (sRGB), for the canvases. */
const rgba = (c: THREE.Color, a = 1) => {
  const o = { r: 0, g: 0, b: 0 };
  c.getRGB(o, THREE.SRGBColorSpace);
  return `rgba(${Math.round(o.r * 255)},${Math.round(o.g * 255)},${Math.round(o.b * 255)},${a})`;
};

/** `a` mixed toward `b` by `f`, in sRGB, as CSS `color-mix(in srgb, …)` mixes. */
function mixSrgb(a: THREE.Color, b: THREE.Color, f: number): THREE.Color {
  const x = { r: 0, g: 0, b: 0 };
  const y = { r: 0, g: 0, b: 0 };
  a.getRGB(x, THREE.SRGBColorSpace);
  b.getRGB(y, THREE.SRGBColorSpace);
  return new THREE.Color().setRGB(lerp(x.r, y.r, f), lerp(x.g, y.g, f), lerp(x.b, y.b, f), THREE.SRGBColorSpace);
}

/** A colour's relative luminance (WCAG), for which way a theme runs: dark ink on a light ground, or light on dark. */
function luminance(c: THREE.Color): number {
  return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
}

/**
 * The world's colours, all from the reader's theme (`--site-*`), so Day, Night and the bought themes each keep their
 * own. The type is the theme's ink and muted ink. A tile's face is its surface and the sheet its ground, with a visible
 * step between them in every theme, since a surface is often the ground or close to it: in a light theme the sheet
 * steps 5% toward the ink (Day: a #fff face on a sheet a shade under #fafafa), in a dark one the face steps 7% toward
 * it (Night: a face lighter than the ground). The floor is the ground 14% toward the ink, so the sheet's edge reads on
 * it. The type is set in the site's own faces (`--site-font-body`, `--site-font-reading`, `--site-font-mono`). Read
 * at opening and again when the root's attributes change (`retheme`); `key` tells whether anything did.
 */
function themeOf(host: HTMLElement) {
  const cs = getComputedStyle(host);
  const v = (name: string) => cs.getPropertyValue(name).trim();
  const paper = cssColor(v('--site-bg') || cs.backgroundColor);
  const ink = cssColor(v('--site-text') || cs.color);
  const surface = v('--site-surface') ? cssColor(v('--site-surface')) : paper.clone();
  const muted = v('--site-text-muted') ? cssColor(v('--site-text-muted')) : mixSrgb(ink, paper, 0.4);
  const light = luminance(paper) > luminance(ink);
  const font = v('--site-font-body') || v('--site-font-sans') || 'sans-serif';
  return {
    paper,
    ink,
    muted,
    sheet: light ? mixSrgb(paper, ink, 0.05) : paper.clone(),
    face: light ? surface : mixSrgb(surface, ink, 0.07),
    floor: mixSrgb(paper, ink, 0.14),
    font,
    reading: v('--site-font-reading') || font,
    mono: v('--site-font-mono') || 'monospace',
    dir: (document.documentElement.dir || 'ltr') as CanvasDirection,
    key: ['--site-bg', '--site-text', '--site-surface', '--site-text-muted', '--site-font-body', '--site-font-reading', '--site-font-mono']
      .map(v)
      .join('|'),
  };
}
type Theme = ReturnType<typeof themeOf>;

function wrapLines(g: CanvasRenderingContext2D, text: string, maxW: number, maxLines: number): string[] {
  const out: string[] = [];
  let line = '';
  for (const w of text.split(' ')) {
    const next = line ? `${line} ${w}` : w;
    if (g.measureText(next).width > maxW && line) {
      out.push(line);
      line = w;
      if (out.length >= maxLines) return out;
    } else {
      line = next;
    }
  }
  if (line && out.length < maxLines) out.push(line);
  return out;
}

/** `text` cut to `maxW`, with an ellipsis when it had to be cut. */
function fitLine(g: CanvasRenderingContext2D, text: string, maxW: number): string {
  if (g.measureText(text).width <= maxW) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (g.measureText(`${text.slice(0, mid).trimEnd()}…`).width <= maxW) lo = mid;
    else hi = mid - 1;
  }
  return `${text.slice(0, lo).trimEnd()}…`;
}

/** Wrapped to `maxLines`, the last line ending in an ellipsis when the text ran on past it. */
function wrapFit(g: CanvasRenderingContext2D, text: string, maxW: number, maxLines: number): string[] {
  if (maxLines < 1 || !text) return [];
  const lines = wrapLines(g, text, maxW, maxLines);
  const shown = lines.join(' ').length;
  const last = lines.length - 1;
  if (last >= 0 && shown < text.trim().length) lines[last] = fitLine(g, `${lines[last]}…`, maxW);
  return lines.map((l) => fitLine(g, l, maxW));
}

/**
 * A string's own direction, from its first strong character (a letter): right to left for Hebrew, Arabic and the
 * scripts beside them, left to right for any other letter, and the page's direction when it has none. Each string on a
 * face is drawn in its own direction, so Latin text in an RTL page keeps its ellipsis at its end, and an Arabic name
 * in an LTR page reads right to left.
 */
export function dirOf(text: string, fallback: CanvasDirection): CanvasDirection {
  const first = text.match(/\p{L}/u)?.[0];
  if (!first) return fallback;
  return /[֐-ࣿיִ-﷿ﹰ-﻿]/.test(first) ? 'rtl' : 'ltr';
}

/**
 * A block's face, `fw` by `fh` page pixels (the block less its inset), laid out by `fitFace` (face.ts) and drawn in
 * the theme's ink on clear: the face's own colour is the material's (`faceMaterial`), so the text and pictures can
 * come in after the tiles as the world takes over from the page. a post as the page sets one, the author line (the avatar, the name in bold, the
 * handle and time muted), then the body at the type's size, clamped with an ellipsis, and the post's own photo under
 * it in its shape; a row as a picture and a line; a picture block as its picture. The layout's sides follow the page's
 * direction; each string is drawn in its own (`dirOf`). `paint` draws it again, with the pictures that have come,
 * after a theme change.
 */
function blockTexture(b: WorldBlock, fw: number, fh: number, t: Theme, readType: FaceType, anisotropy: number, redrawn: (tex: THREE.Texture) => void) {
  const scale = Math.min(2.5, faceSide / fw, faceSide / fh);
  const cw = Math.max(32, Math.round(fw * scale));
  const ch = Math.max(16, Math.round(fh * scale));
  const c = document.createElement('canvas');
  c.width = cw;
  c.height = ch;
  const g = c.getContext('2d')!;
  const tex = new THREE.CanvasTexture(c);
  // Premultiplied and in sRGB as drawn: `faceMaterial` lays it on the face's colour as the canvas itself would.
  tex.colorSpace = THREE.NoColorSpace;
  tex.premultiplyAlpha = true;
  tex.anisotropy = anisotropy;
  const rtl = t.dir === 'rtl';
  const fitted = fitFace(b, fw, fh, readType);
  const lay = fitted.layout;
  const type = fitted.type;
  const loaded: { image?: HTMLImageElement; avatar?: HTMLImageElement } = {};
  // From the start edge: mirrored in RTL.
  const sx = (x: number, w = 0) => (rtl ? fw - x - w : x);
  /** A picture into a box: covering it (cropped), or inside it in its own shape, from the box's start and top. */
  const picture = (img: HTMLImageElement | undefined, x: number, y: number, w: number, h: number, how: 'cover' | 'contain' | 'round') => {
    if (!img || !(img.naturalWidth > 0 && img.naturalHeight > 0)) {
      // Not here yet: the box it will fill, a step toward the ink, so the face does not move when it comes.
      g.fillStyle = rgba(t.ink, 0.06);
      g.beginPath();
      if (how === 'round') g.arc(x + w / 2, y + h / 2, w / 2, 0, Math.PI * 2);
      else g.roundRect(x, y, w, h, Math.min(8, w / 6));
      g.fill();
      return;
    }
    const iw = img.naturalWidth;
    const ih = img.naturalHeight;
    g.save();
    g.beginPath();
    if (how === 'contain') {
      const k = Math.min(w / iw, h / ih);
      const dw = iw * k;
      const dh = ih * k;
      const dx = rtl ? x + w - dw : x;
      g.roundRect(dx, y, dw, dh, Math.min(8, dw / 6, dh / 6));
      g.clip();
      g.drawImage(img, dx, y, dw, dh);
    } else {
      if (how === 'round') g.arc(x + w / 2, y + h / 2, w / 2, 0, Math.PI * 2);
      else g.rect(x, y, w, h);
      g.clip();
      const k = Math.max(w / iw, h / ih);
      const sw = w / k;
      const sh = h / k;
      g.drawImage(img, (iw - sw) / 2, (ih - sh) / 2, sw, sh, x, y, w, h);
    }
    g.restore();
  };
  const say = (text: string, x: number, y: number) => {
    g.direction = dirOf(text, t.dir);
    g.fillText(text, x, y);
  };
  const draw = () => {
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, cw, ch);
    g.setTransform(scale, 0, 0, scale, 0, 0);
    if (lay.mode === 'fill') {
      picture(loaded.image ?? loaded.avatar, 0, 0, fw, fh, 'cover');
      tex.needsUpdate = true;
      return;
    }
    const pic = lay.picture;
    if (pic) {
      const img = pic.src === 'avatar' ? loaded.avatar : loaded.image;
      picture(img, sx(pic.x, pic.size), pic.y, pic.size, pic.size, pic.round ? 'round' : 'contain');
    }
    const textW = lay.textX1 - lay.textX0;
    if (textW > 24) {
      const x = rtl ? fw - lay.textX0 : lay.textX0;
      g.textAlign = rtl ? 'right' : 'left';
      g.textBaseline = 'top';
      g.fillStyle = rgba(t.ink);
      if (lay.mode === 'post') {
        // The author line: the name in bold, then the handle and time muted, as far as the line has room.
        g.font = `600 ${lay.titleSize}px ${t.font}`;
        const name = fitLine(g, b.title, textW);
        const nameW = g.measureText(name).width;
        say(name, x, lay.titleTop);
        const gap = type.body * 0.5;
        const metaW = textW - nameW - gap;
        if (b.meta && metaW > type.meta * 3) {
          g.font = `400 ${type.meta}px ${t.mono}`;
          g.fillStyle = rgba(t.muted);
          say(fitLine(g, b.meta, metaW), rtl ? x - nameW - gap : x + nameW + gap, lay.titleTop + (lay.titleSize - type.meta) * 0.6);
          g.fillStyle = rgba(t.ink);
        }
        g.font = `400 ${type.body}px ${t.reading}`;
        const lines = wrapFit(g, b.body, textW, lay.bodyRows);
        lines.forEach((l, i) => say(l, x, lay.bodyTop + i * type.line));
        if (lay.photo) {
          const top = lines.length ? lay.bodyTop + lines.length * type.line + type.body * 0.4 : lay.bodyTop;
          picture(loaded.image, sx(lay.textX0, textW), top, textW, fh - lay.pad - top, 'contain');
        }
      } else {
        // A row: the title, and the body on any lines the row has left; centred down it, as the page centres a row's
        // text on its picture.
        const size = lay.titleSize;
        g.font = `600 ${size}px ${t.font}`;
        const head = wrapFit(g, b.title, textW, b.body ? 1 : lay.titleLines);
        g.font = `400 ${size}px ${t.reading}`;
        const rest = wrapFit(g, b.body, textW, lay.titleLines - head.length);
        const lines = head.length + rest.length;
        // Centred on the line's box: a tight line puts the glyphs a little below its top.
        const y0 = Math.max(lay.pad * 0.5, (fh - lines * lay.titleLine) / 2 + (lay.titleLine - size) / 2);
        g.font = `600 ${size}px ${t.font}`;
        head.forEach((l, i) => say(l, x, y0 + i * lay.titleLine));
        g.font = `400 ${size}px ${t.reading}`;
        rest.forEach((l, i) => say(l, x, y0 + (head.length + i) * lay.titleLine));
      }
    }
    tex.needsUpdate = true;
  };
  draw();
  for (const key of ['image', 'avatar'] as const) {
    const src = b[key];
    if (!src) continue;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.decoding = 'async';
    img.onload = () => {
      loaded[key] = img;
      draw();
      redrawn(tex);
    };
    // A block trimmed (or a world closed) before its picture arrives: the late picture is not painted or uploaded.
    tex.addEventListener('dispose', () => (img.onload = null));
    img.src = src;
  }
  return { tex, paint: draw };
}

/** What every face shares: the theme's face colour in sRGB, and how much of the faces' text and pictures shows. */
interface FaceUniforms {
  uFace: { value: THREE.Vector3 };
  uInk: { value: number };
}

/**
 * A face's material: its colour with the face's texture (`blockTexture`: premultiplied, in sRGB, on clear) laid over it
 * as the canvas would composite it, `uInk` of the way. At 1 it is the face as drawn; below, the tile shows blank, so the
 * world can take over from the page with its tiles first and its text after (bend.ts `inkOf`).
 */
function faceMaterial(tex: THREE.Texture, u: FaceUniforms): THREE.MeshBasicMaterial {
  const m = new THREE.MeshBasicMaterial({ map: tex });
  m.onBeforeCompile = (shader) => {
    shader.uniforms.uFace = u.uFace;
    shader.uniforms.uInk = u.uInk;
    shader.fragmentShader =
      'uniform vec3 uFace;\nuniform float uInk;\n' +
      shader.fragmentShader.replace(
        '#include <map_fragment>',
        `vec4 faceInk = texture2D( map, vMapUv );
        diffuseColor.rgb *= sRGBTransferEOTF( vec4( uFace * ( 1.0 - faceInk.a * uInk ) + faceInk.rgb * uInk, 1.0 ) ).rgb;`,
      );
  };
  m.customProgramCacheKey = () => 'world-face';
  return m;
}

/** Text in white on clear, `h` page pixels tall, at twice the page's resolution, with each glyph's span. */
function letterCanvas(text: string, w: number, h: number, size: number, t: Theme) {
  const k = 2;
  const c = document.createElement('canvas');
  const g = c.getContext('2d')!;
  const font = `600 ${size * k}px ${t.font}`;
  g.font = font;
  const width = Math.min(w * k, Math.ceil(g.measureText(text).width) + 4 * k, faceSide);
  c.width = Math.max(4, width);
  c.height = Math.max(4, Math.min(faceSide, Math.round(h * k)));
  g.font = font;
  g.direction = t.dir;
  g.fillStyle = '#fff';
  g.textBaseline = 'middle';
  g.textAlign = t.dir === 'rtl' ? 'right' : 'left';
  g.fillText(text, t.dir === 'rtl' ? c.width : 0, c.height / 2, c.width);
  // Glyph spans, only for scripts drawn one glyph per character; anything else turns as one piece.
  const simple = t.dir !== 'rtl' && /^[ -ɏḀ-ỿ]*$/.test(text);
  const spans: [number, number][] = [];
  if (simple) {
    let x = 0;
    let upto = '';
    for (const ch of text) {
      upto += ch;
      const nx = Math.min(c.width, g.measureText(upto).width);
      if (ch.trim()) spans.push([x / k, nx / k]);
      x = nx;
    }
  } else {
    spans.push([0, c.width / k]);
  }
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return { tex, width: c.width / k, height: c.height / k, spans: spans.filter((s) => s[1] > s[0]) };
}

/**
 * A rounded rectangle from row `r0` to `r1` as rows down it, each with how far its ends come in at the corners: four
 * rows round each corner's arc and `n` pieces between, so the bend can lay it like any other strip.
 */
function roundedRows(r0: number, r1: number, radius: number, n: number): [number, number][] {
  const out: [number, number][] = [];
  const arc = radius > 0.5 ? 4 : 0;
  const push = (r: number) => {
    const d = Math.min(r - r0, r1 - r);
    out.push([r, d < radius ? radius - Math.sqrt(Math.max(0, radius * radius - (radius - d) ** 2)) : 0]);
  };
  for (let i = 0; i < arc; i++) push(r0 + (radius * i) / arc);
  const edge = arc ? radius : 0;
  for (let i = 0; i <= n; i++) push(lerp(r0 + edge, r1 - edge, i / n));
  for (let i = 1; i <= arc; i++) push(r1 - radius + (radius * i) / arc);
  return out;
}

/** The surface inside a rim of `rows` (`roundedRows`) from x0 to x1, at `lift`; its texture spans the whole rectangle. */
function rimStrip(x0: number, x1: number, rows: [number, number][], lift: number, withUv: boolean) {
  const src: number[] = [];
  const uv: number[] = [];
  const idx: number[] = [];
  const r0 = rows[0][0];
  const span = rows[rows.length - 1][0] - r0 || 1;
  rows.forEach(([r, k], i) => {
    src.push(x0 + k, r, lift, x1 - k, r, lift);
    const v = 1 - (r - r0) / span;
    uv.push(k / (x1 - x0), v, 1 - k / (x1 - x0), v);
    if (i < rows.length - 1) idx.push(i * 2, i * 2 + 2, i * 2 + 1, i * 2 + 1, i * 2 + 2, i * 2 + 3);
  });
  const geo = new THREE.BufferGeometry();
  if (withUv) geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  geo.setIndex(idx);
  return { geo, src };
}

/** A letter stack's colours: the front quad (the last four corners) in `top`, the layers behind it in `wall`. */
function paintStack(col: Float32Array, top: THREE.Color, wall: THREE.Color) {
  const n = col.length / 3;
  for (let i = 0; i < n; i++) {
    const c = i >= n - 4 ? top : wall;
    col[i * 3] = c.r;
    col[i * 3 + 1] = c.g;
    col[i * 3 + 2] = c.b;
  }
}

/** Quads stacked `depth` deep behind a face, the front quad in `top` and the rest in `wall`, as one geometry. */
function stackGeometry(x0: number, x1: number, y0: number, y1: number, u0: number, u1: number, depth: number, top: THREE.Color, wall: THREE.Color) {
  const layers = Math.max(4, Math.ceil(depth));
  const pos: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const idx: number[] = [];
  for (let i = layers; i >= 0; i--) {
    const z = (-depth * i) / layers;
    const c = i === 0 ? top : wall;
    const n = pos.length / 3;
    pos.push(x0, y0, z, x1, y0, z, x0, y1, z, x1, y1, z);
    uv.push(u0, 0, u1, 0, u0, 1, u1, 1);
    for (let k = 0; k < 4; k++) col.push(c.r, c.g, c.b);
    idx.push(n, n + 1, n + 2, n + 1, n + 3, n + 2);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  g.setIndex(idx);
  return g;
}

/** A tesseract's 16 corners and 32 edges, turned in 4D and projected to 3D each frame. */
function tesseract(size: number, mat: THREE.LineBasicMaterial) {
  const verts: number[][] = [];
  for (let i = 0; i < 16; i++) verts.push([i & 1 ? 1 : -1, i & 2 ? 1 : -1, i & 4 ? 1 : -1, i & 8 ? 1 : -1]);
  const edges: [number, number][] = [];
  for (let i = 0; i < 16; i++) for (let b = 0; b < 4; b++) if (!(i & (1 << b))) edges.push([i, i | (1 << b)]);
  const g = new THREE.BufferGeometry();
  const arr = new Float32Array(edges.length * 6);
  const attr = new THREE.BufferAttribute(arr, 3);
  g.setAttribute('position', attr);
  const line = new THREE.LineSegments(g, mat);
  const turn = (time: number) => {
    const a = time * 0.5;
    const b = time * 0.31;
    const p = verts.map(([x, y, z, w]) => {
      const x1 = x * Math.cos(a) - w * Math.sin(a);
      const w1 = x * Math.sin(a) + w * Math.cos(a);
      const z1 = z * Math.cos(b) - w1 * Math.sin(b);
      const w2 = z * Math.sin(b) + w1 * Math.cos(b);
      const k = (size * 0.5) / (2.6 - w2);
      return [x1 * k, y * k, z1 * k];
    });
    edges.forEach(([i, j], n) => arr.set([...p[i], ...p[j]], n * 6));
    attr.needsUpdate = true;
  };
  turn(0);
  return { line, turn };
}

/** The wireframe solids that stand beside the sheet, in turn: torus, icosahedron, trefoil, sphere, Möbius strip, helix, saddle, tesseract. */
function solid(kind: number, size: number, mat: THREE.LineBasicMaterial): { obj: THREE.LineSegments; turn?: (t: number) => void } {
  const r = size / 2;
  const wire = (g: THREE.BufferGeometry) => {
    const w = new THREE.WireframeGeometry(g);
    g.dispose();
    return new THREE.LineSegments(w, mat);
  };
  const lines = (pts: number[]) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
    return new THREE.LineSegments(g, mat);
  };
  switch (kind % 8) {
    case 0:
      return { obj: wire(new THREE.TorusGeometry(r * 0.7, r * 0.26, 8, 24)) };
    case 1: {
      const ico = new THREE.IcosahedronGeometry(r, 0);
      const edges = new THREE.EdgesGeometry(ico);
      ico.dispose();
      return { obj: new THREE.LineSegments(edges, mat) };
    }
    case 2:
      return { obj: wire(new THREE.TorusKnotGeometry(r * 0.55, r * 0.14, 64, 5)) };
    case 3:
      return { obj: wire(new THREE.SphereGeometry(r * 0.85, 14, 9)) };
    case 4: {
      const pts: number[] = [];
      const at = (u: number, v: number) => {
        const k = 1 + (v / 2) * Math.cos(u / 2);
        return [k * Math.cos(u) * r * 0.7, (v / 2) * Math.sin(u / 2) * r * 0.7, k * Math.sin(u) * r * 0.7];
      };
      for (let i = 0; i < 48; i++) {
        const u0 = (i / 48) * Math.PI * 2;
        const u1 = ((i + 1) / 48) * Math.PI * 2;
        for (const v of [-1, 0, 1]) pts.push(...at(u0, v), ...at(u1, v));
        pts.push(...at(u0, -1), ...at(u0, 1));
      }
      return { obj: lines(pts) };
    }
    case 5: {
      const pts: number[] = [];
      for (let i = 0; i < 180; i++) {
        const a0 = (i / 180) * Math.PI * 8;
        const a1 = ((i + 1) / 180) * Math.PI * 8;
        pts.push(Math.cos(a0) * r * 0.5, (i / 180 - 0.5) * size, Math.sin(a0) * r * 0.5);
        pts.push(Math.cos(a1) * r * 0.5, ((i + 1) / 180 - 0.5) * size, Math.sin(a1) * r * 0.5);
      }
      return { obj: lines(pts) };
    }
    case 6: {
      const pts: number[] = [];
      const n = 10;
      const y = (x: number, z: number) => (x * x - z * z) * r * 0.45;
      for (let i = 0; i <= n; i++) {
        const a = (i / n) * 2 - 1;
        for (let j = 0; j < n; j++) {
          const b0 = (j / n) * 2 - 1;
          const b1 = ((j + 1) / n) * 2 - 1;
          pts.push(a * r, y(a, b0), b0 * r, a * r, y(a, b1), b1 * r);
          pts.push(b0 * r, y(b0, a), a * r, b1 * r, y(b1, a), a * r);
        }
      }
      return { obj: lines(pts) };
    }
    default: {
      const { line, turn } = tesseract(size, mat);
      return { obj: line, turn };
    }
  }
}

/** A mesh whose vertices are page points (x, row, lift), re-laid on the bend whenever the page or the bend moves. */
interface Bent {
  obj: THREE.Mesh | THREE.Line;
  src: Float32Array;
  pos: THREE.BufferAttribute;
  col?: THREE.BufferAttribute;
  base?: Float32Array;
  r0: number;
  r1: number;
  /** Lift is in slab heights (the block's thickness there), or in pixels grown in with the opening. */
  lift: 'slab' | 'px';
  /** A shadow: moved along the light by the slab's height. */
  shadow?: boolean;
  block?: Slab;
}

interface Slab {
  b: WorldBlock;
  depth: number;
  x0: number;
  x1: number;
  /** Hinged up about its bottom edge by a click: the angle now, from, to, start time, and the row it was raised at. */
  tilt: number;
  tiltFrom: number;
  tiltTo: number;
  tiltAt: number;
  tiltRow: number;
  top?: THREE.Mesh;
}

interface Rigid {
  obj: THREE.Object3D;
  x: number;
  row: number;
  /** Height off the sheet, grown in with the opening; a function for the bobbing solids. */
  lift: number | ((time: number) => number);
  /** Extra turn of its first child about the surface's x axis, for floating buttons. */
  pitch?: number;
  /** Decoration beside the sheet, kept off the tiles. */
  beside?: boolean;
  /**
   * Laid along the path rather than the page: at arc `arc`, on side `side` (-1 left, 1 right of the way it heads), `off`
   * out past the ribbon's edge (`widthAt`). `x` and `row` are unused then.
   */
  along?: { arc: number; side: number; off: number };
  spin?: number;
  turn?: (t: number) => void;
}

interface Glyph {
  mesh: THREE.Mesh;
  hinge: THREE.Object3D;
  /** A turn about the glyph's upright axis: start time, length, how far, and whether it is a full turn or a kick. */
  t0: number;
  dur: number;
  amp: number;
  kick: boolean;
}

/** Something laid on the world that can be taken out again: its last row, disposables, scene objects and rigids. */
interface Held {
  /** Its last page row; for decoration laid along the path, its arc. */
  row: number;
  parts: { dispose(): void }[];
  objs: THREE.Object3D[];
  rigids: Rigid[];
  cube?: Cube;
}

/** What one block put in the world, and its entries in the world's lists. */
interface Built extends Held {
  b: WorldBlock;
  bents: Bent[];
  glyphs: Glyph[];
  shadows: THREE.MeshBasicMaterial[];
  slab?: Slab;
  heading?: { b: WorldBlock; row: number };
  /** Draws its face, or colours its letters, again from the theme (`retheme`). */
  paint?: () => void;
}

interface Cube {
  pivot: THREE.Object3D;
  cube: THREE.Object3D;
  cell: number;
  i: number;
  j: number;
  di: number;
  dj: number;
  t0: number;
  wait: number;
}

/** The context attributes the world's renderer asks for (three's defaults, but for antialiasing, which only a low pixel ratio gets). */
const contextAttributes = (antialias: boolean): WebGLContextAttributes => ({
  alpha: false,
  depth: true,
  stencil: false,
  antialias,
  premultipliedAlpha: true,
  preserveDrawingBuffer: false,
  powerPreference: 'high-performance',
  failIfMajorPerformanceCaveat: false,
});

/** The pixel ratio the world will start at here (budget.ts `pixelRatio`). */
const startRatio = () => pixelRatio(window.devicePixelRatio || 1, matchMedia('(pointer: coarse)').matches);

/**
 * Make the canvas's WebGL 2 context for `createWorld`, in a task of its own; throws three's own words when there is
 * none (WorldOverlay `isNoWebGL`).
 */
export function worldContext(canvas: HTMLCanvasElement): WebGL2RenderingContext {
  const gl = canvas.getContext('webgl2', contextAttributes(startRatio() < 1.5));
  if (!gl) throw new Error('Error creating WebGL context.');
  return gl;
}

/**
 * Make the world's renderer on `canvas` (with its context, if made beforehand), in a task of its own: three's setup of
 * a context is the longest single piece of building. A device whose textures are smaller than a face needs cannot carry
 * the world (lib/world/where.ts `deviceCarries`): it throws `UNFIT`, and the world steps aside quietly.
 */
export function worldRenderer(canvas: HTMLCanvasElement, context?: WebGL2RenderingContext): THREE.WebGLRenderer {
  const antialias = startRatio() < 1.5;
  const renderer = new THREE.WebGLRenderer({ canvas, context: context ?? worldContext(canvas), antialias, powerPreference: 'high-performance' });
  const maxTexture = renderer.capabilities.maxTextureSize;
  if (!deviceCarries({ webgl: true, maxTextureSize: maxTexture })) {
    renderer.dispose();
    throw new Error(UNFIT);
  }
  // Sized as `createWorld` sizes the world (the layer at opening), so its drawing buffer is made in this task too.
  renderer.setPixelRatio(startRatio());
  renderer.setSize(Math.max(320, canvas.clientWidth || window.innerWidth), Math.max(320, canvas.clientHeight || window.innerHeight), false);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  return renderer;
}

/** What the world reads from the page before it is made (`measureWorld`): its colours and the layer's size and place. */
export interface WorldLook {
  theme: Theme;
  width: number;
  height: number;
  left: number;
}

/**
 * Read the theme's colours and the layer's size and place, in a task of its own before `createWorld`: reading them
 * makes the browser bring its styles and layout up to date, which on a phone can be most of what making the world
 * costs.
 */
export function measureWorld(canvas: HTMLCanvasElement, host: HTMLElement): WorldLook {
  return {
    theme: themeOf(host),
    // The layer's box, not the canvas's: the canvas runs on past it under the shell's sidebar (world.css).
    width: Math.max(320, host.clientWidth || canvas.clientWidth || window.innerWidth),
    height: Math.max(320, host.clientHeight || canvas.clientHeight || window.innerHeight),
    left: host.getBoundingClientRect().left,
  };
}

export function createWorld({ canvas, ink, host, page, onState, onLink, onNearFlat, onFlat, onFrame, onLost, onRestored, columnLeft, context, renderer: made, look, beside = [], seed = 1 }: WorldOptions): World {
  const { theme: t, width: VW, height: H, left: layerLeft } = look ?? measureWorld(canvas, host);
  // The layer's size at opening sets the world's scale: the sheet is as wide as the layer, and every length in the bend
  // is in layer heights. A resize after that changes only the view (`fit`), in SW by SH.
  let SW = VW;
  let SH = H;
  // The canvases run on past the layer's start edge, under the shell's sidebar, to the window's edge (world.css), so
  // the floor has no seam there. The camera frames the layer, SW by SH, as before; only the picture drawn is wider: CW
  // across, the layer's view starting VX in from the canvas's left. `extL` and `extR` are how far the canvas runs past
  // the layer on each side (the sidebar's side, so one of them is 0), measured at opening and again on a resize
  // (`fit`): as the page straightens out on a close, the sheet runs on that far too (`halfOn`).
  const hostBox = host.getBoundingClientRect();
  const canvasBox = canvas.getBoundingClientRect();
  let extL = Math.max(0, Math.round(hostBox.left - canvasBox.left));
  let extR = Math.max(0, Math.round(canvasBox.right - hostBox.right));
  let VX = extL;
  let CW = VW + extL + extR;
  let L = page.length;
  const T = (1 + BELOW) * H;
  const DS = T / SEGMENTS;
  const refY = REF_HEIGHT * H;
  const refZ = REF_BACK * H;
  // The page's column is centred on world x = 0, so at rest it is in the middle of the layer whatever stands beside it
  // (the layer starts at the shell's sidebar, WorldOverlay `--world-start`, and the column need not be centred in it).
  // `shift` is the world x under the layer's middle as the page lies before opening: the camera starts over it and
  // comes to 0 as the bend opens, so the first frame still shows the column where it was on the page. The sheet is
  // `half` wide each side, enough to fill the layer at the first frame. After a resize `shift` is measured again where
  // the column is now (`columnLeft`), at each showing and each fit, so the first frame and the hand-back still lie over
  // it, and the sheet widens to fill a wider layer (it never narrows).
  let shift = VW / 2 - (page.left - layerLeft + page.width / 2);
  let half = VW / 2 + Math.abs(shift);
  // One measure for the sheet's reach after a resize: the column's place (`shift`, and `half` widened for it), and how
  // far the canvas runs on under the sidebar past the layer (`extL`, `extR`). The sheet is laid again when either moves.
  const reShift = () => {
    const left = columnLeft?.();
    if (left !== undefined && Number.isFinite(left)) shift = SW / 2 - (left + page.width / 2);
    const wider = SW / 2 + Math.abs(shift);
    const l = VX;
    const r = Math.max(0, CW - SW - VX);
    if (wider <= half && l === extL && r === extR) return;
    half = Math.max(half, wider);
    extL = l;
    extR = r;
    // The sheet is laid again for it (`relay`, the next frame).
    lastSheet = NaN;
  };
  /**
   * How far the sheet straightening out on a close runs from the column's middle on a side (-1 left, 1 right), on
   * under the sidebar, so the floor never shows there as the slab goes. Only the sheet's mesh takes it: the rulers,
   * the decor beside the path and the labels' plates keep `half`, so the bent world is laid about the column.
   */
  const halfOn = (side: number) => half + (side < 0 ? extL : extR);
  /** Page x (from the column's start edge) to world x. */
  const X = (x: number) => x - page.width / 2;

  // A touch screen (a phone, a tablet) draws at up to 2x and steps down when frames run long; it holds a tighter window
  // of posts and builds in shorter slices (budget.ts). A long page keeps memory bounded: past CAP blocks held, the
  // lowest go once they are more than BEHIND windows behind the camera, and the camera stops that far short of them.
  const coarse = matchMedia('(pointer: coarse)').matches;
  const { cap: CAP, behind: BEHIND, slice: SLICE_MS } = holdFor(coarse);
  const tall = tallOf(H / VW);
  const PITCH = lerp(PITCH_WIDE, PITCH_TALL, tall);
  const NEAR = lerp(NEAR_WIDE, NEAR_TALL, tall);
  // A window that is not square sees less along its longer side than a square one does (LONG_LENS, from 1.1:1 either
  // way): its wandering lens narrows, from farther back, so posts read the same size where they are read, and the ones
  // toward the window's edges and corners are not slanted by a wide lens. Measured, once the camera has tilted over, the
  // tiles in view other than the one read slant (an edge off level or upright) at most 7.3deg at 1024 by 768 (12.0 at
  // 55 degrees across) and 7.6 at 768 by 1024 (12.4).
  const lensLong = halfTan(WANDER_FOV) * lerp(1, LONG_LENS, smooth(1, 1.1, Math.max(VW / H, H / VW)));
  const wanderFov = THREE.MathUtils.radToDeg(2 * Math.atan(lensLong * Math.min(1, H / VW)));
  const wanderNear =
    WANDER_NEAR * lerp(1, WANDER_TALL, tall) * (halfTan(WANDER_FOV) / halfTan(wanderFov));
  let dpr = startRatio();
  const renderer = made ?? worldRenderer(canvas, context);
  if (renderer.getPixelRatio() !== dpr) renderer.setPixelRatio(dpr);
  const size = renderer.getSize(new THREE.Vector2());
  if (size.x !== CW || size.y !== H) renderer.setSize(CW, H, false);
  const aniso = Math.min(16, renderer.capabilities.getMaxAnisotropy());
  const g2 = ink.getContext('2d')!;
  ink.width = Math.round(CW * dpr);
  ink.height = Math.round(H * dpr);

  const scene = new THREE.Scene();
  const background = t.floor.clone();
  scene.background = background;
  const fog = new THREE.Fog(t.floor, 11.3 * H, 12.9 * H);
  scene.fog = fog;
  const camera = new THREE.PerspectiveCamera(FOV_FLAT, VW / H, 4, 2e5);
  // The camera frames the layer; drawn, its picture is widened onto the whole canvas: the layer's view lands where the
  // layer is, and what lies beyond its start edge fills the canvas under the sidebar. Only for drawing: picking, the 2D
  // layer and the camera's own aims stay in the layer's view.
  const wide = new THREE.Matrix4();
  const framed = new THREE.Matrix4();
  const draw = () => {
    if (CW === SW) return renderer.render(scene, camera);
    framed.copy(camera.projectionMatrix);
    // In clip space: x' = a x + b w, so the layer's -1..1 lands on its own place in the canvas's -1..1.
    wide.set(SW / CW, 0, 0, (2 * VX + SW) / CW - 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1);
    camera.projectionMatrix.premultiply(wide);
    renderer.render(scene, camera);
    camera.projectionMatrix.copy(framed);
  };
  // The idle takeover reads a frame of this canvas; without a preserved buffer it must be drawn in the same task.
  const releaseRedraw = registerCanvasRedraw(canvas, draw);

  const disposables: { dispose(): void }[] = [];
  const keep = <D extends { dispose(): void }>(d: D) => {
    disposables.push(d);
    return d;
  };

  // ---- Building out of sight --------------------------------------------------------------------------------------
  // Everything after the ground (each block's geometry and face, the decor, the faces' upload, the shaders) is a job,
  // run in slices of at most SLICE_MS while the main thread is idle, so building adds no long task. A world that is
  // shown while jobs remain (a feed's next page arriving, a face redrawn for a new theme) keeps building between frames.
  let disposed = false;
  /** Shown: from `take` or `open` until it is flat again or closed. */
  let live = false;
  let isReady = false;
  const jobs: (() => void)[] = [];
  let failed: (error: unknown) => void = () => {};
  const idle: (fn: () => void) => () => void =
    typeof requestIdleCallback === 'function'
      ? (fn) => {
          const id = requestIdleCallback(fn, { timeout: live ? 100 : 1000 });
          return () => cancelIdleCallback(id);
        }
      : (fn) => {
          const id = window.setTimeout(fn, 16);
          return () => window.clearTimeout(id);
        };
  let cancelPump: (() => void) | null = null;
  const pump = () => {
    cancelPump = null;
    if (disposed) return;
    const until = performance.now() + SLICE_MS;
    try {
      do jobs.shift()!();
      while (jobs.length && performance.now() < until);
    } catch (error) {
      jobs.length = 0;
      failed(error);
      return;
    }
    schedule();
    // What was built may be in view: the loop draws it, if it had stopped at rest.
    wake();
  };
  const schedule = () => {
    if (!cancelPump && !disposed && jobs.length) cancelPump = idle(pump);
  };
  /** A face redrawn (its picture arrived, or the theme changed): uploaded now while hidden, so showing it later costs nothing. */
  const redrawn = (tex: THREE.Texture) => {
    if (live) return wake();
    if (disposed) return;
    jobs.push(() => renderer.initTexture(tex));
    schedule();
  };

  // ---- The bend ---------------------------------------------------------------------------------------------------
  // A side profile of SEGMENTS straight pieces from the near end (strip distance 0, under the camera) to the far end
  // (T). Each piece turns `e * ramp(u)` of the way to facing the reference camera, so the strip stays flat for most of
  // its length and curls up at the end. `e` is the opening's progress: 0 is flat.
  const nodeY = new Float64Array(SEGMENTS + 1);
  const nodeZ = new Float64Array(SEGMENTS + 1);
  const seg = new Float64Array(SEGMENTS);
  const nodeA = new Float64Array(SEGMENTS + 1);
  const buildBend = (e: number) => {
    let y = 0;
    let z = 0;
    for (let h = 0; h < SEGMENTS; h++) {
      const facing = Math.PI / 2 + Math.atan2(y - refY, refZ - z);
      const a = e * ramp((h + 0.5) / SEGMENTS) * facing;
      seg[h] = a;
      y += Math.sin(a) * DS;
      z -= Math.cos(a) * DS;
      nodeY[h + 1] = y;
      nodeZ[h + 1] = z;
    }
    for (let k = 0; k <= SEGMENTS; k++) nodeA[k] = (seg[Math.max(0, k - 1)] + seg[Math.min(SEGMENTS - 1, k)]) / 2;
  };
  const at = { y: 0, z: 0, a: 0 };
  /** The bend at strip distance `s`: height, depth and angle. Before the near end it runs on flat; past the far end, along its last piece. */
  const bendAt = (s: number) => {
    if (s <= 0) {
      at.y = 0;
      at.z = -s;
      at.a = 0;
    } else if (s >= T) {
      const a = seg[SEGMENTS - 1];
      at.y = nodeY[SEGMENTS] + Math.sin(a) * (s - T);
      at.z = nodeZ[SEGMENTS] - Math.cos(a) * (s - T);
      at.a = nodeA[SEGMENTS];
    } else {
      const k = Math.min(SEGMENTS - 1, Math.floor(s / DS));
      const f = s / DS - k;
      at.y = lerp(nodeY[k], nodeY[k + 1], f);
      at.z = lerp(nodeZ[k], nodeZ[k + 1], f);
      at.a = lerp(nodeA[k], nodeA[k + 1], f);
    }
    return at;
  };
  const place = (x: number, s: number, lift: number, out: THREE.Vector3) => {
    const b = bendAt(s);
    return out.set(x, b.y + Math.cos(b.a) * lift, b.z + Math.sin(b.a) * lift);
  };

  // Where the middle of the window sits on the strip: where the resting camera's central ray meets the full bend.
  buildBend(1);
  let focusS = 2.7 * H;
  let restDist = 1.97 * H;
  for (let s = 0; s < T; s += 2) {
    const b = bendAt(s);
    const ahead = refZ - b.z;
    if (ahead <= 0 || Math.atan2(refY - b.y, ahead) > -PITCH) continue;
    focusS = s;
    restDist = Math.hypot(refY - b.y, ahead);
    break;
  }
  restDist *= NEAR * BENT_BACK;
  // How large the page reads where it is read: screen pixels per page pixel down the page at READ_AT of the window's
  // height, with the camera at rest on the full bend. Lengths in the bend scale with H, so this is the same for any
  // window; it is measured, not written down, so it follows the camera. The faces' type comes from it.
  /** How far ahead of the window's middle, in page rows, the posts being read sit (at READ_AT of its height). */
  let readAhead = 0;
  const type = (() => {
    const cam = new THREE.PerspectiveCamera(FOV_BENT, VW / H, 4, 2e5);
    const f = place(0, focusS, 0, new THREE.Vector3());
    cam.position.set(0, f.y - restDist * Math.sin(PITCH), f.z + restDist * Math.cos(PITCH));
    cam.rotation.set(PITCH, 0, 0);
    cam.updateMatrixWorld();
    const p = new THREE.Vector3();
    const y = (s: number) => ((1 - place(0, s, 0, p).project(cam).y) / 2) * H;
    let s = focusS;
    while (s > 0 && y(s) < READ_AT * H) s -= 4;
    readAhead = focusS - s;
    return faceType((y(s) - y(s + 8)) / 8, coarse ? BODY_TOUCH : BODY);
  })();
  buildBend(0);

  // ---- The path (path.ts) -----------------------------------------------------------------------------------------
  // The page's tiles are laid along a path on the flat sheet before it bends: straight down from where the world took
  // the page over, then wandering in the eight directions. A tile (blocks whose rows overlap, laid whole) is never
  // turned: it keeps the page's own upright, and only its place follows the path, spaced by its footprint in the
  // direction of travel (`makeWalk`). The camera travels along the path, `cur` its arc, one pixel of arc per pixel
  // scrolled; it looks back along the path, so posts come from the way it heads and recede the way it came. It stands
  // over the path and keeps the page's north up the screen (`applyCamera`): only the side the sheet recedes to turns.
  const band = Math.max(360, 0.75 * page.width);
  // Straight across the page (east or west) only where two posts side by side can be in view: not on a tall window,
  // nor where the column takes most of the window's width (a phone, a tablet upright). path.ts `across`.
  const across = tall < 0.5 && page.width <= 0.8 * VW;
  /** Straight for good, until the world is taken over (`show` draws the path from there). */
  let path: Path = makePath({ seed, start: Number.MAX_SAFE_INTEGER, startBand: half, band, view: H });
  let pathStart = Number.MAX_SAFE_INTEGER;
  /** Every block's rectangle, kept when the block goes, so the walk lays the same tiles again: in order of first rows. */
  const rects: Tile[] = [];
  const rectOf = (b: WorldBlock): Tile => ({ x0: X(b.x), x1: X(b.x + b.w), y0: b.y, y1: b.y + b.h });
  for (const b of page.blocks) insertByRow(rects, rectOf(b));
  let walk: Walk = makeWalk(path);
  /**
   * The walk holds the rects whose first rows are from `layFrom` to `layTo`: from a window above the take row to
   * LAY_AHEAD windows past the camera, laid on as it goes (`feed`), so taking the page over after a long read never
   * lays the whole read, nor draws its path, at once. Past `layTo` (and the path's arc there, `layArc`) nothing is
   * laid, so nothing is drawn; above `layFrom` the page is where it was, as the straight start has it.
   */
  let layFrom = -Infinity;
  let layTo = -Infinity;
  let layArc = Infinity;
  /** The bents need laying again this frame: the walk or the blocks changed (`relayBent` skips them at rest). */
  let layDirty = true;
  const feed = (to: number) => {
    if (!(to > layTo)) return;
    const batch = rects.slice(firstAt(rects, Math.max(layFrom, layTo)), firstAt(rects, to));
    layTo = to;
    if (batch.length) walk.add(batch);
    layArc = to === Infinity ? Infinity : walk.arcOf(to);
    layDirty = true;
  };
  // Every rect on the straight path, the first job out of sight (it grows with the page read), not in this task.
  jobs.push(() => feed(Infinity));

  /** The camera's arc along the path, and the page row it is at (`walk.rowAt`). */
  let cur = 0;
  let curRow = 0;
  /**
   * The camera's point and heading on the sheet (`yaw`, the path's heading averaged a little ahead); how far it has
   * tilted down toward the wandering pitch (`tilt`, 0 to 1); and the page's north (`nx`, `ns`) and its x axis (`turn`,
   * the angle from the strip's x) as the strip lays them.
   */
  const cam = { x: 0, r: 0, cos: 1, sin: 0, yaw: 0, tilt: 0, nx: 0, ns: 1, turn: 0 };
  /**
   * How much the page wanders, 0 to 1: all of it, but for a close (Back) from a winding part, where it straightens out
   * round the camera's row as the bend comes undone, so the last frame is the flat page there.
   */
  let wf = 1;
  const camAt: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
  const yawAt: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
  /**
   * The camera's yaw: the path's heading averaged over 0.4 windows either side of the posts being read (`readAhead`
   * past the window's middle), a smooth look ahead with no lag. Its tilt: full while those arcs are within TILT_SPAN
   * windows of any that do not head down the page (`calm`), eased by arc, so it is down before the yaw starts to turn.
   */
  const YAW_SPAN = 0.4;
  const follow = () => {
    path.at(cur, camAt);
    let sum = 0;
    for (let k = 0; k <= 8; k++) sum += path.at(cur + readAhead + H * YAW_SPAN * (k / 4 - 1), yawAt).heading;
    cam.yaw = sum / 9;
    cam.x = camAt.x;
    cam.r = camAt.r;
    cam.cos = Math.cos(cam.yaw);
    cam.sin = Math.sin(cam.yaw);
    const ahead = cur + readAhead;
    cam.tilt = 1 - smooth(0, TILT_SPAN * H, path.calm(ahead - YAW_SPAN * H, ahead + YAW_SPAN * H, TILT_SPAN * H));
    cam.nx = wf * cam.sin;
    cam.ns = wf * cam.cos + 1 - wf;
    cam.turn = Math.atan2(wf * cam.sin, wf * cam.cos + 1 - wf);
    curRow = walk.rowAt(cur);
  };
  const pieceAt: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
  /** A point across the camera's view and its strip distance; and where it is on the sheet's plane. */
  const onCam = { x: 0, s: 0, px: 0, pr: 0 };
  /**
   * Plane point (px, pr), which is page point (x, row) on the flat page: across the camera's view, and its strip
   * distance (points the camera has passed are farther up the bend). A close blends it toward the flat page.
   */
  const viewAt = (px: number, pr: number, x: number, row: number) => {
    const dX = px - cam.x;
    const dR = pr - cam.r;
    let xp = cam.cos * dX - cam.sin * dR;
    let rp = cam.sin * dX + cam.cos * dR;
    if (wf < 1) {
      xp = wf * xp + (1 - wf) * x;
      rp = wf * rp + (1 - wf) * (row - curRow);
    }
    onCam.x = xp;
    onCam.s = focusS - rp;
    onCam.px = px;
    onCam.pr = pr;
    return onCam;
  };
  /**
   * Page point (x, row) where the walk lays it: moved with its tile; or, between tiles and beside the sheet, on the
   * path at the row's arc, `x` across it.
   */
  const pointOf = (x: number, row: number) => {
    const t = walk.holding(row);
    if (t) return viewAt(x + t.dx, row + t.dr, x, row);
    path.at(walk.arcOf(row), pieceAt);
    return viewAt(pieceAt.x + pieceAt.tr * x, pieceAt.r - pieceAt.tx * x, x, row);
  };
  /** Page row to strip distance, on the page's middle line. */
  const sOf = (row: number) => pointOf(0, row).s;

  // ---- The floor and the sheet -------------------------------------------------------------------------------------
  // Both follow the bend. The floor is 49 windows wide and runs on 3H past both ends, so its far end is the wall at the
  // horizon; it is a step off the page's ground toward its ink, with a grid in the ink that scrolls with the page and
  // pulses running up it. The sheet is the page's own ground, `half` wide each side. Both fog into the floor's colour.
  const fogU = { uFogNear: { value: 11.3 * H }, uFogFar: { value: 12.9 * H }, uFog: { value: t.floor.clone() } };
  const surface = (xs: [number, number], sigmas: number[], lift: number, mat: THREE.ShaderMaterial) => {
    const n = sigmas.length;
    const pos = new Float32Array(n * 2 * 3);
    const sig = new Float32Array(n * 2);
    const shade = new Float32Array(n * 2);
    const idx: number[] = [];
    for (let i = 0; i < n; i++) {
      sig[i * 2] = sig[i * 2 + 1] = sigmas[i];
      if (i < n - 1) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    }
    const g = keep(new THREE.BufferGeometry());
    const pa = new THREE.BufferAttribute(pos, 3);
    const sa = new THREE.BufferAttribute(shade, 1);
    g.setAttribute('position', pa);
    g.setAttribute('aSig', new THREE.BufferAttribute(sig, 1));
    g.setAttribute('aShade', sa);
    g.setIndex(idx);
    const mesh = new THREE.Mesh(g, keep(mat));
    mesh.frustumCulled = false;
    scene.add(mesh);
    const v = new THREE.Vector3();
    const relay = (e: number) => {
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < 2; j++) {
          place(xs[j], sigmas[i], lift, v);
          pos.set([v.x, v.y, v.z], (i * 2 + j) * 3);
          shade[i * 2 + j] = 1 - SHADE * e * Math.max(0, Math.sin(at.a));
        }
      }
      pa.needsUpdate = true;
      sa.needsUpdate = true;
    };
    return { mesh, relay };
  };
  const nodes = Array.from({ length: SEGMENTS + 1 }, (_, k) => k * DS);
  const floorU = {
    ...fogU,
    uRow0: { value: 0 },
    uLeft: { value: VW / 2 },
    uYaw: { value: 0 },
    uFocus: { value: focusS },
    uMinor: { value: VW / 60 },
    uMajor: { value: VW / 6 },
    uTime: { value: 0 },
    uFade: { value: 0 },
    uLine: { value: t.ink.clone() },
    uWander: { value: 0 },
    uRes: { value: new THREE.Vector2(CW * dpr, H * dpr) },
  };
  const floor = surface(
    [-24.5 * VW, 24.5 * VW],
    [-3 * H, -1.5 * H, ...nodes, T + 1.5 * H, T + 3 * H],
    -2,
    new THREE.ShaderMaterial({
      uniforms: floorU,
      vertexShader: /* glsl */ `
        attribute float aSig;
        varying vec2 vP;
        varying float vDepth;
        void main() {
          vP = vec2(position.x, aSig);
          vec4 mv = modelViewMatrix * vec4(position, 1.0);
          vDepth = -mv.z;
          gl_Position = projectionMatrix * mv;
        }`,
      fragmentShader: /* glsl */ `
        uniform float uRow0, uLeft, uYaw, uFocus, uMinor, uMajor, uTime, uFade, uFogNear, uFogFar, uWander;
        uniform vec2 uRes;
        uniform vec3 uFog, uLine;
        varying vec2 vP;
        varying float vDepth;
        float hash(float n) { return fract(sin(n * 127.1) * 43758.5453); }
        // A line every 'cell' along c, w px wide on screen, fading where the lines crowd closer than a few pixels.
        float grid(float c, float cell, float w) {
          float px = max(fwidth(c), 1e-4);
          float d = abs(fract(c / cell + 0.5) - 0.5) * cell / px;
          return (1.0 - smoothstep(w * 0.5, w * 0.5 + 1.0, d)) * smoothstep(3.0, 9.0, cell / px);
        }
        // Pulses along half the lines 'across' marks, every 'cell', at 495px/s give or take 40%, with a 300px tail,
        // running back along 'along'.
        float pulse(float across, float along, float cell) {
          float k = floor(across / cell + 0.5);
          if (hash(k) >= 0.5) return 0.0;
          float period = uMajor * 12.0;
          float speed = 495.0 * (0.6 + 0.8 * hash(k + 3.1));
          float head = mod(uTime * speed + hash(k + 7.7) * period, period);
          float d = mod(head + along, period);
          return 0.25 * exp(-d * 3.0 / 300.0) * grid(across, cell, 1.36) * step(d, period * 0.5);
        }
        void main() {
          // The point under this fragment on the sheet: across the view and down from the camera, turned by its yaw.
          float ax = vP.x;
          float ar = uFocus - vP.y;
          float sy = sin(uYaw);
          float cy = cos(uYaw);
          float x = cy * ax + sy * ar + uLeft;
          float row = -sy * ax + cy * ar + uRow0;
          // The major lines run with the way the path heads: the page's square lattice heading along it or across it,
          // its diagonal one heading on a slant, crossing over as the heading turns. Off the straight start the grid
          // comes up from faint to plain (uWander), so the floor reads as ground.
          float slant = 4.0 * sy * sy * cy * cy;
          float b = uWander * slant;
          float c = (0.0067 + 0.006 * uWander) * max(grid(x, uMinor, 0.85), grid(row, uMinor, 0.85));
          c += (0.02 + 0.03 * uWander) * (1.0 - b) * max(grid(x, uMajor, 0.85), grid(row, uMajor, 0.85));
          c += (0.0056 + 0.045 * b) * max(grid(x + row, uMajor * 2.0, 0.85), grid(x - row, uMajor * 2.0, 0.85));
          // Pulses along the lines nearest the heading, toward where the path has been.
          float square = 1.0 - slant;
          if (square > 0.0) {
            c += square * (abs(cy) >= abs(sy) ? pulse(x, sign(cy) * row, uMajor) : pulse(row, sign(sy) * x, uMajor));
          }
          if (slant > 0.0) {
            float u = x + row;
            float v = x - row;
            c += slant * (abs(sy + cy) >= abs(sy - cy) ? pulse(v, sign(sy + cy) * u * 0.7071, uMajor * 2.0) : pulse(u, sign(sy - cy) * v * 0.7071, uMajor * 2.0));
          }
          c *= uFade * (1.0 - smoothstep(uFogNear, uFogFar, vDepth));
          vec3 col = mix(uFog, uLine, min(1.0, c));
          // A soft vignette toward the window's edges, off the straight start.
          vec2 q = gl_FragCoord.xy / uRes - 0.5;
          col *= 1.0 - 0.09 * uWander * smoothstep(0.3, 0.75, length(q * vec2(1.0, uRes.y / uRes.x) * 1.25));
          gl_FragColor = vec4(col, 1.0);
          #include <colorspace_fragment>
        }`,
      // Behind the sheet wherever they meet.
      polygonOffset: true,
      polygonOffsetFactor: 4,
      polygonOffsetUnits: 4,
    }),
  );
  const sheetU = { ...fogU, uColor: { value: t.sheet.clone() }, uAlpha: { value: 1 } };
  // The sheet is a ribbon along the path, `widthAt` each side of it (path.ts), so every stretch lies on the page's
  // ground: RIBBON_N samples along the arcs the window can show, RIBBON_M across, laid each frame the camera moves.
  const RIBBON_N = 160;
  const RIBBON_M = 9;
  const ribbon = (mat: THREE.ShaderMaterial) => {
    const pos = new Float32Array(RIBBON_N * RIBBON_M * 3);
    const shade = new Float32Array(RIBBON_N * RIBBON_M);
    const idx: number[] = [];
    for (let i = 0; i < RIBBON_N - 1; i++) {
      for (let j = 0; j < RIBBON_M - 1; j++) {
        const a = i * RIBBON_M + j;
        idx.push(a, a + 1, a + RIBBON_M, a + 1, a + RIBBON_M + 1, a + RIBBON_M);
      }
    }
    const g = keep(new THREE.BufferGeometry());
    const pa = new THREE.BufferAttribute(pos, 3);
    const sa = new THREE.BufferAttribute(shade, 1);
    g.setAttribute('position', pa);
    g.setAttribute('aShade', sa);
    g.setIndex(idx);
    const mesh = new THREE.Mesh(g, keep(mat));
    mesh.frustumCulled = false;
    scene.add(mesh);
    const q: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
    const v = new THREE.Vector3();
    const relay = (e: number) => {
      const a0 = cur - 2.2 * T;
      const step = (2.2 * T + focusS + 0.6 * H) / (RIBBON_N - 1);
      for (let i = 0; i < RIBBON_N; i++) {
        const a = a0 + i * step;
        path.at(a, q);
        const w = wf * path.widthAt(a);
        const row = walk.rowAt(a);
        for (let j = 0; j < RIBBON_M; j++) {
          const u = lerp(-w - (1 - wf) * halfOn(-1), w + (1 - wf) * halfOn(1), j / (RIBBON_M - 1));
          const k = i * RIBBON_M + j;
          const o = viewAt(q.x + q.tr * u, q.r - q.tx * u, u, row);
          // Past the strip's ends it folds onto them, as the straight sheet stopped there.
          place(o.x, clamp(o.s, -0.6 * H, T), 0, v);
          pos[k * 3] = v.x;
          pos[k * 3 + 1] = v.y;
          pos[k * 3 + 2] = v.z;
          shade[k] = 1 - SHADE * e * Math.max(0, Math.sin(at.a));
        }
      }
      pa.needsUpdate = true;
      sa.needsUpdate = true;
    };
    return { mesh, relay };
  };
  const sheet = ribbon(
    new THREE.ShaderMaterial({
      uniforms: sheetU,
      vertexShader: /* glsl */ `
        attribute float aShade;
        varying float vShade;
        varying float vDepth;
        void main() {
          vShade = aShade;
          vec4 mv = modelViewMatrix * vec4(position, 1.0);
          vDepth = -mv.z;
          gl_Position = projectionMatrix * mv;
        }`,
      fragmentShader: /* glsl */ `
        uniform vec3 uColor, uFog;
        uniform float uFogNear, uFogFar, uAlpha;
        varying float vShade;
        varying float vDepth;
        void main() {
          gl_FragColor = vec4(mix(uColor * vShade, uFog, smoothstep(uFogNear, uFogFar, vDepth)), uAlpha);
          #include <colorspace_fragment>
        }`,
      side: THREE.DoubleSide,
      // Off the straight start the sheet gives way to the floor and its grid (`uAlpha`): drawn first of the see-through
      // things, so the slabs' shadows still fall on it.
      transparent: true,
    }),
  );
  sheet.mesh.renderOrder = -1;

  // ---- Things laid on the bend -------------------------------------------------------------------------------------
  const bents: Bent[] = [];
  const addBent = (into: Built, geo: THREE.BufferGeometry, src: number[], mat: THREE.Material, opts: Omit<Bent, 'obj' | 'src' | 'pos' | 'col' | 'base'>, kind: 'mesh' | 'loop' = 'mesh') => {
    const pos = new THREE.BufferAttribute(new Float32Array(src.length), 3);
    geo.setAttribute('position', pos);
    into.parts.push(geo);
    const obj = kind === 'mesh' ? new THREE.Mesh(geo, mat) : new THREE.LineLoop(geo, mat);
    obj.frustumCulled = false;
    scene.add(obj);
    into.objs.push(obj);
    const col = geo.getAttribute('color') as THREE.BufferAttribute | undefined;
    const bent: Bent = { obj, src: Float32Array.from(src), pos, col, base: col ? Float32Array.from(col.array as Float32Array) : undefined, ...opts };
    bents.push(bent);
    into.bents.push(bent);
    layDirty = true;
    return bent;
  };
  const rng = mulberry32(page.length + page.blocks.length);

  /** A block's thickness at strip distance `s`: thicker the farther up the bend, by a depth of its own. */
  const thickness = (depth: number, s: number) => 0.005 * H * (1 + (4 * Math.max(0, s)) / H) * depth;

  const slabs: Slab[] = [];
  const glyphs: Glyph[] = [];
  const rigids: Rigid[] = [];
  const headings: { b: WorldBlock; row: number }[] = [];
  // A tile's walls carry their shade as vertex colours over the theme's surface; a small button's sides are the surface
  // at the shadow's brightness; the outline is a hairline in the ink.
  const wallMat = keep(new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide, color: t.face }));
  const sideMat = keep(new THREE.MeshBasicMaterial({ color: t.face.clone().multiplyScalar(DARK) }));
  const shadowMat = keep(new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0, depthWrite: false }));
  const outlineMat = keep(new THREE.LineBasicMaterial({ color: t.ink, transparent: true, opacity: 0.4 }));
  const letterShadows: THREE.MeshBasicMaterial[] = [];
  /** The faces' colour and how much of their text shows (`faceMaterial`), and the letters that come in with the text. */
  const faceU: FaceUniforms = { uFace: { value: new THREE.Vector3() }, uInk: { value: 1 } };
  const faceColour = () => {
    const c = t.face.getRGB({ r: 0, g: 0, b: 0 }, THREE.SRGBColorSpace);
    faceU.uFace.value.set(c.r, c.g, c.b);
  };
  faceColour();
  const letterInk: THREE.MeshBasicMaterial[] = [];
  /** Letters' material, blended so it can come in with the faces' text (`showInk`); it never changes program. */
  const inkLetters = (m: THREE.MeshBasicMaterial) => {
    m.transparent = true;
    letterInk.push(m);
    return m;
  };
  const letterTop = t.ink.clone();
  const letterWall = t.ink.clone().lerp(t.sheet, 0.37).multiplyScalar(0.85);
  /** The slabs that carry a label on a leader line, in the page's order. */
  const labelled: Slab[] = [];
  /** Every block in the world, in the order it was added, with what it made. */
  const built: Built[] = [];
  const holdSlab = (into: Built, slab: Slab) => {
    slabs.push(slab);
    into.slab = slab;
    if (slab.b.w >= 180 && slab.b.title.length > 2 && slab.depth > 0) labelled.push(slab);
  };

  const quadStrip = (x0: number, x1: number, r0: number, r1: number, lift: number, n: number, withUv: boolean) => {
    const src: number[] = [];
    const uv: number[] = [];
    const idx: number[] = [];
    for (let i = 0; i <= n; i++) {
      const r = lerp(r0, r1, i / n);
      src.push(x0, r, lift, x1, r, lift);
      uv.push(0, 1 - i / n, 1, 1 - i / n);
      if (i < n) idx.push(i * 2, i * 2 + 2, i * 2 + 1, i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    const geo = new THREE.BufferGeometry();
    if (withUv) geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    geo.setIndex(idx);
    return { geo, src };
  };

  /** Builds a block's slab, letters and label, adds them to the world, and returns what it made so it can go again. */
  const addBlock = (b: WorldBlock): Built => {
    const into: Built = { b, row: b.y + b.h, parts: [], objs: [], bents: [], rigids: [], glyphs: [], shadows: [] };
    const own = <D extends { dispose(): void }>(d: D) => {
      into.parts.push(d);
      return d;
    };
    const x0 = X(b.x);
    const x1 = X(b.x + b.w);
    const r0 = b.y;
    const r1 = b.y + b.h;

    if (b.kind === 'heading' && b.level === 1) {
      // The page's title lies flat, its letters extruded up off the sheet.
      const size = b.fontSize ?? 40;
      const { tex, width } = letterCanvas(b.title, b.w, b.h, size, t);
      own(tex);
      const depth = (34 * Math.min(size * 1.2, b.h)) / 120;
      const layers = Math.max(6, Math.ceil(depth / 1.2));
      const src: number[] = [];
      const uv: number[] = [];
      const col: number[] = [];
      const idx: number[] = [];
      const lx1 = x0 + width;
      for (let i = 0; i <= layers; i++) {
        const lift = (depth * i) / layers;
        const c = i === layers ? letterTop : letterWall;
        const base = src.length / 3;
        src.push(x0, r0, lift, lx1, r0, lift, x0, r1, lift, lx1, r1, lift);
        uv.push(0, 1, 1, 1, 0, 0, 1, 0);
        for (let k = 0; k < 4; k++) col.push(c.r, c.g, c.b);
        idx.push(base, base + 2, base + 1, base + 1, base + 2, base + 3);
      }
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
      geo.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
      geo.setIndex(idx);
      const title = addBent(into, geo, src, own(inkLetters(new THREE.MeshBasicMaterial({ map: tex, vertexColors: true, alphaTest: 0.5 }))), { r0, r1, lift: 'px' });
      into.paint = () => paintStack(title.base!, letterTop, letterWall);
      const sh = quadStrip(x0 - depth * SHADOW_X, lx1 - depth * SHADOW_X, r0 + depth * SHADOW_ROW, r1 + depth * SHADOW_ROW, 0.3, 1, true);
      const flatShadow = own(new THREE.MeshBasicMaterial({ map: tex, color: 0x000000, transparent: true, opacity: 0, depthWrite: false }));
      letterShadows.push(flatShadow);
      into.shadows.push(flatShadow);
      addBent(into, sh.geo, sh.src, flatShadow, { r0, r1, lift: 'px' });
      into.heading = { b, row: r0 };
      headings.push(into.heading);
      return into;
    }

    if (b.kind === 'heading') {
      // A heading stands up on its lowest line as extruded letters, 60px off the sheet, each glyph on its own hinge.
      const size = b.fontSize ?? 28;
      const { tex, width, height, spans } = letterCanvas(b.title, b.w, b.h, size, t);
      own(tex);
      const depth = (34 * 0.7 * size) / 120;
      const mat = own(inkLetters(new THREE.MeshBasicMaterial({ map: tex, vertexColors: true, alphaTest: 0.5, side: THREE.DoubleSide })));
      const shMat = own(new THREE.MeshBasicMaterial({ map: tex, color: 0x000000, transparent: true, opacity: 0, depthWrite: false }));
      letterShadows.push(shMat);
      into.shadows.push(shMat);
      const stacks: THREE.BufferGeometry[] = [];
      into.paint = () => {
        for (const geo of stacks) {
          const col = geo.getAttribute('color') as THREE.BufferAttribute;
          paintStack(col.array as Float32Array, letterTop, letterWall);
          col.needsUpdate = true;
        }
      };
      for (const [g0, g1] of spans) {
        const gw = g1 - g0;
        const geo = own(stackGeometry(-gw / 2, gw / 2, 0, height, g0 / width, g1 / width, depth, letterTop, letterWall));
        stacks.push(geo);
        const mesh = new THREE.Mesh(geo, mat);
        const hinge = new THREE.Object3D();
        hinge.add(mesh);
        const anchor = new THREE.Object3D();
        anchor.add(hinge);
        // Its shadow lies on the sheet, thrown along the light by the height it stands at.
        const shGeo = own(new THREE.PlaneGeometry(gw, height));
        shGeo.translate(0, height / 2, 0);
        const shUv = shGeo.getAttribute('uv') as THREE.BufferAttribute;
        shUv.set([g0 / width, 1, g1 / width, 1, g0 / width, 0, g1 / width, 0]);
        const sh = new THREE.Mesh(shGeo, shMat);
        sh.rotation.x = -Math.PI / 2;
        sh.position.set(-60 * SHADOW_X * 0.6, 0.3, 60 * SHADOW_ROW * 0.6);
        sh.scale.set(1, 1 + SHADOW_ROW * 0.4, 1);
        anchor.add(sh);
        scene.add(anchor);
        into.objs.push(anchor);
        const rigid: Rigid = { obj: anchor, x: x0 + g0 + gw / 2, row: r1, lift: 0 };
        rigids.push(rigid);
        into.rigids.push(rigid);
        const glyph: Glyph = { mesh, hinge, t0: -1, dur: 0, amp: 0, kick: false };
        glyphs.push(glyph);
        into.glyphs.push(glyph);
      }
      into.heading = { b, row: r0 };
      headings.push(into.heading);
      return into;
    }

    // Every slab comes in from its neighbours (face.ts `insetOf`), so posts that touch on the page are separate tiles.
    const inset = insetOf(b.w, b.h);
    const sx0 = x0 + inset;
    const sx1 = x1 - inset;
    const s0 = r0 + inset;
    const s1 = r1 - inset;
    const fw = sx1 - sx0;
    const fh = s1 - s0;
    const small = (b.kind === 'link' || !!b.href) && b.w < 320 && b.h < 90;
    const slab: Slab = { b, depth: small ? 0 : 0.25 + rng() * 0.75, x0: sx0, x1: sx1, tilt: 0, tiltFrom: 0, tiltTo: 0, tiltAt: -1, tiltRow: 0 };
    const face = blockTexture(b, fw, fh, t, type, aniso, redrawn);
    const tex = own(face.tex);
    into.paint = face.paint;
    if (small) {
      // A small button floats 22px up, 7px thick, tilted 42deg toward the camera on its near edge.
      const box = own(new THREE.BoxGeometry(fw, 7, fh));
      const mesh = new THREE.Mesh(box, [sideMat, sideMat, own(faceMaterial(tex, faceU)), sideMat, sideMat, sideMat]);
      const pivot = new THREE.Object3D();
      mesh.position.set(0, 3.5, -fh / 2);
      pivot.add(mesh);
      const anchor = new THREE.Object3D();
      anchor.add(pivot);
      scene.add(anchor);
      into.objs.push(anchor);
      const rigid: Rigid = { obj: anchor, x: (sx0 + sx1) / 2, row: s1, lift: 22, pitch: THREE.MathUtils.degToRad(42) };
      rigids.push(rigid);
      into.rigids.push(rigid);
      slab.top = mesh;
      holdSlab(into, slab);
      return into;
    }

    // A tile: a face with rounded corners, its walls and outline following the same rim.
    const rows = roundedRows(s0, s1, Math.min(RADIUS, fw / 4, fh / 4), Math.max(1, Math.ceil(fh / 60)));
    // The face takes no shading, curled or not: it keeps the page's contrast, the theme's ink on its surface.
    const top = rimStrip(sx0, sx1, rows, 1, true);
    const topBent = addBent(into, top.geo, top.src, own(faceMaterial(tex, faceU)), { r0: s0, r1: s1, lift: 'slab', block: slab });
    slab.top = topBent.obj as THREE.Mesh;

    // Walls in the theme's surface (wallMat), each piece shaded by the way it faces: the sides lit, the near wall facing
    // away from the light at the shadow's brightness, the corners between.
    const rim: [number, number][] = [
      ...rows.map(([r, k]): [number, number] => [sx1 - k, r]),
      ...[...rows].reverse().map(([r, k]): [number, number] => [sx0 + k, r]),
    ];
    {
      const src: number[] = [];
      const col: number[] = [];
      const idx: number[] = [];
      for (let i = 0; i < rim.length; i++) {
        const [ax, ar] = rim[i];
        const [bx, br] = rim[(i + 1) % rim.length];
        const len = Math.hypot(bx - ax, br - ar);
        if (len < 1e-3) continue;
        // The outward normal, across (x) and down the page (row).
        const nx = (br - ar) / len;
        const nr = -(bx - ax) / len;
        const shade = nx * nx * (nx > 0 ? 0.94 : 0.86) + nr * nr * (nr > 0 ? DARK : 0.97);
        const base = src.length / 3;
        src.push(ax, ar, 0, bx, br, 0, ax, ar, 1, bx, br, 1);
        for (let k = 0; k < 4; k++) col.push(shade, shade, shade);
        idx.push(base, base + 1, base + 2, base + 1, base + 3, base + 2);
      }
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
      geo.setIndex(idx);
      addBent(into, geo, src, wallMat, { r0: s0, r1: s1, lift: 'slab', block: slab });
    }
    // The hairline in the theme's ink, round the face's rim.
    const rimSrc = rim.flatMap(([x, r]) => [x, r, 1.01]);
    addBent(into, new THREE.BufferGeometry(), rimSrc, outlineMat, { r0: s0, r1: s1, lift: 'slab', block: slab }, 'loop');
    {
      const sh = rimStrip(sx0, sx1, rows, 0.2, false);
      addBent(into, sh.geo, sh.src, shadowMat, { r0: s0, r1: s1, lift: 'px', shadow: true, block: slab });
    }
    holdSlab(into, slab);
    return into;
  };
  /** What `drop` took out: a block it names is never built. */
  const dropped: ((b: WorldBlock) => boolean)[] = [];
  const build = (b: WorldBlock) => () => {
    if (!dropped.some((gone) => gone(b))) built.push(addBlock(b));
  };
  for (const b of page.blocks) jobs.push(build(b));

  // ---- Beside the sheet --------------------------------------------------------------------------------------------
  // Decoration recedes behind the posts: thin lines in the ink, faint, the solids small.
  const lineMat = keep(new THREE.LineBasicMaterial({ color: t.ink, transparent: true, opacity: 0.32 }));
  const faintMat = keep(new THREE.LineBasicMaterial({ color: t.ink, transparent: true, opacity: 0.12 }));
  const extentTop = -H;
  let extentEnd = L + H;
  // Wireframe solids every 2000px of the path, sides in turn, 0.145 windows out from the ribbon's edge, bobbing and
  // turning; and patches of cells beside it, each with a cube that rolls a cell at a time. Laid by arc along the path
  // (on the straight start, arcs are the page's rows), so they keep coming at the same pace however the path heads, up
  // to the arc of `extentEnd` and on as it grows: a few per job, so a path that turns early adds no long task.
  const cubes: Cube[] = [];
  const decor: Held[] = [];
  let solidI = 0;
  let cubeI = 0;
  const DECOR_PER_JOB = 6;
  const addDecor = () => {
    const to = walk.arcOf(extentEnd);
    let made = 0;
    // At most DECOR_PER_JOB, and no more once SLICE_MS has gone (the rest is a job of its own).
    const until = performance.now() + SLICE_MS;
    const more = () => made < DECOR_PER_JOB && (made === 0 || performance.now() < until);
    for (let arc = 700 + solidI * 2000; arc < to && more(); solidI++, arc += 2000, made++) {
      const i = solidI;
      const size = 0.16 * VW;
      const { obj, turn } = solid(i, size, lineMat);
      const holder = new THREE.Object3D();
      holder.add(obj);
      scene.add(holder);
      const side = i % 2 === 0 ? -1 : 1;
      const rigid: Rigid = {
        obj: holder,
        x: 0,
        row: arc,
        along: { arc, side, off: 0.145 * VW },
        lift: (time) => 0.11 * H + 0.05 * H * Math.sin(0.6 * time + i),
        spin: 0.3,
        turn,
        beside: true,
      };
      rigids.push(rigid);
      decor.push({ row: arc, parts: [obj.geometry], objs: [holder], rigids: [rigid] });
    }
    for (let arc = 1300 + cubeI * 1700; arc < to && more(); cubeI++, arc += 1700, made++) {
      const i = cubeI;
      const cell = VW / 30;
      const side = i % 2 === 0 ? 1 : -1;
      const holder = new THREE.Object3D();
      const pts: number[] = [];
      for (let a = 0; a <= 5; a++) pts.push((a - 2.5) * cell, 0, -2 * cell, (a - 2.5) * cell, 0, 2 * cell);
      for (let b = 0; b <= 4; b++) pts.push(-2.5 * cell, 0, (b - 2) * cell, 2.5 * cell, 0, (b - 2) * cell);
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
      holder.add(new THREE.LineSegments(g, faintMat));
      const pivot = new THREE.Object3D();
      const box = new THREE.BoxGeometry(cell, cell, cell);
      const edges = new THREE.EdgesGeometry(box);
      const cube = new THREE.LineSegments(edges, lineMat);
      box.dispose();
      pivot.add(cube);
      holder.add(pivot);
      scene.add(holder);
      const rigid: Rigid = { obj: holder, x: 0, row: arc, along: { arc, side, off: 0.36 * VW }, lift: 0, beside: true };
      rigids.push(rigid);
      const c: Cube = { pivot, cube, cell, i: 2, j: 1, di: 0, dj: 0, t0: -1, wait: 0.6 + rng() * 1.8 };
      cubes.push(c);
      decor.push({ row: arc, parts: [g, edges], objs: [holder], rigids: [rigid], cube: c });
    }
    if (700 + solidI * 2000 < to || 1300 + cubeI * 1700 < to) {
      jobs.push(addDecor);
      schedule();
    }
  };
  jobs.push(addDecor);

  // ---- Camera and the opening --------------------------------------------------------------------------------------
  // The camera's range: the page's start (or, once the world has grown long and let its oldest blocks go, far enough
  // past them that they stay out of sight) to its end plus a run-out.
  const runOut = 0.7 * H - Math.min(250, 0.34 * H);
  let droppedTo = -Infinity;
  let rowMin = 0;
  let rowMax = 0;
  const bounds = () => {
    rowMin = Math.max(Math.min(H / 2, L / 2), droppedTo + BEHIND * H);
    rowMax = Math.max(rowMin, L - H / 2) + runOut;
  };
  bounds();
  cur = clamp(page.view ?? H / 2, rowMin, rowMax);
  follow();
  let target = cur;
  /**
   * The opening's progress, 0 (flat) to 1 (bent): on the clock (`drive` 'time', at `dir`) or on a critically damped
   * spring (velocity `pv`, speed `pw`) toward the bend scrolling asks for (`pT`, bend.ts `travel`).
   */
  let p = 0;
  let dir = 1;
  let drive: 'time' | 'scroll' = 'time';
  let pT = 0;
  let pv = 0;
  let pw = SPRING_COARSE;
  /** The row the world was taken at: scrolling back up to it brings the page back to flat. */
  let anchor = cur;
  /** How far along scrolling's track the world is, in px from `anchor` (bend.ts: the bend, then the page). */
  let track = 0;
  /** Whether the page glides in over the bend's end (bend.ts `rowOf`): not for a world opened on the clock. */
  let glide = true;
  /** Reduced motion: no bend, a 150 ms fade (`stillFade`, 0 to 1) in and out. */
  let still = false;
  let stillFade = 0;
  let nearFlat = false;
  let leaving: (() => void) | null = null;
  /** A tapped tile with a link, lifting toward the camera (and settling back when a post open over the world closes). */
  const lift = new Lift<Slab>();
  /** The fade out over the next page, following a link. */
  let departing: { done: () => void; f: number } | null = null;
  /** A post is open over the world (`hold`): nothing the reader does reaches it, and nothing on it moves. */
  let holding = false;
  let e = 0;
  let rise = 0;
  /** The opening's rise, 0 to 1, before each tile's own stagger and settle (`riseOf`). */
  let riseQ = 0;
  /** Where scrolling up stops moving the page and starts to undo the bend; and the farthest the page goes. */
  const low = () => Math.max(anchor, walk.arcOf(droppedTo + BEHIND * H));
  const high = () => Math.max(walk.arcOf(rowMax), anchor);
  /**
   * A tile's rise: tiles far up the bend rise first and the ones under the reader last (bend.ts `settle`), so the post
   * being read lands last and settles.
   */
  const riseOf = (s: Slab) => {
    if (riseQ <= 0 || riseQ >= 1) return riseQ;
    const near = clamp((focusS + 1.5 * H - sOf(s.b.y + s.b.h / 2)) / (2 * H), 0, 1);
    return settle(riseQ, near);
  };
  const focus = new THREE.Vector3();
  /** The camera on the straight page at this point of the opening: where the post being read sits on screen. */
  const straight = new THREE.PerspectiveCamera(FOV_FLAT, VW / H, 4, 2e5);
  const pa = new THREE.Vector3();
  const pb = new THREE.Vector3();
  const pose = (c: THREE.PerspectiveCamera, rest: number, near: number, fov: number) => {
    const pitch = lerp(-Math.PI / 2, rest, e);
    // The lens and the distance change together so the view's width at the focus (distance times the lens's half
    // tangent) eases from one to the other: no zoom in or out along the way.
    // Flat, it frames the layer as it is now (SH rows, one sheet pixel to a screen pixel), whatever it was at build.
    c.fov = lerp(FOV_FLAT, fov, e);
    const dist = lerp(SH / 2, restDist * near * halfTan(fov), e) / halfTan(c.fov);
    // The near plane keeps its share of the distance, so depth stays as fine far back as near (the long lens).
    c.near = NEAR_PLANE * dist;
    c.aspect = camera.aspect;
    c.position.set(shift * (1 - e), focus.y - dist * Math.sin(pitch), focus.z + dist * Math.cos(pitch));
    c.rotation.set(pitch, 0, 0);
    if (c.view?.enabled) c.clearViewOffset();
    c.updateProjectionMatrix();
    c.updateMatrixWorld();
  };
  /**
   * The camera over the middle of the window. On the straight page it is pitched PITCH down the strip. Off it, it
   * looks down at WANDER_PITCH (`cam.tilt`), turns about its own axis so the page's north at the post being read points
   * up the screen, whichever side the sheet recedes to, and its lens shifts so that post stays where the straight page
   * has it (`READ_AT`), moved on a wide window toward the side posts arrive from as the path heads across the page (`READ_SIDE`). Last, the picture is sheared up or down about that post, so the page's x axis there is level
   * too: seen at a slant across, a page's axes are not quite square on screen. Text is never turned on screen, and the
   * camera never leans off the page's north.
   */
  const shear = new THREE.Matrix4();
  const pc = new THREE.Vector3();
  const pd = new THREE.Vector3();
  /** A tile's middle, projected by the camera into `out`. */
  const middleOf = (tl: { x0: number; x1: number; y0: number; y1: number; dx: number; dr: number }, out: THREE.Vector3) => {
    const x = (tl.x0 + tl.x1) / 2;
    const row = (tl.y0 + tl.y1) / 2;
    const o = viewAt(x + tl.dx, row + tl.dr, x, row);
    return place(o.x, o.s, 0, out).project(camera);
  };
  /**
   * Where across the window the view centres on a narrow window: the middle of the post being read, easing to the next
   * (or from the last) over the first and last fifth of it, so the pan from post to post happens over the gap between
   * them and is continuous.
   */
  const centring = (out: THREE.Vector3) => {
    const row = walk.rowAt(cur + readAhead);
    const tiles = walk.tiles;
    // The first tile that does not end above the row (tiles are in the page's order, their rows apart).
    let lo = 0;
    let hi = tiles.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (tiles[mid].y1 < row) lo = mid + 1;
      else hi = mid;
    }
    const tl = tiles[lo];
    const prev = tiles[lo - 1];
    if (!tl) return prev ? middleOf(prev, out) : out.copy(pa);
    middleOf(tl, out);
    // Between two tiles: halfway between their middles, where each one's own easing ends.
    if (row < tl.y0) {
      if (prev) out.x = (out.x + middleOf(prev, pd).x) / 2;
      return out;
    }
    const f = (row - tl.y0) / Math.max(1, tl.y1 - tl.y0);
    const other = f > 0.5 ? tiles[lo + 1] : prev;
    const w = f > 0.5 ? 0.5 * smooth(0.8, 1, f) : 0.5 * (1 - smooth(0, 0.2, f));
    if (other && w > 0) out.x += (middleOf(other, pd).x - out.x) * w;
    return out;
  };
  const applyCamera = () => {
    place(0, focusS, 0, focus);
    const m = cam.tilt * wf;
    // Off the straight start the lens and the distance change together, as in `pose`.
    const fovM = lerp(FOV_BENT, wanderFov, m);
    pose(camera, lerp(PITCH, WANDER_PITCH, m), lerp(halfTan(FOV_BENT), (wanderNear / BENT_BACK) * halfTan(wanderFov), m) / halfTan(fovM), fovM);
    if (m === 0 && cam.nx === 0) return;
    // The page's north at the post being read, on screen: the camera turns by its lean, so it points straight up.
    const sP = focusS - readAhead;
    place(0, sP, 0, pa).project(camera);
    place(cam.nx * 8, sP + cam.ns * 8, 0, pb).project(camera);
    camera.rotation.z = -Math.atan2((pb.x - pa.x) * SW, (pb.y - pa.y) * SH);
    camera.updateMatrixWorld();
    // Then the lens shifts the post being read to where the straight camera shows it. Where posts are nearly the
    // window's width (a phone upright, `across` off), it is the post's own middle that goes there across the window, not
    // the path's: on a diagonal the posts make a sheared column, and the view pans from one post to the next over the
    // gap between them (`centring`), so the post being read is always wholly in view.
    place(0, sP, 0, pa).project(camera);
    if (!across && m > 0) {
      centring(pc);
      const k = m * wf;
      pa.x += (pc.x - pa.x) * k;
    }
    pose(straight, PITCH, 1, FOV_BENT);
    place(0, sP, 0, pb).project(straight);
    camera.setViewOffset(SW, SH, ((pa.x - pb.x) / 2 - (across ? READ_SIDE : 0) * cam.nx * m) * SW, (-(pa.y - pb.y) / 2) * SH, SW, SH);
    // The page's x axis at that post, on screen (in pixels, y up), and the shear about it that brings it level.
    place(0, sP, 0, pa).project(camera);
    place(cam.ns * 8, sP - cam.nx * 8, 0, pb).project(camera);
    const dx = (pb.x - pa.x) * SW;
    if (Math.abs(dx) < 1e-6) return;
    const k = ((pb.y - pa.y) * SH) / dx;
    // In clip space: y' = y - k (x - x_P w), with x and y in NDC units scaled to the window's aspect.
    const kk = (k * SW) / SH;
    shear.set(1, 0, 0, 0, -kk, 1, 0, kk * pa.x, 0, 0, 1, 0, 0, 0, 0, 1);
    camera.projectionMatrix.premultiply(shear);
    camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
  };

  // ---- Laying everything on the bend -------------------------------------------------------------------------------
  const v = new THREE.Vector3();
  const tiltOf = (s: Slab, now: number) => {
    if (s.tiltAt >= 0) {
      const f = easeOutQuart(clamp((now - s.tiltAt) / 0.35, 0, 1));
      s.tilt = lerp(s.tiltFrom, s.tiltTo, f);
      if (f >= 1) s.tiltAt = -1;
    }
    return s.tilt * rise;
  };
  const relayBent = (bt: Bent, now: number) => {
    // Not laid yet (far past the camera): not drawn.
    if (bt.r0 >= layTo) {
      bt.obj.visible = false;
      return;
    }
    // Laid whole with its tile, never turned: moved from the page by the tile's (dx, dr).
    const c = (bt.r0 + bt.r1) / 2;
    const tile = walk.holding(c);
    const dx = tile?.dx ?? 0;
    const dr = tile?.dr ?? 0;
    const mid = viewAt(dx, c + dr, 0, c);
    const reach = (bt.r1 - bt.r0) / 2 + VW / 2;
    const visible = mid.s > -0.6 * H - reach && mid.s < T + 0.6 * H + reach && Math.abs(mid.x) < 2.5 * VW;
    bt.obj.visible = visible;
    if (!visible) return;
    const slab = bt.block;
    const h = slab ? thickness(slab.depth, sOf((bt.r0 + bt.r1) / 2)) * riseOf(slab) + (slab === lift.item ? LIFT_BY * H * lift.share(now) : 0) : 0;
    const tilt = slab ? tiltOf(slab, now) : 0;
    const ca = Math.cos(tilt);
    const sa = Math.sin(tilt);
    const src = bt.src;
    const arr = bt.pos.array as Float32Array;
    const col = bt.col?.array as Float32Array | undefined;
    for (let i = 0; i < src.length; i += 3) {
      let x = src[i];
      let row = src[i + 1];
      // A slab's top stands at least a hair off the sheet, so the two never fight while it is still flat.
      let lift = bt.lift === 'slab' ? src[i + 2] * (h + 0.4) : src[i + 2] * rise;
      if (bt.shadow) {
        x += SHADOW_X * h;
        row += SHADOW_ROW * h;
      }
      if (tilt) {
        const d = bt.r1 - row;
        const d1 = d * ca - lift * sa;
        lift = d * sa + lift * ca;
        row = bt.r1 - d1;
      }
      const o = viewAt(x + dx, row + dr, x, row);
      place(o.x, o.s, lift, v);
      arr[i] = v.x;
      arr[i + 1] = v.y;
      arr[i + 2] = v.z;
      if (col && bt.base) {
        const k = 1 - SHADE * e * Math.max(0, Math.sin(at.a));
        col[i] = bt.base[i] * k;
        col[i + 1] = bt.base[i + 1] * k;
        col[i + 2] = bt.base[i + 2] * k;
      }
    }
    bt.pos.needsUpdate = true;
    if (bt.col) bt.col.needsUpdate = true;
  };
  const besideAt: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
  /** A point `side` of the path at arc `a`, `off` out past the ribbon's edge: on the plane, and across the camera's view. */
  const besidePath = (a: number, side: number, off: number) => {
    path.at(a, besideAt);
    const u = side * (wf * path.widthAt(a) + (1 - wf) * half + off);
    return viewAt(besideAt.x + besideAt.tr * u, besideAt.r - besideAt.tx * u, u, walk.rowAt(a));
  };
  const relayRigid = (r: Rigid, time: number) => {
    // Past what is laid (`feed`): not drawn, and the path is not drawn out to it.
    if (r.along ? r.along.arc > layArc : r.row >= layTo) {
      r.obj.visible = false;
      return;
    }
    const o = r.along ? besidePath(r.along.arc, r.along.side, r.along.off) : pointOf(r.x, r.row);
    const s = o.s;
    const ox = o.x;
    // Decoration beside the sheet stays off every tile the path lays near it (`decor`).
    const visible = s > -0.6 * H && s < T + 1.2 * H && Math.abs(ox) < 3 * VW && !(r.beside && walk.near(o.px, o.pr, 0.2 * VW));
    r.obj.visible = visible;
    if (!visible) return;
    const lift = (typeof r.lift === 'function' ? r.lift(time) : r.lift) * rise;
    place(ox, s, lift, v);
    r.obj.position.copy(v);
    // Turned on the sheet as the page is (`cam.turn`), so letters and buttons keep the page's upright.
    r.obj.rotation.set(at.a, -cam.turn, 0);
    const child = r.obj.children[0];
    if (r.pitch !== undefined && child) child.rotation.x = r.pitch * rise;
    if (r.spin && child) child.rotation.y = time * r.spin;
    r.turn?.(time);
  };
  const turnGlyphs = (now: number) => {
    for (const g of glyphs) {
      let a = 0;
      if (g.t0 >= 0) {
        const f = (now - g.t0) / g.dur;
        if (f >= 1) g.t0 = -1;
        else if (f > 0) a = g.kick ? g.amp * Math.sin(Math.PI * f) * (1 - f) : g.amp * easeOutCubic(f);
      }
      g.mesh.rotation.y = a;
      // Standing: up 90deg about the lowest line as the opening rises, from lying where the page drew it; lying down
      // again as the camera tilts down off the straight start, so its letters read upright from above.
      const stand = rise * (1 - cam.tilt * wf);
      g.hinge.rotation.x = -(Math.PI / 2) * (1 - stand);
      g.hinge.position.y = 60 * stand;
    }
  };
  const turn = (g: Glyph, now: number, delay = 0, kick = false) => {
    if (g.t0 >= 0 && now < g.t0 + g.dur) return;
    g.t0 = now + delay;
    g.dur = kick ? 0.5 : 0.9;
    g.amp = kick ? 0.6 : Math.PI * 2;
    g.kick = kick;
  };
  const wave = (now: number) => glyphs.forEach((g, i) => turn(g, now, i * 0.035));
  const rollCubes = (now: number, dt: number) => {
    for (const c of cubes) {
      if (c.t0 < 0) {
        c.wait -= dt;
        if (c.wait <= 0) {
          const moves = [
            [1, 0],
            [-1, 0],
            [0, 1],
            [0, -1],
          ].filter(([di, dj]) => c.i + di >= 0 && c.i + di < 5 && c.j + dj >= 0 && c.j + dj < 4);
          [c.di, c.dj] = moves[Math.floor(rng() * moves.length)];
          c.t0 = now;
        }
      }
      const f = c.t0 < 0 ? 0 : easeInOutCubic(clamp((now - c.t0) / 0.8, 0, 1));
      const cx = (c.i - 2) * c.cell;
      const cz = (c.j - 1.5) * c.cell;
      c.pivot.position.set(cx + (c.di * c.cell) / 2, 0, cz + (c.dj * c.cell) / 2);
      c.cube.position.set((-c.di * c.cell) / 2, c.cell / 2, (-c.dj * c.cell) / 2);
      c.pivot.rotation.set((c.dj * Math.PI * f) / 2, 0, (-c.di * Math.PI * f) / 2);
      if (c.t0 >= 0 && f >= 1) {
        c.i += c.di;
        c.j += c.dj;
        c.di = c.dj = 0;
        c.t0 = -1;
        c.wait = 0.6 + rng() * 1.8;
        c.pivot.rotation.set(0, 0, 0);
      }
    }
  };

  // ---- The 2D layer: rulers, labels, plots -------------------------------------------------------------------------
  // Everything here is decoration, and it recedes behind the posts: faint, small, in the theme's ink, and never drawn
  // over a tile (`tiles`), so it never covers post text.
  const sp = new THREE.Vector3();
  const sv = new THREE.Vector3();
  /** A page point on screen: x, y, whether it is in front of the camera, and screen pixels per world pixel there. */
  const project = (x: number, row: number, lift: number) => projectOn(pointOf(x, row), lift);
  /** A point beside the path (`besidePath`) on screen. */
  const projectBeside = (a: number, side: number, off: number, lift: number) => projectOn(besidePath(a, side, off), lift);
  const projectOn = (o: typeof onCam, lift: number) => {
    place(o.x, o.s, lift, sp);
    sv.copy(sp).applyMatrix4(camera.matrixWorldInverse);
    const front = sv.z < -4;
    const scale = front ? SH / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * -sv.z) : 0;
    sp.project(camera);
    return { x: ((sp.x + 1) / 2) * SW, y: ((1 - sp.y) / 2) * SH, front, scale };
  };
  /** The screen x of the sheet's edge on a side at screen height y: the row there is found by halving. */
  const sheetEdgeAt = (y: number, side: number) => {
    let near = curRow + focusS;
    let far = curRow + focusS - T;
    for (let k = 0; k < 16; k++) {
      const m = (near + far) / 2;
      const q = project(side * half, m, 0);
      if (!q.front || q.y > y) near = m;
      else far = m;
    }
    return project(side * half, (near + far) / 2, 0).x;
  };
  type Box = [number, number, number, number];
  const overlaps = (list: Box[], [x0, y0, x1, y1]: Box, gx: number, gy: number) =>
    list.some(([a0, b0, a1, b1]) => x0 < a1 + gx && x1 > a0 - gx && y0 < b1 + gy && y1 > b0 - gy);
  const formulas = ['y = e^−x cos(ωx + φ)', 'y = sin(ωx + φ)', 'y = x e^−x cos(ωx + φ)'];
  const drawInk = () => {
    // Drawn in the layer's view, VX into the canvas: what falls past its start edge lies under the sidebar.
    g2.setTransform(dpr, 0, 0, dpr, VX * dpr, 0);
    g2.clearRect(-VX, 0, CW, SH);
    // Rulers, headings' names and plots follow the path along the ribbon's edges, all the way. The labels on leader
    // lines belong to the straight start: they fade out as the camera tilts down off it, and once the path starts to
    // turn and the ribbon narrows.
    const wander = cam.tilt * wf;
    const alpha = 0.95 * rise;
    const labelAlpha = (1 - wander) * (1 - smooth(pathStart + 0.4 * H, pathStart + H, cur));
    if (alpha <= 0.01) return;
    g2.lineWidth = 1;
    const rowNear = curRow + focusS;
    const rowFar = curRow + focusS - T;
    // The arcs the window can show: a little more than its rows either way, as a turn brings more arc into a window.
    const arcNear = cur + focusS + 0.6 * H;
    const arcFar = cur + focusS - T - 0.6 * H;
    const ink = (a: number) => rgba(t.ink, a * alpha);
    // Every piece of text drawn this frame, as [x0, y0, x1, y1]; a later one that would overlap is left out.
    const boxes: Box[] = [];
    // Every tile on screen, as the box round its face: no decoration is drawn over one.
    const tiles: Box[] = [];
    for (const s of slabs) {
      if (s.b.y + s.b.h < rowFar || s.b.y > rowNear || !s.top?.visible) continue;
      const h = thickness(s.depth, sOf(s.b.y + s.b.h / 2)) * riseOf(s);
      let x0 = Infinity;
      let y0 = Infinity;
      let x1 = -Infinity;
      let y1 = -Infinity;
      let front = true;
      for (const [x, r] of [[s.x0, s.b.y], [s.x1, s.b.y], [s.x0, s.b.y + s.b.h], [s.x1, s.b.y + s.b.h]]) {
        const q = project(x, r, h);
        front &&= q.front;
        x0 = Math.min(x0, q.x);
        y0 = Math.min(y0, q.y);
        x1 = Math.max(x1, q.x);
        y1 = Math.max(y1, q.y);
      }
      if (front && x1 > -VX && x0 < CW - VX && y1 > 0 && y0 < SH) tiles.push([x0, y0, x1, y1]);
    }
    const free = (box: Box) => !overlaps(boxes, box, 4, 3) && !overlaps(tiles, box, 2, 2);

    // Rulers along both edges of the ribbon: a tick every 100px of the path, a numbered one every 500, standing out
    // square to the edge. On the straight start the path's arcs are the page's rows.
    const aTop = walk.arcOf(extentTop);
    const aEnd = walk.arcOf(extentEnd);
    const aLast = walk.arcOf(L);
    for (const side of [-1, 1]) {
      g2.strokeStyle = ink(0.28);
      g2.beginPath();
      let first = true;
      for (let a = Math.max(Math.ceil(arcFar / 40) * 40, Math.ceil(aTop / 40) * 40); a <= Math.min(arcNear, aEnd); a += 40) {
        const q = projectBeside(a, side, 0, 0.5);
        if (!q.front) {
          first = true;
          continue;
        }
        if (first) g2.moveTo(q.x, q.y);
        else g2.lineTo(q.x, q.y);
        first = false;
      }
      g2.stroke();
      g2.font = `500 10px ${t.mono}`;
      g2.textBaseline = 'middle';
      let lastX = Infinity;
      let lastY = Infinity;
      for (let a = Math.ceil(Math.max(arcFar, 0) / 100) * 100; a <= Math.min(arcNear, aLast); a += 100) {
        const q = projectBeside(a, side, 0, 0.5);
        const o = projectBeside(a, side, 8, 0.5);
        if (!q.front || !o.front) continue;
        // Out from the edge on screen: across it, away from the path.
        const ol = Math.hypot(o.x - q.x, o.y - q.y) || 1;
        const ux = (o.x - q.x) / ol;
        const uy = (o.y - q.y) / ol;
        const major = a % 500 === 0;
        const len = major ? 8 : 4;
        g2.strokeStyle = ink(0.28);
        g2.beginPath();
        g2.moveTo(q.x, q.y);
        g2.lineTo(q.x + ux * len, q.y + uy * len);
        g2.stroke();
        if (major && Math.hypot(lastX - q.x, lastY - q.y) >= 18) {
          const label = String(a);
          const tw = g2.measureText(label).width;
          // Set off the tick's end: to its side where it points across the window, centred past it where it points up or down.
          const sideways = Math.abs(ux) >= 0.5;
          const tx = q.x + ux * (len + 4) - (sideways ? (ux < 0 ? tw : 0) : tw / 2);
          const ty = q.y + uy * (len + 4) + (sideways ? 0 : Math.sign(uy) * 6);
          const box: Box = [tx, ty - 6, tx + tw, ty + 6];
          if (!free(box)) continue;
          g2.textAlign = 'left';
          g2.fillStyle = ink(0.4);
          g2.fillText(label, tx, ty);
          boxes.push(box);
          lastX = q.x;
          lastY = q.y;
        }
      }
    }
    // The page's headings, named at the start edge: out on the floor where there is room, else just inside the sheet
    // where no tile is, each over a halo of what lies behind it so it reads on either.
    g2.font = `600 12px ${t.mono}`;
    g2.lineJoin = 'round';
    for (const hd of headings) {
      const ha = walk.arcOf(hd.row);
      if (ha < arcFar || ha > arcNear) continue;
      const q = projectBeside(ha, -1, 0, 0.5);
      if (!q.front) continue;
      const name = hd.b.title.slice(0, 32);
      const nw = g2.measureText(name).width;
      const out = q.x - 20 - nw >= 8;
      const bx0 = out ? q.x - 20 - nw : Math.max(8, q.x) + 20;
      const bx1 = out ? q.x : bx0 + nw;
      if (bx1 > SW - 8 || !free([bx0, q.y - 8, bx1, q.y + 8])) continue;
      boxes.push([bx0, q.y - 8, bx1, q.y + 8]);
      const halo = out || wander > 0.5 ? t.floor : t.sheet;
      g2.strokeStyle = ink(0.4);
      g2.beginPath();
      g2.moveTo(out ? q.x : bx0 - 4, q.y);
      g2.lineTo(out ? q.x - 16 : bx0 - 18, q.y);
      g2.stroke();
      g2.textAlign = 'left';
      g2.lineWidth = 4;
      g2.strokeStyle = rgba(halo, 0.85 * alpha);
      g2.strokeText(name, bx0, q.y);
      g2.lineWidth = 1;
      g2.fillStyle = ink(0.7);
      g2.fillText(name, bx0, q.y);
    }

    // Plotted curves lying on the floor every 700px of the path, 110px out from the ribbon's edge; their phase follows
    // the scroll.
    const phi = (((cur / 300) % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
    for (let i = Math.max(0, Math.floor((arcFar - 350) / 700)), row = 350 + i * 700; row < aEnd; i++, row += 700) {
      if (row < arcFar) continue;
      if (row > arcNear) break;
      const side = i % 2 === 0 ? 1 : -1;
      g2.strokeStyle = ink(0.3);
      g2.beginPath();
      let ok = false;
      for (let k = 0; k <= 40; k++) {
        const u = (k / 40) * 4;
        const base = i % 3 === 1 ? Math.sin(3 * u + phi) * 0.6 : Math.exp(-u) * Math.cos(3 * u + phi);
        const y = base * (i % 3 === 2 ? u * 0.9 : 1);
        const q = projectBeside(row - y * 36, side, 110 + (u / 4) * 150, 0);
        if (!q.front) continue;
        if (!ok) g2.moveTo(q.x, q.y);
        else g2.lineTo(q.x, q.y);
        ok = true;
      }
      g2.stroke();
      const head = projectBeside(row - 60, side, 110, 0);
      if (head.front && head.scale > 0.25) {
        const size = Math.round(15 * head.scale);
        g2.font = `400 ${size}px ${t.mono}`;
        const text = formulas[i % formulas.length];
        const tw = g2.measureText(text).width;
        const bx0 = side < 0 ? head.x - tw : head.x;
        const box: Box = [bx0, head.y - size / 2, bx0 + tw, head.y + size / 2];
        if (!free(box)) continue;
        boxes.push(box);
        g2.fillStyle = ink(0.35);
        g2.textAlign = side < 0 ? 'right' : 'left';
        g2.fillText(text, head.x, head.y);
        const foot = projectBeside(row + 54, side, 110, 0);
        g2.font = `400 ${Math.round(10 * head.scale)}px ${t.mono}`;
        g2.fillText(`φ ${phi.toFixed(2)}`, foot.x, foot.y);
      }
    }

    // Labels on leader lines: a ring at the slab's far corner, a line out and up off the sheet, a rule, the title.
    // Nearest first; one that would overlap text already drawn, or any tile but its own, is left out.
    for (let li = labelAlpha > 0.01 ? labelled.length - 1 : -1; li >= 0; li--) {
      const s = labelled[li];
      if (s.b.y < rowFar || s.b.y > rowNear - 0.2 * H) continue;
      // Out at the end the slab leans toward; a full-width post (centred on 0) takes the right.
      const side = (s.x0 + s.x1) / 2 < -0.05 * VW ? -1 : 1;
      const ax = side < 0 ? s.x0 : s.x1;
      const h = thickness(s.depth, sOf(s.b.y)) * riseOf(s);
      const a = project(ax, s.b.y, h);
      const bq = project(ax + side * 38.4, s.b.y, h + 38.4);
      if (!a.front || !bq.front) continue;
      const size = 18 * bq.scale;
      // Smaller than this a label cannot be read, so it is not drawn at all.
      if (size < 11) continue;
      g2.font = `600 ${size}px ${t.font}`;
      const lines = wrapLines(g2, s.b.title, 14 * size, 2);
      const w = Math.max(...lines.map((l) => g2.measureText(l).width));
      let ux0 = side < 0 ? bq.x - w - 10 : bq.x;
      const shift = clamp(ux0, 8, SW - 8 - (w + 10)) - ux0;
      ux0 += shift;
      const edge = Math.min(1, Math.max(0, Math.min(ux0, SW - (ux0 + w + 10)) / 60), Math.max(0, (SH - bq.y) / 60));
      const top = Math.min(1, Math.max(0, (bq.y - 0.12 * SH) / 60));
      const la = 0.75 * edge * top * labelAlpha;
      if (la <= 0.3) continue;
      const y0 = bq.y - lines.length * size * 1.15 - 4;
      const box: Box = [ux0, y0, ux0 + w + 10, bq.y];
      // The leader runs from the slab's own corner, so only the label and the line's far half are kept off the tiles.
      const lead: Box = [Math.min(a.x, bq.x + shift), Math.min(a.y, bq.y), Math.max(a.x, bq.x + shift), (a.y + bq.y) / 2];
      if (!free(box) || overlaps(tiles, lead, 0, 0)) continue;
      boxes.push(box);
      // Over the sheet the label takes the page's ink on a halo of its ground; out over the floor, the floor's. One
      // that runs across the sheet's edge sits on a plate of the page's ground, so no label is half lost on either.
      const ty = bq.y - (lines.length * size * 1.15) / 2;
      const eL = sheetEdgeAt(ty, -1);
      const eR = sheetEdgeAt(ty, 1);
      const inside = (x: number) => x > eL && x < eR;
      const startIn = inside(ux0);
      const endIn = inside(ux0 + w + 10);
      const plate = startIn !== endIn;
      const onSheet = plate || (startIn && endIn);
      const halo = onSheet ? t.sheet : t.floor;
      if (plate) {
        g2.fillStyle = rgba(t.sheet, 0.94 * la * rise);
        g2.beginPath();
        g2.roundRect(ux0, y0 - 2, w + 10, bq.y - y0 - 1, 4);
        g2.fill();
      }
      g2.strokeStyle = rgba(t.ink, la * rise);
      g2.fillStyle = rgba(t.ink, la * rise);
      g2.beginPath();
      g2.arc(a.x, a.y, 5, 0, Math.PI * 2);
      g2.stroke();
      g2.beginPath();
      g2.arc(a.x, a.y, 1.5, 0, Math.PI * 2);
      g2.fill();
      g2.beginPath();
      g2.moveTo(a.x, a.y);
      g2.lineTo(bq.x + shift, bq.y);
      g2.lineTo(ux0 + (side < 0 ? 0 : w + 10), bq.y);
      g2.stroke();
      g2.textAlign = 'left';
      g2.textBaseline = 'bottom';
      // A halo of the ground behind the letters, so slabs and pictures under a label do not break it up.
      g2.lineJoin = 'round';
      g2.lineWidth = Math.max(3, size * 0.22);
      g2.strokeStyle = rgba(halo, 0.85 * la * rise);
      lines.forEach((l, i) => g2.strokeText(l, ux0 + 5, bq.y - 4 - (lines.length - 1 - i) * size * 1.15));
      g2.lineWidth = 1;
      lines.forEach((l, i) => g2.fillText(l, ux0 + 5, bq.y - 4 - (lines.length - 1 - i) * size * 1.15));
      g2.textBaseline = 'middle';
    }
  };

  // ---- Input -------------------------------------------------------------------------------------------------------
  let wheelTimes: number[] = [];
  let smoothFor = 0.75;
  // A finger (touch.ts `Gesture`): the overlay hands its moves to `drag` while the world owns the gesture; its release
  // flings on (`fling`, carried in the frame loop), and the next touch catches it (`grab`).
  const gesture = new Gesture();
  const fling = gesture.fling;
  /**
   * Every scroll input goes along one track (bend.ts `travel`): down fills the bend before it moves the page, up moves
   * the page back to where the world was taken before it undoes the bend. `fine` input (a trackpad, a finger) pulls the
   * bend on a tighter spring than a wheel's notches or a key. Under reduced motion there is no bend to scroll.
   */
  const go = (delta: number, fine = false) => {
    if (holding || leaving || departing || !live) return;
    // When scroll input last moved the track: a bend left in the fade settles after a pause (`gesture.settle`).
    gesture.moved(performance.now());
    if (still) {
      target = clamp(target + delta, low(), high());
      wake();
      return;
    }
    // The rows the bend would show from the anchor were let go (a long read): take the page over again from the lowest
    // row left, with the bend full.
    if (anchor < low()) {
      anchor = low();
      track = Math.max(BEND_RANGE, trackOf(target - anchor, BEND_RANGE, glide));
    }
    // The bend can always be filled, even where the page has no room left to move (near its end).
    track = travel(track, delta, Math.max(BEND_RANGE, trackOf(high() - anchor, BEND_RANGE, glide)));
    target = Math.min(anchor + rowOf(track, BEND_RANGE, glide), high());
    const bend = bendOf(track);
    if (bend !== pT) {
      pT = bend;
      drive = 'scroll';
      pw = fine ? SPRING_FINE : SPRING_COARSE;
    }
    // While the bend is not full the page keeps close to the track, so the two arrive together.
    if (pT < 1) smoothFor = Math.min(smoothFor, 0.12);
    wake();
  };
  const drag = (delta: number, ms: number) => {
    if (holding) return;
    gesture.drag(delta, ms);
    smoothFor = 0.05;
    go(delta, true);
  };
  const onWheel = (ev: WheelEvent) => {
    ev.preventDefault();
    if (holding) return;
    fling.stop();
    const now = performance.now();
    wheelTimes = wheelTimes.filter((x) => now - x < 1000);
    wheelTimes.push(now);
    // A trackpad (fine steps, or many of them) is followed closely; a wheel's notches are smoothed over 0.75 s.
    const fine = ev.deltaMode === 0 && Math.abs(ev.deltaY) < 50;
    smoothFor = fine || wheelTimes.length > 50 ? 0.1 : 0.75;
    go(ev.deltaY * (ev.deltaMode === 1 ? 40 : ev.deltaMode === 2 ? H : 1), fine);
  };
  const onKey = (ev: KeyboardEvent) => {
    // A key the overlay already took the page over with (an armed page's first key) is not moved by twice, and a key in
    // the sidebar, the editions bar, a dialog or a field beside the world is theirs (`keyInWorld`).
    if (ev.ctrlKey || ev.metaKey || ev.altKey || holding || leaving || departing || !live || !keyInWorld(ev, host)) return;
    fling.stop();
    const pageStep = 0.875 * H;
    const steps: Record<string, number> = { ArrowDown: 40, ArrowUp: -40, PageDown: pageStep, PageUp: -pageStep, ' ': ev.shiftKey ? -pageStep : pageStep };
    smoothFor = 0.75;
    if (ev.key in steps) go(steps[ev.key]);
    else if (ev.key === 'Home') {
      if (still) go(low() - target);
      else go(Math.min(0, BEND_RANGE - track));
    } else if (ev.key === 'End') go(high() - target + BEND_RANGE);
    else return;
    ev.preventDefault();
  };
  // A pen's drag moves the page under it, as the page itself would scroll, where the pen sends no touch events (a
  // finger's, and a pen's that does, come through `drag`, from the overlay, which owns touch); a click or a tap turns
  // the letters, opens a linked panel or hinges another up. A tap is a touch that stayed within TAP_SLOP of where it
  // went down and was not held (touch.ts `isTap`): a drag, a long-press or a cancelled touch never is, nor a touch or a
  // pen that caught the world moving (a fling, or the page still gliding on; `pressCaught`). A mouse's click always is.
  let press: { y: number; x: number; x0: number; y0: number; far: number; at: number; id: number; caught: boolean } | null = null;
  const raycaster = new THREE.Raycaster();
  const ndc = new THREE.Vector2();
  const hit = (cx: number, cy: number, objs: THREE.Object3D[]) => {
    // In the layer's view, which the camera frames (`draw` widens only the picture).
    const r = host.getBoundingClientRect();
    ndc.set(((cx - r.left) / r.width) * 2 - 1, -((cy - r.top) / r.height) * 2 + 1);
    raycaster.setFromCamera(ndc, camera);
    return raycaster.intersectObjects(objs, false)[0];
  };
  const pdown = (ev: PointerEvent) => {
    if (!ev.isPrimary || holding) {
      // A second finger (a pinch): no tap, and no zoom while the world owns the screen (`touch-action: none`).
      press = null;
      return;
    }
    // The overlay's touchstart may come before or after this: a touch it already grabbed says what it caught.
    const caught = pressCaught(ev.pointerType, fling.active, Math.abs(target - cur) > 2, gesture.held && gesture.caught);
    press = { y: ev.clientY, x: ev.clientX, x0: ev.clientX, y0: ev.clientY, far: 0, at: ev.timeStamp, id: ev.pointerId, caught };
  };
  let hoverAt = 0;
  const pmove = (ev: PointerEvent) => {
    if (holding) return;
    if (press && press.id === ev.pointerId) {
      const dy = ev.clientY - press.y;
      press.y = ev.clientY;
      press.x = ev.clientX;
      // How far it has ever been from where it went down: a drag that comes back is still a drag.
      press.far = Math.max(press.far, Math.hypot(ev.clientX - press.x0, ev.clientY - press.y0));
      if (ev.pointerType === 'pen' && !gesture.held) {
        smoothFor = 0.05;
        go(-dy, true);
      }
      return;
    }
    const now = performance.now();
    if (ev.pointerType !== 'mouse' || now - hoverAt < 50 || rise < 0.9) return;
    hoverAt = now;
    const h = hit(ev.clientX, ev.clientY, glyphs.map((g) => g.mesh));
    if (!h) return;
    const i = glyphs.findIndex((g) => g.mesh === h.object);
    const time = now / 1000;
    turn(glyphs[i], time);
    if (glyphs[i - 1]) turn(glyphs[i - 1], time, 0.05, true);
    if (glyphs[i + 1]) turn(glyphs[i + 1], time, 0.05, true);
    wake();
  };
  const pcancel = () => {
    press = null;
  };
  const pup = (ev: PointerEvent) => {
    const d = press;
    press = null;
    if (!d || d.id !== ev.pointerId || d.caught || holding || leaving || departing || rise < 0.9 || ev.target !== canvas) return;
    if (!isTap(Math.max(d.far, Math.hypot(ev.clientX - d.x0, ev.clientY - d.y0)), 0, ev.timeStamp - d.at)) return;
    const now = performance.now() / 1000;
    wake();
    const tops = slabs.map((s) => s.top).filter((m): m is THREE.Mesh => !!m && m.visible);
    for (const m of tops) m.geometry.computeBoundingSphere();
    const h = hit(ev.clientX, ev.clientY, [...glyphs.map((g) => g.mesh), ...tops]);
    const s = h ? slabs.find((x) => x.top === h.object) : undefined;
    if (s?.b.href) {
      // The tile lifts toward the camera as the world hands over to the page it links to (`depart`), or as a post opens
      // over the world (`hold`). The letters keep still: the world is to be found as it was when the post closes.
      lift.raise(s, now);
      onLink(s.b.href, s.b.title, ev.pointerType);
      return;
    }
    wave(now);
    if (!s) return;
    // Any other panel hinges up 55deg about its bottom edge, or back down.
    s.tiltFrom = s.tilt;
    s.tiltTo = s.tiltTo > 0 ? 0 : THREE.MathUtils.degToRad(55);
    s.tiltAt = now;
    s.tiltRow = cur;
  };
  window.addEventListener('keydown', onKey);
  canvas.addEventListener('wheel', onWheel, { passive: false });
  canvas.addEventListener('pointerdown', pdown);
  window.addEventListener('pointermove', pmove);
  window.addEventListener('pointerup', pup);
  window.addEventListener('pointercancel', pcancel);

  // ---- Growing -----------------------------------------------------------------------------------------------------
  // `extend` adds a page's next blocks; past CAP blocks held, the lowest go once they are more than BEHIND windows
  // behind the camera (the bend shows less than that behind it), with the solids and cubes beside them.
  const prune = <T>(list: T[], gone: Set<unknown>) => {
    let w = 0;
    for (const x of list) if (!gone.has(x)) list[w++] = x;
    list.length = w;
  };
  // The camera row before which `trim` has nothing to take: the lowest block it left, plus BEHIND windows. It runs on
  // every state tick, so it does not filter and sort the whole list again until the camera gets there or `extend`
  // adds blocks (which resets this).
  let trimAt = -Infinity;
  /** Farther than the camera can see on the sheet, whichever way it looks. */
  const FAR = Math.hypot(T + 0.6 * H, 2.5 * VW);
  const trim = () => {
    if (built.length <= CAP || curRow <= trimAt) return;
    const behind = curRow - BEHIND * H;
    const far: Built[] = [];
    let low = Infinity;
    for (const bl of built) {
      // Behind on the page, and far from the camera on the sheet too, as the path may come back beside it.
      const t = walk.holding(bl.b.y + bl.b.h / 2);
      const away = !t || Math.hypot((t.x0 + t.x1) / 2 + t.dx - cam.x, (t.y0 + t.y1) / 2 + t.dr - cam.r) > FAR;
      if (bl.row < behind && away) far.push(bl);
      else low = Math.min(low, bl.row);
    }
    trimAt = low + BEHIND * H;
    const out = far.sort((a, b) => a.row - b.row).slice(0, built.length - CAP);
    if (!out.length) return;
    droppedTo = Math.max(droppedTo, out[out.length - 1].row);
    const gone = new Set<unknown>();
    const droppedArc = walk.arcOf(droppedTo);
    for (const h of [...out, ...decor.filter((d) => d.row < droppedArc)]) {
      for (const o of h.objs) scene.remove(o);
      for (const d of h.parts) {
        d.dispose();
        gone.add(d);
      }
      for (const x of [h, ...h.rigids, h.cube]) gone.add(x);
    }
    for (const bl of out) for (const x of [...bl.bents, ...bl.glyphs, ...bl.shadows, bl.slab, bl.heading]) gone.add(x);
    for (const list of [built, decor, bents, rigids, glyphs, letterShadows, letterInk, slabs, labelled, headings, cubes] as unknown[][]) prune(list, gone);
    for (const bl of out) bl.paint = undefined;
    bounds();
    target = Math.max(target, walk.arcOf(rowMin));
  };

  // ---- The loop ----------------------------------------------------------------------------------------------------
  /** The next frame asked for (0: none; RUNNING while a frame runs). */
  let raf = 0;
  const RUNNING = -1;
  let last = performance.now();
  let stateAt = 0;
  let lastE = -1;
  let lastSheet = NaN;
  let lastFade = -1;
  let waved = false;
  let frames = 0;
  const watch = new FrameWatch();
  const gpu = new GpuWatch(renderer.getContext() as WebGL2RenderingContext);
  /** A step down of the pixel ratio decided at the end of a frame, made at the start of the next, before it draws. */
  let stepTo: number | null = null;
  // At rest the loop stops (REST_STOPS): once nothing has moved for REST_S (no input, the camera at its target, no
  // spring, fling, tilt, lift or turn), the decoration's own motion (the floor's pulses, the solids turning and bobbing,
  // the rolling cubes) has eased to a stop over that second on its own clock (`decorT`), and the loop stops drawing.
  // Any input or change wakes it (`wake`) from where it stopped, so nothing jumps; the decoration eases back in.
  let decorT = 0;
  /** How far the decoration is moving, 0 to 1 (eased): down over REST_S at rest, back up over DECOR_WAKE_S. */
  let decorQ = 1;
  /** How long the world has been at rest, in s. */
  let restS = 0;
  /** How opaque the world is over the flat page (`--world-in` on the layer, world.css): the two cross while the sheet is flat. */
  const showFade = (fade: number) => {
    if (fade === lastFade) return;
    lastFade = fade;
    host.style.setProperty('--world-in', fade.toFixed(4));
  };
  let lastInk = -1;
  /**
   * How much of the faces' text and pictures shows (`faceMaterial`), and of the letters: after the world has covered the
   * page's text and before it uncovers it, so the two are never seen together (bend.ts `inkOf`). Written to the layer
   * as `--world-ink` too, for a look at the crossing from outside.
   */
  const showInk = (ink: number) => {
    if (ink === lastInk) return;
    lastInk = ink;
    faceU.uInk.value = ink;
    for (const m of letterInk) {
      m.visible = ink > 0;
      m.opacity = ink;
      m.alphaTest = 0.5 * Math.max(ink, 0.02);
    }
    host.style.setProperty('--world-ink', ink.toFixed(4));
  };
  let lastHover = '';
  /**
   * How far the shell's sidebar hovers over the world (`--world-hover` on `beside`, world.css): it follows the bend, so
   * it lifts off as the page bends and settles as it unbends; flat, the property is gone and the sidebar is as it was.
   * `--world-lift` is how far its shadow has moved out: with the hover, or at once in Still, where nothing slides and
   * the slab only fades.
   */
  const showHover = (hover: number, lifted = false) => {
    const v = hover > 0 && hover.toFixed(4) !== '0.0000' ? hover.toFixed(4) : '';
    const key = v && lifted ? v + '!' : v;
    if (key === lastHover) return;
    lastHover = key;
    for (const el of beside) {
      if (v) {
        el.style.setProperty('--world-hover', v);
        el.style.setProperty('--world-lift', lifted ? '1' : v);
      } else {
        el.style.removeProperty('--world-hover');
        el.style.removeProperty('--world-lift');
      }
    }
  };
  /** Hidden and still: the loop stops, and the next `take` or `open` starts it again. */
  const stop = () => {
    if (raf > 0) cancelAnimationFrame(raf);
    raf = 0;
    live = false;
    gesture.halt();
    showFade(0);
    showInk(0);
    showHover(0);
  };

  /** What the bents were last laid for: at rest, with none of it changed, they are not laid again. */
  const laid = { cur: NaN, e: NaN, riseQ: NaN, wf: NaN };
  const frame = (nowMs: number) => {
    raf = 0;
    if (disposed || !live) return;
    // While a frame runs, input it causes (`go`) does not ask for another: the frame asks for the next itself. A frame
    // that throws leaves the loop stopped, not stuck: the next input wakes it.
    raf = RUNNING;
    try {
      step(nowMs);
    } finally {
      if (raf === RUNNING) raf = 0;
    }
  };
  const step = (nowMs: number) => {
    const workFrom = performance.now();
    // The overlay still settling the flat page under the layer keeps the loop running.
    const settlingFlat = onFrame?.() === true;
    // A step down of the pixel ratio decided last frame is made before this one draws, so no frame is drawn and then
    // cleared by the resize.
    const stepped = stepTo !== null;
    if (stepTo !== null) {
      setRatio(stepTo);
      stepTo = null;
    }
    const gpuSlow = gpu.slow(workFrom);
    // The first frame shown is the flat page as it was, whatever input came before it (a finger's first moves can
    // arrive together): nothing moves until the next.
    const dt = frames++ === 0 ? 0 : clamp((nowMs - last) / 1000, 0, 0.05);
    last = nowMs;
    const time = nowMs / 1000;

    // A fling carries the track on (touch.ts). At either end (flat, where the world hands back, or the page's end) it is
    // spent: it never carries on past the hand-back into the flat page, nor bounces off it.
    if (fling.active) {
      if (leaving || departing) fling.stop();
      else
        gesture.carry(
          dt,
          still ? target : track,
          (d) => {
            go(d, true);
            return still ? target : track;
          },
          !still,
        );
    }

    if (still) {
      stillFade = clamp(stillFade + ((leaving ? -1 : 1) * dt) / STILL_FADE, 0, 1);
    } else if (drive === 'time') {
      p = clamp(p + (dir * dt) / DURATION, 0, 1);
      // Opened on the clock: from here scrolling takes the bend, and scrolling back up can undo it.
      if (p >= 1 && !leaving) {
        drive = 'scroll';
        pT = 1;
        pv = 0;
      }
    } else {
      // Undoing the bend waits while the page glides back to where it was taken, so the page is flat again there.
      const to = pT < p && target <= anchor + 0.5 && cur - target > 2 ? p : pT;
      [p, pv] = spring(p, pv, to, pw, dt);
      if (Math.abs(p - to) < 1e-4 && Math.abs(pv) < 1e-3) {
        p = to;
        pv = 0;
      }
      p = clamp(p, 0, 1);
    }
    e = easeInOutCubic(p);
    riseQ = clamp((p - RISE_AT) / (1 - RISE_AT), 0, 1);
    rise = easeOutCubic(riseQ);
    if (leaving && (still ? stillFade <= 0 : p <= 0)) {
      const done = leaving;
      leaving = null;
      stop();
      done();
      return;
    }
    // Nearly flat on the way back (scrolled up, or closing): the camera holds its row, and the flat page goes to that
    // place while the world still covers it, so the two match as they cross.
    const backing = leaving ? true : drive === 'scroll' && pT < p;
    if (!nearFlat && backing && (still ? stillFade < 1 : p < 2 * FADE_TO)) {
      nearFlat = true;
      target = cur;
      onNearFlat?.(curRow);
    } else if (!leaving && !still && p >= 2 * FADE_TO) nearFlat = false;
    if (drive === 'scroll' && !leaving && !still && p <= 0 && pT <= 0) {
      stop();
      onFlat?.(curRow);
      return;
    }
    let [fade, ink] = still ? stillFadeOf(stillFade) : [fadeOf(p), inkOf(p)];
    // The sidebar hovers as far as the page is bent; with no bend (reduced motion, Still), as far as the world is in.
    let hover = still ? fade : e;
    if (departing) {
      // The world's text goes first, then its blank tiles, so the next page's text comes in under no other.
      departing.f = clamp(departing.f + dt / DEPART_FOR, 0, 1);
      ink *= 1 - smooth(0, 0.45, departing.f);
      fade *= 1 - smooth(0.45, 1, departing.f);
      hover *= 1 - smooth(0.45, 1, departing.f);
      if (departing.f >= 1) {
        const { done } = departing;
        departing = null;
        stop();
        done();
        return;
      }
    }
    showFade(fade);
    showInk(ink);
    showHover(hover, still);
    if (e !== lastE) {
      buildBend(e);
      floor.relay(e);
      lastE = e;
      lastSheet = NaN;
    }
    if (!waved && rise >= 1) {
      waved = true;
      wave(time);
    }

    // The reader stopped inside the fade, where the world is a see-through layer of blank tiles over the page: the bend
    // settles out of it, back to flat or on to full (bend.ts `settleDelta`).
    if (drive === 'scroll' && !holding && !leaving && !departing && !still && !press) {
      const d = gesture.settle(nowMs, track);
      if (d) go(d);
    }

    cur += (target - cur) * (1 - Math.exp((-dt * 6.93) / smoothFor));
    if (Math.abs(target - cur) < 0.25) cur = target;
    // Tiles are laid LAY_AHEAD windows past the camera and where it is going.
    const ahead = walk.rowAt(Math.max(cur, target)) + LAY_AHEAD * H;
    if (ahead > layTo) {
      feed(ahead + 2 * H);
      jobs.push(addDecor);
      schedule();
    }
    const wfWas = wf;
    wf = leaving && !still ? smooth(0.3, 1, e) : 1;
    follow();
    if (cur !== lastSheet || wf !== wfWas) {
      sheet.relay(e);
      lastSheet = cur;
    }
    for (const s of slabs) {
      if (s.tilt > 0 && s.tiltAt < 0 && s.tiltTo > 0 && Math.abs(cur - s.tiltRow) > 0.9 * H) {
        s.tiltFrom = s.tilt;
        s.tiltTo = 0;
        s.tiltAt = time;
      }
    }
    shadowMat.opacity = (1 - DARK) * rise;
    for (const m of letterShadows) m.opacity = (1 - DARK) * rise;
    // The floor's grid lies on the sheet: it moves and turns with the camera.
    floorU.uRow0.value = wf * cam.r + (1 - wf) * curRow;
    floorU.uLeft.value = VW / 2 + wf * cam.x;
    floorU.uYaw.value = wf * cam.yaw;
    floorU.uTime.value = decorT;
    // The floor's grid and pulses come in once the bend is well under way, after the sheet has lifted. Off the straight
    // start the sheet fades away, so the posts lie on the floor and its grid, and the grid comes up and follows the
    // heading (`uWander`).
    floorU.uFade.value = smooth(0.3, 0.8, p);
    const wander = cam.tilt * wf;
    floorU.uWander.value = wander;
    sheetU.uAlpha.value = 1 - wander;
    sheet.mesh.visible = wander < 1;

    applyCamera();
    // At rest nothing on the bend moves: the bents are laid again only when the camera, the bend, the rise or the walk
    // changed, or for a panel hinging or lifting.
    const moved = layDirty || cur !== laid.cur || e !== laid.e || riseQ !== laid.riseQ || wf !== laid.wf;
    if (moved) {
      layDirty = false;
      laid.cur = cur;
      laid.e = e;
      laid.riseQ = riseQ;
      laid.wf = wf;
    }
    for (const bt of bents) if (moved || (bt.block && (bt.block.tiltAt >= 0 || bt.block === lift.item))) relayBent(bt, time);
    // Settled back down: laid once more at no lift (above), then let go.
    if (lift.landed(time)) lift.clear();
    // At rest: nothing the reader moves, nothing settling, opening, closing, hinging, lifting or turning.
    const calm =
      REST_STOPS &&
      !moved &&
      !gesture.held &&
      !fling.active &&
      !leaving &&
      !departing &&
      !lift.moving(time) &&
      cur === target &&
      !settlingFlat &&
      (still ? stillFade >= 1 : drive === 'scroll' && p === pT && pv === 0 && settleDelta(track) === 0) &&
      !slabs.some((sl) => sl.tiltAt >= 0) &&
      !glyphs.some((g) => g.t0 >= 0);
    restS = calm ? restS + dt : 0;
    // A tile lifted for a post opening over the world, the post open, and the tile settling back: the decoration holds
    // still where it was, so the world is found exactly as it was once the post closes.
    const fixed = holding || (lift.item !== null && !departing);
    decorQ = fixed ? 0 : clamp(decorQ + (calm ? -dt / REST_S : dt / DECOR_WAKE_S), 0, 1);
    const decorDt = fixed ? 0 : dt * smooth(0, 1, decorQ);
    decorT += decorDt;
    for (const r of rigids) relayRigid(r, decorT);
    turnGlyphs(time);
    rollCubes(decorT, decorDt);
    gpu.begin();
    draw();
    gpu.end(performance.now());
    drawInk();

    if (nowMs - stateAt > 150) {
      stateAt = nowMs;
      onState({ row: curRow, end: rowMax });
      trim();
    }
    // Frames whose own work keeps running long, or whose drawing the GPU lags on (`GpuWatch`), step the pixel ratio down
    // (budget.ts) at the start of the next frame, never up again while this world lives: the work in this frame, not
    // the time since the last one (a loop held at 30 Hz is not slow).
    if (frames > 2 && watch.frame(performance.now() - workFrom, gpuSlow)) stepTo = lowerRatio(dpr);
    // Wholly at rest, with the decoration stopped: the loop stops until something wakes it, never on a frame that
    // stepped the pixel ratio or with a step to make. Under a post, at once.
    if (calm && (holding || restS >= REST_S) && decorQ <= 0 && !stepped && stepTo === null) {
      raf = 0;
      onState({ row: curRow, end: rowMax });
      return;
    }
    raf = document.hidden ? 0 : requestAnimationFrame(frame);
  };
  /** Input or a change while the loop is stopped at rest: it runs again from where it stopped. */
  const wake = () => {
    if (raf || disposed || !live || document.hidden) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };
  // Backgrounded, the loop just pauses; coming back to a lost context goes flat (`onLostCtx`) rather than drawing.
  const onVis = () => {
    if (!document.hidden && !lost && !disposed && renderer.getContext().isContextLost()) {
      onLostCtx(new Event('webglcontextlost'));
      return;
    }
    if (!document.hidden && !raf && !disposed && live) {
      last = performance.now();
      raf = requestAnimationFrame(frame);
    }
  };
  document.addEventListener('visibilitychange', onVis);

  // Once every block is built: upload every face, then compile the shaders off the main thread where the browser can
  // (`compileAsync`), so the first frame shown draws with nothing left to prepare. The scene's objects are compiled a
  // few at a time, each slice its own job, against a stand-in scene with the world's fog (the world has no lights), so
  // no one task prepares every material; a phone at a quarter of a desktop's speed stays under 50 ms a task.
  const ready = new Promise<void>((resolve, reject) => {
    failed = reject;
    jobs.push(() => {
      for (const bl of built) for (const part of bl.parts) if (part instanceof THREE.Texture) jobs.push(() => renderer.initTexture(part));
      jobs.push(() => {
        applyCamera();
        const stand = new THREE.Scene();
        stand.fog = fog;
        const objs = [...scene.children];
        const waits: Promise<unknown>[] = [];
        let i = 0;
        const slice = () => {
          const until = performance.now() + SLICE_MS;
          do waits.push(renderer.compileAsync(objs[i++], camera, stand));
          while (i < objs.length && performance.now() < until);
          if (i < objs.length) jobs.push(slice);
          else {
            void Promise.all(waits).then(() => {
              isReady = true;
              resolve();
            }, reject);
          }
        };
        if (objs.length) jobs.push(slice);
        else {
          isReady = true;
          resolve();
        }
      });
    });
    schedule();
  });

  /** Show the world flat at `view`: the shared start of `take` and `open`. */
  const show = (view: number): boolean => {
    if (disposed || !isReady || live || view < droppedTo + BEHIND * H) return false;
    // A path of its own from here: straight down past the bend for a viewport and a half, then wandering.
    const v0 = clamp(view, 0, L);
    reShift();
    pathStart = v0 + BEND_RANGE + 0.5 * H;
    path = makePath({ seed, start: pathStart, startBand: half, band, view: H, across });
    walk = makeWalk(path);
    layFrom = layTo = v0 - LAY_ABOVE * H;
    feed(v0 + LAY_AHEAD * H);
    // Decoration comes along the new path as far as the page goes.
    jobs.push(addDecor);
    schedule();
    bounds();
    cur = target = anchor = v0;
    wf = 1;
    follow();
    lastSheet = NaN;
    p = pv = pT = track = 0;
    e = rise = riseQ = 0;
    dir = 1;
    drive = 'scroll';
    still = false;
    stillFade = 0;
    nearFlat = false;
    leaving = null;
    lift.clear();
    holding = false;
    departing = null;
    waved = false;
    lastE = -1;
    live = true;
    glide = true;
    frames = 0;
    gesture.halt();
    showFade(0);
    showInk(0);
    last = performance.now();
    if (!raf && !document.hidden) raf = requestAnimationFrame(frame);
    return true;
  };

  // A resize within the window's orientation, on a desktop, changes the view, not the world: the renderer, the 2D layer
  // and the camera's aspect follow the layer's new size (its start edge follows the shell's sidebar, WorldOverlay), and
  // the 2D layer projects into it. A window that turns (a phone or tablet rotated, or portrait to landscape) is built
  // again for its new width instead (WorldOverlay `onTurn`).
  // On a phone the toolbar showing and hiding resizes the window many times a second: the renderer follows the layer
  // (and `visualViewport`) once it has been still for RESIZE_MS, so the camera holds steady through it.
  // The layer's box sets the view; the canvas runs on past it under the sidebar (`VX`, `CW`; `reShift`).
  const fit = (force = false) => {
    const w = Math.max(320, host.clientWidth);
    const h = Math.max(320, host.clientHeight);
    const box = host.getBoundingClientRect();
    const c = canvas.getBoundingClientRect();
    const vx = Math.max(0, Math.round(box.left - c.left));
    const cw = Math.max(w + vx, Math.round(c.width));
    if (!force && w === SW && h === SH && vx === VX && cw === CW) return;
    SW = w;
    SH = h;
    VX = vx;
    CW = cw;
    renderer.setSize(CW, SH, false);
    renderer.getDrawingBufferSize(floorU.uRes.value);
    ink.width = Math.round(CW * dpr);
    ink.height = Math.round(SH * dpr);
    camera.aspect = SW / SH;
    reShift();
    wake();
  };
  const setRatio = (next: number) => {
    dpr = next;
    renderer.setPixelRatio(dpr);
    fit(true);
  };
  const RESIZE_MS = coarse ? 150 : 0;
  let fitTimer = 0;
  const fitSoon = () => {
    if (!RESIZE_MS) return fit();
    window.clearTimeout(fitTimer);
    fitTimer = window.setTimeout(fit, RESIZE_MS);
  };
  const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => fitSoon());
  // The layer's box and the canvas's: the layer's start edge follows the sidebar, the canvas keeps the window.
  resized?.observe(canvas);
  resized?.observe(host);
  window.visualViewport?.addEventListener('resize', fitSoon);

  // The GPU's context lost (a phone backgrounded the tab, a GPU reset): the world goes at once and the flat page comes
  // back at the camera's place, quietly; it is built again only once the context is restored.
  let lost = false;
  const halt = (): number | false => {
    if (!live) return false;
    const row = curRow;
    // A close (Back) or a link's departure under way is cut short, not dropped: its `done` still runs, so the page is
    // marked or followed as it would have been.
    const closing = leaving;
    const going = departing;
    leaving = null;
    departing = null;
    stop();
    closing?.();
    going?.done();
    return row;
  };
  const onLostCtx = (ev: Event) => {
    ev.preventDefault();
    if (lost || disposed) return;
    lost = true;
    const row = halt();
    onLost?.(row === false ? -1 : row);
  };
  const onRestoredCtx = () => {
    if (!lost || disposed) return;
    lost = false;
    onRestored?.();
  };
  canvas.addEventListener('webglcontextlost', onLostCtx);
  canvas.addEventListener('webglcontextrestored', onRestoredCtx);

  // The theme changed while the world is open (Day to Night, a bought theme): every colour is read again and laid
  // on what is already built, faces redrawn and letters recoloured.
  const retheme = () => {
    const next = themeOf(host);
    if (next.key === t.key) return;
    Object.assign(t, { font: next.font, reading: next.reading, mono: next.mono, dir: next.dir, key: next.key });
    for (const k of ['paper', 'ink', 'muted', 'sheet', 'face', 'floor'] as const) t[k].copy(next[k]);
    background.copy(t.floor);
    fog.color.copy(t.floor);
    fogU.uFog.value.copy(t.floor);
    floorU.uLine.value.copy(t.ink);
    sheetU.uColor.value.copy(t.sheet);
    wallMat.color.copy(t.face);
    faceColour();
    sideMat.color.copy(t.face).multiplyScalar(DARK);
    for (const m of [outlineMat, lineMat, faintMat]) m.color.copy(t.ink);
    letterTop.copy(t.ink);
    letterWall.copy(t.ink).lerp(t.sheet, 0.37).multiplyScalar(0.85);
    // Faces are redrawn a few at a time between frames (a block let go meanwhile has no `paint` left); letters are
    // recoloured in place at once. Hidden, each face is uploaded as it is redrawn.
    for (const bl of built) {
      jobs.push(() => {
        bl.paint?.();
        if (!live) for (const part of bl.parts) if (part instanceof THREE.Texture) renderer.initTexture(part);
      });
    }
    schedule();
    wake();
  };
  const themed = new MutationObserver(retheme);
  themed.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });

  return {
    extend(blocks, length) {
      if (disposed) return;
      // Laid along the path at once; built between frames, a few blocks at a time, so a feed's next page never stalls
      // the world.
      const more = blocks.map(rectOf);
      for (const r of more) insertByRow(rects, r);
      // Laid now where the walk already reaches; past it, as the camera comes (`feed`).
      const now = more.filter((r) => r.y0 >= layFrom && r.y0 < layTo);
      if (now.length) {
        walk.add(now);
        if (layTo < Infinity) layArc = walk.arcOf(layTo);
        layDirty = true;
      }
      for (const b of blocks) jobs.push(build(b));
      jobs.push(() => {
        trimAt = -Infinity;
        if (length > L) {
          L = length;
          extentEnd = L + H;
          addDecor();
        }
        bounds();
        trim();
      });
      schedule();
    },
    ready,
    take: show,
    open(view, reduced) {
      if (!show(view)) return false;
      drive = 'time';
      pT = 1;
      // Opened on the clock, the page stays where it is: the track starts at the full bend with the page not glided,
      // so scrolling back up to flat undoes the bend with the page still and ends at the row it opened at.
      track = BEND_RANGE;
      glide = false;
      if (reduced) {
        still = true;
        p = 1;
      }
      return true;
    },
    scroll(delta, fine) {
      fling.stop();
      smoothFor = fine ? 0.1 : 0.75;
      go(delta, fine);
    },
    drag,
    release(ms, cancelled = false) {
      if (holding) return;
      const cancel = cancelled || !live || !!leaving || !!departing;
      gesture.release(ms, cancel);
      if (!cancel) smoothFor = 0.1;
      wake();
    },
    grab() {
      if (holding) return;
      gesture.grab(Math.abs(target - cur) > 2);
      wake();
    },
    halt,
    leave(done) {
      if (leaving) return;
      if (!live) return done();
      leaving = done;
      dir = -1;
      drive = 'time';
      wake();
    },
    depart(done) {
      if (!live || disposed) return done();
      departing ??= { done, f: 0 };
      wake();
    },
    hold() {
      holding = true;
      press = null;
      gesture.halt();
      // A glide still under way (a wheel notch's, a fling's) stops where the camera is: nothing moves under the post,
      // and the world is found where the reader left it. Its track follows, so the next scroll goes on from here.
      if (cur !== target) {
        target = cur;
        if (p >= 1) track = Math.max(BEND_RANGE, trackOf(cur - anchor, BEND_RANGE, glide));
      }
      if (drive === 'scroll') {
        pT = p;
        pv = 0;
      }
      wake();
    },
    drop(gone) {
      if (disposed) return;
      dropped.push(gone);
      const out = built.filter((bl) => gone(bl.b));
      if (!out.length) return;
      const away = new Set<unknown>();
      for (const bl of out) {
        for (const o of bl.objs) scene.remove(o);
        for (const d of bl.parts) {
          d.dispose();
          away.add(d);
        }
        for (const x of [bl, ...bl.rigids, ...bl.bents, ...bl.glyphs, ...bl.shadows, bl.slab, bl.heading]) away.add(x);
        if (bl.slab && lift.item === bl.slab) lift.clear();
        bl.paint = undefined;
      }
      for (const list of [built, bents, rigids, glyphs, letterShadows, letterInk, slabs, labelled, headings] as unknown[][]) prune(list, away);
      layDirty = true;
      wake();
    },
    unhold() {
      if (!holding) return;
      holding = false;
      lift.lower(performance.now() / 1000);
      wake();
    },
    dispose() {
      disposed = true;
      live = false;
      cancelPump?.();
      if (raf > 0) cancelAnimationFrame(raf);
      window.clearTimeout(fitTimer);
      resized?.disconnect();
      window.visualViewport?.removeEventListener('resize', fitSoon);
      canvas.removeEventListener('webglcontextlost', onLostCtx);
      canvas.removeEventListener('webglcontextrestored', onRestoredCtx);
      themed.disconnect();
      releaseRedraw();
      showHover(0);
      document.removeEventListener('visibilitychange', onVis);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointermove', pmove);
      window.removeEventListener('pointerup', pup);
      window.removeEventListener('pointercancel', pcancel);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('pointerdown', pdown);
      for (const d of disposables) d.dispose();
      for (const h of [...built, ...decor]) for (const d of h.parts) d.dispose();
      gpu.dispose();
      renderer.dispose();
    },
  };
}
