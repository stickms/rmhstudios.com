/**
 * The world's renderer (docs/world.md): three.js over one canvas, loaded only when the world opens. The page becomes a
 * road: its column is a long sheet in the page's own ground colour, bent sideways and rising to the horizon over a dark
 * floor, with its blocks lying on it as thin slabs faced with their words and pictures, its title and headings standing
 * up as extruded letters, and its distance ticked off along both edges. Scrolling (the wheel, a drag, the arrow keys)
 * moves the camera along the road; nothing is played.
 *
 * Its frame loop runs only while the world is open and the tab is visible, and stops on `dispose()` (the rAF
 * allowlist, lib/__tests__/raf-loop-allowlist.test.ts).
 */
import * as THREE from 'three';
import { clamp } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import type { WorldBlock, WorldPage } from './page';

export interface WorldLabels {
  /** Already translated, with `{{name}}` slots. */
  pageWidth: string;
  pageLength: string;
  wordsAxis: string;
}

export interface WorldState {
  /** How far along the road the camera is, 0 to 1. */
  progress: number;
}

export interface World {
  dispose(): void;
}

const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{\{(\w+)\}\}/g, (_, k) => String(v[k] ?? ''));
const smooth = (x: number) => {
  const k = clamp(x, 0, 1);
  return k * k * (3 - 2 * k);
};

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

/**
 * The theme read into the world's four colours. `paper` is the road (the page's ground), `ink` the words on it,
 * `floor` the dark space the road runs over and `lite` the lines and notes drawn on the floor. A light theme keeps its
 * own ground for the road and darkens it for the floor; a dark theme lifts its ground a little for the road.
 */
function themeColors(host: HTMLElement) {
  const cs = getComputedStyle(host);
  const bg = cssColor(cs.getPropertyValue('--site-bg').trim() || cs.backgroundColor);
  const ink = cssColor(cs.getPropertyValue('--site-text').trim() || cs.color);
  const black = new THREE.Color(0, 0, 0);
  const light = bg.r * 0.2126 + bg.g * 0.7152 + bg.b * 0.0722 > 0.4;
  const paper = light ? bg.clone() : bg.clone().lerp(ink, 0.12);
  const floor = light ? bg.clone().lerp(black, 0.975) : bg.clone().lerp(black, 0.6);
  const lite = light ? bg.clone() : ink.clone();
  return {
    paper,
    ink,
    floor,
    lite,
    /** A step from the road's colour toward its ink. */
    mix: (k: number) => paper.clone().lerp(ink, k),
    /** A step from the floor toward its lines. */
    dim: (k: number) => floor.clone().lerp(lite, k),
    font: cs.getPropertyValue('--site-font-sans').trim() || 'sans-serif',
    mono: cs.getPropertyValue('--site-font-mono').trim() || 'monospace',
    dir: (document.documentElement.dir || 'ltr') as CanvasDirection,
  };
}
type Theme = ReturnType<typeof themeColors>;

/** A three.js colour (linear) as a CSS colour (sRGB), for the canvases and the overlay's notes. */
const rgba = (c: THREE.Color, a = 1) => {
  const o = { r: 0, g: 0, b: 0 };
  c.getRGB(o, THREE.SRGBColorSpace);
  return `rgba(${Math.round(o.r * 255)},${Math.round(o.g * 255)},${Math.round(o.b * 255)},${a})`;
};

function wrap(g: CanvasRenderingContext2D, text: string, x: number, y: number, maxW: number, lineH: number, maxLines: number) {
  let line = '';
  let n = 0;
  for (const w of text.split(' ')) {
    const next = line ? `${line} ${w}` : w;
    if (g.measureText(next).width > maxW && line) {
      g.fillText(line, x, y + n * lineH);
      line = w;
      n++;
      if (n >= maxLines) return n;
    } else {
      line = next;
    }
  }
  if (line && n < maxLines) {
    g.fillText(line, x, y + n * lineH);
    n++;
  }
  return n;
}

/** A block's face: the panel, its title and text, and its picture when the picture allows being read. */
function blockTexture(b: WorldBlock, t: Theme, anisotropy: number): THREE.CanvasTexture {
  const scale = Math.min(1.5, 768 / b.w, 768 / b.h);
  const cw = Math.max(32, Math.round(b.w * scale));
  const ch = Math.max(16, Math.round(b.h * scale));
  const c = document.createElement('canvas');
  c.width = cw;
  c.height = ch;
  const g = c.getContext('2d')!;
  g.direction = t.dir;
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = anisotropy;
  const draw = (img?: HTMLImageElement) => {
    g.fillStyle = rgba(t.mix(0.05));
    g.fillRect(0, 0, cw, ch);
    g.strokeStyle = rgba(t.ink, 0.22);
    g.lineWidth = 1;
    g.strokeRect(0.5, 0.5, cw - 1, ch - 1);
    let textW = cw - 20;
    if (img) {
      const iw = b.kind === 'media' ? cw : cw * 0.42;
      const ratio = Math.max(iw / img.naturalWidth, ch / img.naturalHeight);
      const sw = iw / ratio;
      const sh = ch / ratio;
      g.drawImage(img, (img.naturalWidth - sw) / 2, (img.naturalHeight - sh) / 2, sw, sh, cw - iw, 0, iw, ch);
      textW = cw - iw - 20;
    }
    if (textW > 40) {
      const size = Math.max(10, Math.round(15 * scale));
      const x = t.dir === 'rtl' ? cw - 10 : 10;
      g.textAlign = 'start';
      g.fillStyle = rgba(t.ink);
      g.textBaseline = 'top';
      g.font = `600 ${size}px ${t.font}`;
      const used = wrap(g, b.title, x, 10, textW, size * 1.25, 2);
      const small = Math.max(9, size - 3);
      g.fillStyle = rgba(t.ink, 0.62);
      g.font = `400 ${small}px ${t.font}`;
      wrap(g, b.body, x, 14 + used * size * 1.25, textW, small * 1.35, Math.floor((ch - 24 - used * size * 1.25) / (small * 1.35)));
    }
    tex.needsUpdate = true;
  };
  draw();
  if (b.image) {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.decoding = 'async';
    img.onload = () => draw(img);
    img.src = b.image;
  }
  return tex;
}

/** Words in white on clear, fitted to `w` by `h` page pixels, for the extruded letters (tinted per layer). */
function letterTexture(text: string, w: number, h: number, t: Theme, weight = 700): { tex: THREE.CanvasTexture; h: number } {
  const scale = Math.min(2, 1600 / w);
  const cw = Math.round(w * scale);
  const c = document.createElement('canvas');
  const g = c.getContext('2d')!;
  let size = Math.max(12, Math.round(h * 0.82 * scale));
  g.font = `${weight} ${size}px ${t.font}`;
  const width = g.measureText(text).width;
  if (width > cw * 0.98) size = Math.max(12, Math.floor((size * cw * 0.98) / width));
  const ch = Math.ceil(size * 1.22);
  c.width = cw;
  c.height = ch;
  g.direction = t.dir;
  g.font = `${weight} ${size}px ${t.font}`;
  g.fillStyle = '#fff';
  g.textBaseline = 'middle';
  g.textAlign = 'start';
  g.fillText(text, t.dir === 'rtl' ? cw : 0, ch / 2, cw);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return { tex, h: ch / scale };
}

/** A line of text standing in the world, always facing the camera, its height in page pixels. */
function label(text: string, color: THREE.Color, font: string, height: number, opts: { alpha?: number; end?: boolean; underline?: boolean } = {}): THREE.Sprite {
  const size = 48;
  const c = document.createElement('canvas');
  const g = c.getContext('2d')!;
  g.font = `${font.includes('mono') ? 400 : 600} ${size}px ${font}`;
  const lines = text.split('\n');
  c.width = Math.ceil(Math.max(...lines.map((l) => g.measureText(l).width))) + 8;
  c.height = Math.ceil(size * 1.25 * lines.length + (opts.underline ? 14 : 0));
  g.font = `${font.includes('mono') ? 400 : 600} ${size}px ${font}`;
  g.fillStyle = rgba(color, opts.alpha ?? 1);
  g.textBaseline = 'top';
  lines.forEach((l, i) => g.fillText(l, 4, i * size * 1.25));
  if (opts.underline) g.fillRect(4, c.height - 5, c.width - 8, 3);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, transparent: true, depthWrite: false, fog: true }));
  const k = height / size;
  s.scale.set(c.width * k, c.height * k, 1);
  s.center.set(opts.end ? 1 : 0, 0);
  return s;
}

/** How high a block's slab stands off the road, by what it is. */
const thickness = (b: WorldBlock) => (b.kind === 'media' ? 10 : b.kind === 'text' ? 6 : 3);

export function createWorld(canvas: HTMLCanvasElement, host: HTMLElement, page: WorldPage, labels: WorldLabels, onState: (s: WorldState) => void): World {
  const t = themeColors(host);
  host.style.setProperty('--world-lite', rgba(t.lite));
  const W = page.width;
  const L = page.length;
  const dpr = Math.min(window.devicePixelRatio || 1, matchMedia('(pointer: coarse)').matches ? 1.5 : 1.75);
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: dpr < 1.5, powerPreference: 'high-performance' });
  renderer.setPixelRatio(dpr);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  const aniso = Math.min(8, renderer.capabilities.getMaxAnisotropy());

  const scene = new THREE.Scene();
  scene.background = t.floor;
  scene.fog = new THREE.Fog(t.floor, 2600, 11000);
  const camera = new THREE.PerspectiveCamera(50, 1, 4, 30000);
  scene.add(new THREE.HemisphereLight(0xffffff, t.floor, 0.9));
  const sun = new THREE.DirectionalLight(0xffffff, 0.9);
  sun.position.set(-0.5, 1, 0.3);
  scene.add(sun);

  const disposables: { dispose(): void }[] = [];
  const keep = <T extends { dispose(): void }>(d: T) => {
    disposables.push(d);
    return d;
  };

  // The road. `u` runs across the column (0 at its middle), `s` down the page (0 at the column's top). The road bends
  // gently sideways, its edges curl up a little like a half-pipe, and its far end rises toward the horizon.
  const S0 = -760;
  const S1 = L + 1000;
  const bend = (s: number) => W * 0.5 * Math.sin(Math.max(0, s) / 3400) * smooth(s / 2000);
  const riseFrom = Math.max(1200, L * 0.4);
  const rise = (s: number) => {
    const k = Math.max(0, s - riseFrom) / Math.max(1, S1 - riseFrom);
    return k * k * Math.min(2600, 600 + L * 0.3);
  };
  const pipe = (u: number) => {
    const k = Math.min(1, Math.abs((2 * u) / W));
    return 64 * k ** 4;
  };
  const P = (u: number, s: number, out = new THREE.Vector3()) => out.set(u + bend(s), rise(s) + pipe(u), -s);
  const pa = new THREE.Vector3();
  const pb = new THREE.Vector3();
  const du = new THREE.Vector3();
  const ds = new THREE.Vector3();
  /** The point `lift` page pixels above the road at (u, s), along the road's normal there. */
  const on = (u: number, s: number, lift = 0, out = new THREE.Vector3()) => {
    du.subVectors(P(u + 2, s, pa), P(u - 2, s, pb));
    ds.subVectors(P(u, s + 2, pa), P(u, s - 2, pb));
    const n = du.cross(ds).normalize();
    if (n.y < 0) n.negate();
    return P(u, s, out).addScaledVector(n, lift);
  };
  /**
   * Bend a flat geometry (x across, y down the page, z off the surface) onto the road, its middle at (cu, cs), its front
   * facing up. A canvas texture on it has its top away from the camera, like words painted on a road, so it reads the
   * right way up as the camera travels down the page.
   */
  const bendOnto = (geo: THREE.BufferGeometry, cu: number, cs: number, lift: number) => {
    const pos = geo.getAttribute('position') as THREE.BufferAttribute;
    const v = new THREE.Vector3();
    for (let i = 0; i < pos.count; i++) {
      on(cu + pos.getX(i), cs + pos.getY(i), lift + pos.getZ(i), v);
      pos.setXYZ(i, v.x, v.y, v.z);
    }
    pos.needsUpdate = true;
    geo.computeBoundingSphere();
    return geo;
  };
  /** A line along points on the road. */
  const lineOn = (pts: THREE.Vector3[], mat: THREE.LineBasicMaterial) => {
    const g = keep(new THREE.BufferGeometry().setFromPoints(pts));
    const line = new THREE.Line(g, mat);
    scene.add(line);
    return line;
  };

  const FLOOR = -90;
  const midZ = -(S0 + S1) / 2;

  // The floor: dark, a grid every 200px, and wide rings on either side of the road.
  {
    const span = W + 14000;
    const len = S1 - S0 + 14000;
    const floor = new THREE.Mesh(keep(new THREE.PlaneGeometry(span, len)), keep(new THREE.MeshBasicMaterial({ color: t.floor })));
    floor.rotation.x = -Math.PI / 2;
    floor.position.set(0, FLOOR - 1, midZ);
    scene.add(floor);
    const pts: number[] = [];
    const x0 = -span / 2;
    const z0 = midZ - len / 2;
    for (let x = x0; x <= -x0; x += 200) pts.push(x, FLOOR, z0, x, FLOOR, z0 + len);
    for (let z = z0; z <= z0 + len; z += 200) pts.push(x0, FLOOR, z, -x0, FLOOR, z);
    const g = keep(new THREE.BufferGeometry());
    g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
    scene.add(new THREE.LineSegments(g, keep(new THREE.LineBasicMaterial({ color: t.dim(0.1) }))));
    const ringMat = keep(new THREE.LineBasicMaterial({ color: t.dim(0.3) }));
    const circle = keep(new THREE.BufferGeometry().setFromPoints(new THREE.EllipseCurve(0, 0, 1, 1, 0, Math.PI * 2).getPoints(128)));
    for (const side of [-1, 1]) {
      for (const at of [0.12, 0.62]) {
        const s = L * at;
        for (let r = 500; r <= 2300; r += 300) {
          const ring = new THREE.LineLoop(circle, ringMat);
          ring.rotation.x = -Math.PI / 2;
          ring.scale.setScalar(r);
          ring.position.set(bend(s) + side * (W / 2 + 1900), FLOOR, -s);
          scene.add(ring);
        }
      }
    }
  }

  // The road itself, its edges, and its distance ticked every 500px up both sides.
  {
    const geo = keep(new THREE.PlaneGeometry(W, S1 - S0, 24, Math.ceil((S1 - S0) / 40)));
    bendOnto(geo, 0, (S0 + S1) / 2, 0);
    geo.computeVertexNormals();
    const road = new THREE.Mesh(geo, keep(new THREE.MeshLambertMaterial({ color: t.paper.clone().multiplyScalar(0.55), emissive: t.paper.clone().multiplyScalar(0.55), side: THREE.DoubleSide })));
    scene.add(road);
    const edgeMat = keep(new THREE.LineBasicMaterial({ color: t.mix(0.35) }));
    for (const side of [-1, 1]) {
      const pts: THREE.Vector3[] = [];
      for (let s = S0; s <= S1; s += 40) pts.push(on((side * W) / 2, s, 0.8));
      lineOn(pts, edgeMat);
    }
    const tickMat = keep(new THREE.LineBasicMaterial({ color: t.dim(0.7) }));
    for (let d = 0; d <= L; d += 500) {
      for (const side of [-1, 1]) {
        lineOn([on((side * W) / 2, d, 1), on(side * (W / 2 + 34), d, 1)], tickMat);
        const s = label(String(d), t.lite, t.mono, 20, { alpha: 0.8, end: side < 0 });
        s.position.copy(on(side * (W / 2 + 44), d, 2));
        scene.add(s);
      }
    }
  }

  // Extruded letters: a stack of flat layers, the top one in the ink and the ones under it shaded, over a shadow.
  const extrude = (text: string, w: number, h: number, cu: number, cs: number, depth: number) => {
    const { tex, h: th } = letterTexture(text, w, h, t);
    keep(tex);
    const geo = keep(bendOnto(new THREE.PlaneGeometry(w, th, 1, Math.max(1, Math.ceil(th / 60))), cu, cs, 0));
    const layers = Math.max(6, Math.round(depth / 1.5));
    const n = new THREE.Vector3();
    on(cu, cs, 1, n).sub(on(cu, cs, 0));
    const shadow = new THREE.Mesh(geo, keep(new THREE.MeshBasicMaterial({ map: tex, color: 0x000000, transparent: true, opacity: 0.3, depthWrite: false })));
    shadow.position.set(depth * 0.6, 0.4, -depth * 0.9);
    scene.add(shadow);
    for (let i = 0; i <= layers; i++) {
      const top = i === layers;
      const mat = keep(new THREE.MeshBasicMaterial({ map: tex, color: top ? t.ink : t.mix(0.55 - 0.25 * (i / layers)), transparent: true, alphaTest: 0.45 }));
      const m = new THREE.Mesh(geo, mat);
      m.position.copy(n).multiplyScalar(1 + (depth * i) / layers);
      scene.add(m);
    }
  };

  // The page's title lies across the road before its first block, where the reader starts.
  if (page.title) extrude(page.title, W * 0.94, Math.min(300, W * 0.22), 0, -380, 28);

  // The blocks: thin slabs in the page's places with a shadow under each; a heading stands up as extruded letters.
  const outlineMat = keep(new THREE.LineBasicMaterial({ color: t.mix(0.3) }));
  const shadowMat = keep(new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.22, depthWrite: false }));
  for (const b of page.blocks) {
    const cu = b.x + b.w / 2 - W / 2;
    const cs = b.y + b.h / 2;
    if (b.kind === 'heading') {
      extrude(b.title, b.w, Math.max(36, Math.min(b.h, 140)), cu, cs, 16);
      continue;
    }
    const segs = Math.max(1, Math.ceil(b.h / 60));
    const lift = thickness(b);
    const shadow = new THREE.Mesh(keep(bendOnto(new THREE.PlaneGeometry(b.w, b.h, 1, segs), cu + lift, cs + lift * 1.6, 0.5)), shadowMat);
    scene.add(shadow);
    const face = new THREE.Mesh(keep(bendOnto(new THREE.PlaneGeometry(b.w, b.h, 1, segs), cu, cs, lift)), keep(new THREE.MeshBasicMaterial({ map: keep(blockTexture(b, t, aniso)) })));
    scene.add(face);
    const x0 = b.x - W / 2;
    const x1 = x0 + b.w;
    const rim: THREE.Vector3[] = [];
    for (let s = b.y; s < b.y + b.h; s += 60) rim.push(on(x0, s, lift + 0.4));
    for (let s = b.y + b.h; s > b.y; s -= 60) rim.push(on(x1, Math.min(s, b.y + b.h), lift + 0.4));
    rim.push(on(x1, b.y, lift + 0.4), on(x0, b.y, lift + 0.4));
    lineOn(rim, outlineMat);
  }

  // The index: a large label at the road's start edge for a post every so often, with a leader line to it.
  {
    const leader = keep(new THREE.LineBasicMaterial({ color: t.dim(0.75) }));
    let lastAt = -Infinity;
    for (const b of page.blocks) {
      if (b.kind === 'heading' || b.kind === 'link' || b.title.length < 4 || b.y - lastAt < 650) continue;
      lastAt = b.y;
      const s = b.y + 24;
      const title = b.title.length > 42 ? `${b.title.slice(0, 41)}…` : b.title;
      const tag = label(title, t.lite, t.font, 30, { end: true, underline: true });
      tag.position.copy(on(-W / 2 - 150, s, 18));
      scene.add(tag);
      lineOn([on(-W / 2 - 146, s, 18), on(-W / 2 - 40, s, 2), on(b.x - W / 2, s, thickness(b) + 1)], leader);
    }
  }

  // Beside the road: wireframe solids and notes in the floor's lines, measured in the page's pixels.
  const spinners: THREE.Object3D[] = [];
  {
    const wire = keep(new THREE.LineBasicMaterial({ color: t.dim(0.6) }));
    const dots = keep(new THREE.PointsMaterial({ color: t.dim(0.8), size: 5, sizeAttenuation: true }));
    const notes = [
      fill(labels.pageWidth, { width: W }),
      'κ = 1 / r',
      'y(s) = a · s²',
      fill(labels.pageLength, { length: L }),
      'x(s) = A · sin(s / λ)',
      'Δs = 500 px',
      'v = ds / dt',
      'θ = 12°',
    ];
    const edges = (g: THREE.BufferGeometry) => keep(new THREE.EdgesGeometry(keep(g)));
    const rand = mulberry32(7);
    for (let i = 0, s = 300; s < L + 600; i++, s += 760) {
      const side = i % 2 === 0 ? 1 : -1;
      const x = bend(s) + side * (W / 2 + 420 + rand() * 520);
      const z = -s;
      const kind = i % 6;
      let obj: THREE.Object3D;
      let note = '';
      if (kind === 0) {
        const size = 140 + Math.round(rand() * 80);
        obj = new THREE.LineSegments(edges(new THREE.BoxGeometry(size, size, size)), wire);
        obj.position.set(x, FLOOR + size, z);
        spinners.push(obj);
        note = `${size} px`;
      } else if (kind === 1) {
        obj = new THREE.LineSegments(edges(new THREE.TorusGeometry(120, 38, 10, 28)), wire);
        obj.position.set(x, FLOOR + 220, z);
        spinners.push(obj);
        note = 'r = 120 px';
      } else if (kind === 2) {
        const pts: number[] = [];
        for (let k = 0; k < 420; k++) {
          const a = rand() * Math.PI * 2;
          const r = 150 + (rand() - 0.5) * 60;
          pts.push(Math.cos(a) * r, (rand() - 0.5) * 30, Math.sin(a) * r);
        }
        const g = keep(new THREE.BufferGeometry());
        g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
        obj = new THREE.Points(g, dots);
        obj.position.set(x, FLOOR + 160, z);
        obj.rotation.x = 0.5;
        spinners.push(obj);
      } else if (kind === 3) {
        const w = 120 + Math.round(rand() * 100);
        const h = 260 + Math.round(rand() * 260);
        obj = new THREE.LineSegments(edges(new THREE.BoxGeometry(w, h, w, 1, Math.round(h / 60), 1)), wire);
        obj.position.set(x, FLOOR + h / 2, z);
        note = `h = ${h} px`;
      } else if (kind === 4) {
        obj = new THREE.LineSegments(edges(new THREE.IcosahedronGeometry(130, 1)), wire);
        obj.position.set(x, FLOOR + 230, z);
        spinners.push(obj);
      } else {
        // Three axes from a point on the floor.
        const g = keep(new THREE.BufferGeometry());
        g.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 220, 0, 0, 0, 0, 0, 0, 220, 0, 0, 0, 0, 0, 0, -220], 3));
        obj = new THREE.LineSegments(g, wire);
        obj.position.set(x, FLOOR, z);
        for (const [axis, px, py, pz] of [['x', 228, 0, 0], ['y', 0, 228, 0], ['z', 0, 0, -228]] as const) {
          const a = label(axis, t.lite, t.mono, 22, { alpha: 0.8 });
          a.position.set(x + px, FLOOR + py, z + pz);
          scene.add(a);
        }
      }
      scene.add(obj);
      const text = note ? `${note}\n${notes[i % notes.length]}` : notes[i % notes.length];
      const n = label(text, t.lite, t.mono, 20, { alpha: 0.85 });
      n.position.set(x + (side > 0 ? 160 : -160), FLOOR + 40, z + 40);
      n.center.set(side > 0 ? 0 : 1, 0);
      scene.add(n);
    }

    // The page's profile, standing beside its first stretch: the words in each block, plotted along the road.
    const prof = page.blocks.filter((b) => b.y < 2600);
    if (prof.length > 2) {
      const at = (s: number, v: number) => new THREE.Vector3(bend(s) - W / 2 - 900, FLOOR + v, -s);
      const axis = keep(new THREE.LineBasicMaterial({ color: t.dim(0.5) }));
      const end = Math.min(2600, Math.max(...prof.map((b) => b.y)));
      lineOn([at(0, 0), at(end, 0)], axis);
      lineOn([at(0, 0), at(0, 420)], axis);
      for (let d = 0; d <= end; d += 250) {
        lineOn([at(d, 0), at(d, -14)], axis);
        const tick = label(String(Math.round(d / 250) + 1).padStart(2, '0'), t.lite, t.mono, 16, { alpha: 0.7 });
        tick.position.copy(at(d, -40));
        scene.add(tick);
      }
      lineOn(prof.map((b) => at(b.y, 20 + Math.min(380, Math.sqrt(b.words) * 22))), keep(new THREE.LineBasicMaterial({ color: t.lite })));
      const name = label(labels.wordsAxis, t.lite, t.mono, 18, { alpha: 0.85 });
      name.position.copy(at(0, 440));
      scene.add(name);
    }
  }

  // The camera. `target` is where scrolling has asked to be along the road (in page pixels), `cur` follows it.
  const maxS = Math.max(0, L - 300);
  const startAt = clamp((page.view ?? 0) - 500, 0, maxS);
  let target = startAt;
  let cur = startAt;
  const camPos = new THREE.Vector3();
  const camLook = new THREE.Vector3();
  const v1 = new THREE.Vector3();
  const v2 = new THREE.Vector3();
  const travel = (s: number, pos: THREE.Vector3, look: THREE.Vector3) => {
    on(-W * 0.08, s - 620, 360, pos);
    on(0, s + 620, 0, look);
  };
  // Near the start the camera stands back over the first stretch, high and to the side; it comes down as the reader scrolls.
  const overviewPos = new THREE.Vector3(bend(0) + W * 0.8, 700 + W * 0.6, 1700);
  const overviewLook = on(0, Math.min(1300, L * 0.5));
  const place = (s: number, pos: THREE.Vector3, look: THREE.Vector3) => {
    travel(s, pos, look);
    const o = smooth(1 - s / 1500);
    pos.lerp(overviewPos, o);
    look.lerp(overviewLook, o);
  };
  // Opening flies from the flat page, seen straight down as it was, to the road.
  const view = clamp(page.view ?? 0, 0, L);
  const fromLook = on(0, view, 0);
  const fromPos = fromLook.clone();
  const upFrom = new THREE.Vector3(0, 0, -1);
  const upTo = new THREE.Vector3(0, 1, 0);
  let enter = 0;

  const resize = () => {
    const w = canvas.clientWidth || window.innerWidth;
    const h = canvas.clientHeight || window.innerHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.fov = w < h ? 68 : 50;
    camera.updateProjectionMatrix();
    // High enough above the page that its column fills the window's width, as it did on the page.
    const hf = 2 * Math.atan(Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2) * camera.aspect);
    fromPos.copy(fromLook).add(new THREE.Vector3(0, Math.max(w, W) / 2 / Math.tan(hf / 2), 0));
  };
  resize();
  const ro = new ResizeObserver(resize);
  ro.observe(canvas);

  const go = (delta: number) => {
    target = clamp(target + delta, 0, maxS);
  };
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    go(e.deltaY * (e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? window.innerHeight : 1) * 1.2);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const page = window.innerHeight * 0.9;
    const step: Record<string, number> = { ArrowDown: 160, ArrowUp: -160, PageDown: page, PageUp: -page, ' ': e.shiftKey ? -page : page };
    if (e.key in step) go(step[e.key]);
    else if (e.key === 'Home') target = 0;
    else if (e.key === 'End') target = maxS;
    else return;
    e.preventDefault();
  };
  let drag: { y: number; id: number } | null = null;
  const pdown = (e: PointerEvent) => {
    drag = { y: e.clientY, id: e.pointerId };
  };
  const pmove = (e: PointerEvent) => {
    if (!drag || drag.id !== e.pointerId) return;
    go((drag.y - e.clientY) * 2.4);
    drag.y = e.clientY;
  };
  const pup = () => {
    drag = null;
  };
  window.addEventListener('keydown', onKey);
  canvas.addEventListener('wheel', onWheel, { passive: false });
  canvas.addEventListener('pointerdown', pdown);
  window.addEventListener('pointermove', pmove);
  window.addEventListener('pointerup', pup);
  window.addEventListener('pointercancel', pup);

  let raf = 0;
  let last = performance.now();
  let stateAt = 0;
  let disposed = false;

  const frame = (now: number) => {
    raf = 0;
    if (disposed) return;
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    cur += (target - cur) * Math.min(1, dt * 4.5);
    place(cur, camPos, camLook);
    if (enter < 1) {
      enter = Math.min(1, enter + dt / 1.8);
      const e = enter < 0.5 ? 4 * enter ** 3 : 1 - (-2 * enter + 2) ** 3 / 2;
      camPos.copy(v1.copy(fromPos).lerp(camPos, e));
      camLook.copy(v2.copy(fromLook).lerp(camLook, e));
      camera.up.copy(upFrom).lerp(upTo, smooth(enter * 1.4)).normalize();
    } else {
      camera.up.copy(upTo);
    }
    for (const o of spinners) o.rotation.y += dt * 0.35;

    camera.position.copy(camPos);
    camera.lookAt(camLook);
    renderer.render(scene, camera);

    if (now - stateAt > 150) {
      stateAt = now;
      onState({ progress: maxS > 0 ? cur / maxS : 1 });
    }
    if (!document.hidden) raf = requestAnimationFrame(frame);
  };
  const onVis = () => {
    if (!document.hidden && !raf && !disposed) {
      last = performance.now();
      raf = requestAnimationFrame(frame);
    }
  };
  document.addEventListener('visibilitychange', onVis);
  raf = requestAnimationFrame(frame);

  return {
    dispose() {
      disposed = true;
      if (raf) cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVis);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointermove', pmove);
      window.removeEventListener('pointerup', pup);
      window.removeEventListener('pointercancel', pup);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('pointerdown', pdown);
      ro.disconnect();
      scene.traverse((o) => {
        if (o instanceof THREE.Sprite) {
          o.material.map?.dispose();
          o.material.dispose();
        }
      });
      for (const d of disposables) d.dispose();
      renderer.dispose();
    },
  };
}
