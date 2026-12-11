/**
 * Small surface textures, drawn once on a canvas at runtime so the scene downloads no image: brushed metal streaks,
 * painted wall panels with their seams, poured-resin floor speckle, a carbon twill and the soft disc that stands in for
 * a contact shadow. Data maps (roughness, bump) carry no colour space; colour maps are sRGB.
 */
import { CanvasTexture, LinearFilter, LinearMipmapLinearFilter, NoColorSpace, RepeatWrapping, SRGBColorSpace } from 'three';

/** The anisotropic filtering level of every texture drawn after this call (the stage sets it from its tier before it makes any). */
let aniso = 4;
export function setAnisotropy(n: number) {
  aniso = n;
}

/** Deterministic noise, so every visit and every screenshot draws the same surfaces. */
function rng(seed: number) {
  let s = seed >>> 0 || 1;
  return () => {
    s ^= s << 13;
    s >>>= 0;
    s ^= s >>> 17;
    s ^= s << 5;
    s >>>= 0;
    return s / 4294967296;
  };
}

function paint(size: number, draw: (g: CanvasRenderingContext2D, w: number, h: number) => void, srgb: boolean, repeat = true, h = size) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = h;
  const g = canvas.getContext('2d')!;
  draw(g, size, h);
  const tex = new CanvasTexture(canvas);
  tex.colorSpace = srgb ? SRGBColorSpace : NoColorSpace;
  if (repeat) tex.wrapS = tex.wrapT = RepeatWrapping;
  tex.anisotropy = aniso;
  tex.generateMipmaps = true;
  tex.minFilter = LinearMipmapLinearFilter;
  tex.magFilter = LinearFilter;
  return tex;
}

/** A tangent-space normal map from a greyscale canvas (white is high), wrapping at the edges so it tiles. */
function normalFrom(src: HTMLCanvasElement, strength: number) {
  const w = src.width;
  const h = src.height;
  const d = src.getContext('2d')!.getImageData(0, 0, w, h).data;
  const hgt = (x: number, y: number) => d[(((y + h) % h) * w + ((x + w) % w)) * 4]! / 255;
  const out = document.createElement('canvas');
  out.width = w;
  out.height = h;
  const g = out.getContext('2d')!;
  const img = g.createImageData(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const dx = (hgt(x + 1, y) - hgt(x - 1, y)) * strength;
      const dy = (hgt(x, y + 1) - hgt(x, y - 1)) * strength;
      const l = Math.hypot(dx, dy, 1);
      const i = (y * w + x) * 4;
      img.data[i] = ((-dx / l) * 0.5 + 0.5) * 255;
      img.data[i + 1] = ((dy / l) * 0.5 + 0.5) * 255;
      img.data[i + 2] = ((1 / l) * 0.5 + 0.5) * 255;
      img.data[i + 3] = 255;
    }
  }
  g.putImageData(img, 0, 0);
  return out;
}

function toTexture(canvas: HTMLCanvasElement, srgb: boolean) {
  const tex = new CanvasTexture(canvas);
  tex.colorSpace = srgb ? SRGBColorSpace : NoColorSpace;
  tex.wrapS = tex.wrapT = RepeatWrapping;
  tex.anisotropy = aniso;
  tex.minFilter = LinearMipmapLinearFilter;
  tex.magFilter = LinearFilter;
  return tex;
}

function canvasOf(size: number, draw: (g: CanvasRenderingContext2D, w: number, h: number) => void) {
  const c = document.createElement('canvas');
  c.width = c.height = size;
  draw(c.getContext('2d')!, size, size);
  return c;
}

/** A surface finish as a pair of maps drawn from one height field: roughness and normal. */
function finish(size: number, height: (g: CanvasRenderingContext2D, w: number, h: number, r: () => number) => void, strength: number, seed: number, base = 128) {
  const hc = canvasOf(size, (g, w, h) => {
    g.fillStyle = `rgb(${base},${base},${base})`;
    g.fillRect(0, 0, w, h);
    height(g, w, h, rng(seed));
  });
  return { rough: toTexture(hc, false), normal: toTexture(normalFrom(hc, strength), false) };
}

/** Brushed metal with a long grain: streaks along one axis at three scales. Rough where the streak is pale. */
export function brushedFinish(seed = 3) {
  return finish(
    256,
    (g, w, h, r) => {
      for (let y = 0; y < h; y++) {
        const v = 128 + Math.floor((r() - 0.5) * 110);
        g.fillStyle = `rgb(${v},${v},${v})`;
        g.fillRect(0, y, w, 1);
      }
      for (let i = 0; i < 700; i++) {
        const v = 70 + Math.floor(r() * 150);
        g.fillStyle = `rgba(${v},${v},${v},0.45)`;
        g.fillRect(r() * w, r() * h, 30 + r() * 140, 1);
      }
    },
    2.2,
    seed,
  );
}

/** Bead-blast: a fine, even stipple, no direction. */
export function blastFinish(seed = 5) {
  return finish(
    256,
    (g, w, h, r) => {
      for (let i = 0; i < 16000; i++) {
        const v = 70 + Math.floor(r() * 130);
        g.fillStyle = `rgba(${v},${v},${v},0.7)`;
        const s = 1 + (r() > 0.85 ? 1 : 0);
        g.fillRect(r() * w, r() * h, s, s);
      }
    },
    1.6,
    seed,
  );
}

/** Polymer with micro-scratches: sparse hairlines at every angle over a smooth skin. */
export function scratchFinish(seed = 7) {
  return finish(
    256,
    (g, w, h, r) => {
      g.lineCap = 'round';
      for (let i = 0; i < 260; i++) {
        const v = r() > 0.5 ? 235 : 40;
        g.strokeStyle = `rgba(${v},${v},${v},${0.25 + r() * 0.4})`;
        g.lineWidth = 0.6 + r() * 0.5;
        const x = r() * w;
        const y = r() * h;
        const a = r() * Math.PI;
        const l = 6 + r() * 38;
        g.beginPath();
        g.moveTo(x, y);
        g.lineTo(x + Math.cos(a) * l, y + Math.sin(a) * l);
        g.stroke();
      }
    },
    1.1,
    seed,
  );
}

/** The blade's roughness: u runs across the canvas bottom to top (edge to spine). A polished bevel, a satin ground face with a fine grain along the blade, a dull fuller and a satin spine, with a bright line where the grind starts. */
export function bladeRough() {
  const c = canvasOf(256, (g, w, h) => {
    const r = rng(41);
    const row = (u0: number, u1: number, base: number, grain: number) => {
      for (let y = Math.floor((1 - u1) * h); y < Math.ceil((1 - u0) * h); y++) {
        const v = Math.max(0, Math.min(255, base + (r() - 0.5) * grain));
        g.fillStyle = `rgb(${v},${v},${v})`;
        g.fillRect(0, y, w, 1);
      }
    };
    row(0, 0.15, 36, 18);
    row(0.15, 0.17, 200, 0);
    row(0.17, 0.46, 96, 60);
    row(0.46, 0.74, 150, 70);
    row(0.74, 0.88, 100, 60);
    row(0.88, 1, 120, 50);
  });
  return toTexture(c, false);
}

/** Fine lines along one axis: a brushed finish. Used as roughness (and a whisper of bump). */
export function brushedMap(seed = 3) {
  return paint(
    256,
    (g, w, h) => {
      const r = rng(seed);
      g.fillStyle = '#9a9a9a';
      g.fillRect(0, 0, w, h);
      for (let y = 0; y < h; y++) {
        const v = 128 + Math.floor((r() - 0.5) * 120);
        g.fillStyle = `rgb(${v},${v},${v})`;
        g.fillRect(0, y, w, 1);
      }
      for (let i = 0; i < 400; i++) {
        const v = 110 + Math.floor(r() * 90);
        g.fillStyle = `rgba(${v},${v},${v},0.5)`;
        g.fillRect(r() * w, r() * h, 20 + r() * 90, 1);
      }
    },
    false,
  );
}

/**
 * Wall: painted panels, two across (3 m by 1.65 m one tile), each a slightly different warm or cool grey, with a recessed
 * reveal round each, a soft shadow under its top lip and fastener dots. One colour map with the relief baked in: a bump map
 * on top of it cost two more texture reads and derivatives on every wall pixel for a seam the colour already draws.
 */
export function wallPanelMap() {
  const W = 1024;
  const H = 512;
  const tones = ['#d9dddd', '#d3d9dd'];
  const draw = (colour: boolean) => (g: CanvasRenderingContext2D, w: number, h: number) => {
    const r = rng(11);
    g.fillStyle = colour ? '#d6dbdd' : '#b4b4b4';
    g.fillRect(0, 0, w, h);
    const pw = w / 2;
    for (let p = 0; p < 2; p++) {
      const x0 = p * pw;
      if (colour) {
        g.fillStyle = tones[p]!;
        g.fillRect(x0, 0, pw, h);
        // a slow tonal drift across the panel: lighter at the top, a faint cast at one side
        const grad = g.createLinearGradient(0, 0, 0, h);
        grad.addColorStop(0, 'rgba(255,255,255,0.16)');
        grad.addColorStop(0.55, 'rgba(255,255,255,0)');
        grad.addColorStop(1, 'rgba(60,72,84,0.1)');
        g.fillStyle = grad;
        g.fillRect(x0, 0, pw, h);
        const side = g.createLinearGradient(x0, 0, x0 + pw, 0);
        side.addColorStop(0, p ? 'rgba(120,150,170,0.06)' : 'rgba(190,170,140,0.06)');
        side.addColorStop(1, 'rgba(255,255,255,0)');
        g.fillStyle = side;
        g.fillRect(x0, 0, pw, h);
      }
    }
    for (let i = 0; i < 14000; i++) {
      const v = colour ? 226 + Math.floor(r() * 24) : 160 + Math.floor(r() * 50);
      g.fillStyle = `rgba(${v},${v},${v},0.4)`;
      g.fillRect(r() * w, r() * h, 2, 2);
    }
    // the reveal: a dark groove, a light lip on its lower edge, a shadow falling below the top joint
    const groove = 7;
    const joint = (x: number, y: number, sw: number, sh: number, horizontal: boolean) => {
      if (colour) {
        const sh2 = horizontal ? g.createLinearGradient(0, y + sh, 0, y + sh + 16) : g.createLinearGradient(x + sw, 0, x + sw + 14, 0);
        sh2.addColorStop(0, 'rgba(40,50,60,0.3)');
        sh2.addColorStop(1, 'rgba(40,50,60,0)');
        g.fillStyle = sh2;
        if (horizontal) g.fillRect(x, y + sh, sw, 16);
        else g.fillRect(x + sw, y, 14, sh);
      }
      g.fillStyle = colour ? 'rgba(38,46,54,0.92)' : '#000';
      g.fillRect(x, y, sw, sh);
      g.fillStyle = colour ? 'rgba(255,255,255,0.95)' : '#fff';
      if (horizontal) g.fillRect(x, y + sh, sw, 2);
      else g.fillRect(x + sw, y, 2, sh);
    };
    joint(0, 0, w, groove, true);
    joint(0, 0, groove, h, false);
    joint(pw, 0, groove, h, false);
    if (colour) {
      g.fillStyle = 'rgba(70,80,90,0.75)';
      for (const px of [0, 1]) {
        for (const [x, y] of [[26, 26], [pw - 26, 26], [26, h - 26], [pw - 26, h - 26]] as const) {
          g.beginPath();
          g.arc(px * pw + x, y, 3.2, 0, Math.PI * 2);
          g.fill();
        }
      }
    }
  };
  return paint(W, draw(true), true, true, H);
}

/** A soft elongated glow, white at the centre: a floor reflection of a ceiling light, or the lamp on a trace. Alpha is the shape. */
export function glowTexture() {
  return paint(
    128,
    (g, w, h) => {
      const grad = g.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w / 2);
      grad.addColorStop(0, 'rgba(255,255,255,1)');
      grad.addColorStop(0.4, 'rgba(255,255,255,0.45)');
      grad.addColorStop(1, 'rgba(255,255,255,0)');
      g.fillStyle = grad;
      g.fillRect(0, 0, w, h);
    },
    false,
    false,
  );
}

/** A band that is brightest on its left edge and fades to the right: the teal edge light's spill across the floor. */
export function edgeSpill() {
  return paint(
    128,
    (g, w, h) => {
      const grad = g.createLinearGradient(0, 0, w, 0);
      grad.addColorStop(0, 'rgba(255,255,255,1)');
      grad.addColorStop(0.25, 'rgba(255,255,255,0.35)');
      grad.addColorStop(1, 'rgba(255,255,255,0)');
      g.fillStyle = grad;
      g.fillRect(0, 0, w, h);
    },
    false,
    false,
  );
}

/** A band that is brightest along its middle and fades to both edges: the soft spill round a guide line or a strip light. */
export function stripGlow() {
  return paint(
    128,
    (g, w, h) => {
      const grad = g.createLinearGradient(0, 0, w, 0);
      grad.addColorStop(0, 'rgba(255,255,255,0)');
      grad.addColorStop(0.5, 'rgba(255,255,255,1)');
      grad.addColorStop(1, 'rgba(255,255,255,0)');
      g.fillStyle = grad;
      g.fillRect(0, 0, w, h);
    },
    false,
    false,
  );
}

/** Floor: poured resin. Colour mottling, a speckle of aggregate, and a saw-cut joint on the tile edge. */
export function floorMaps() {
  const colour = paint(
    512,
    (g, w, h) => {
      const r = rng(23);
      g.fillStyle = '#cdd3d8';
      g.fillRect(0, 0, w, h);
      for (let i = 0; i < 70; i++) {
        const x = r() * w;
        const y = r() * h;
        const rad = 40 + r() * 90;
        const grad = g.createRadialGradient(x, y, 0, x, y, rad);
        const v = r() > 0.5 ? '255,255,255' : '140,150,158';
        grad.addColorStop(0, `rgba(${v},0.12)`);
        grad.addColorStop(1, `rgba(${v},0)`);
        g.fillStyle = grad;
        g.fillRect(x - rad, y - rad, rad * 2, rad * 2);
      }
      for (let i = 0; i < 2600; i++) {
        const v = 150 + Math.floor(r() * 100);
        g.fillStyle = `rgba(${v},${v + 4},${v + 8},0.55)`;
        g.fillRect(r() * w, r() * h, 1.5, 1.5);
      }
      g.fillStyle = 'rgba(70,78,86,0.8)';
      g.fillRect(0, 0, w, 2);
      g.fillRect(0, 0, 2, h);
    },
    true,
  );
  const rough = paint(
    256,
    (g, w, h) => {
      const r = rng(29);
      g.fillStyle = '#3c3c3c';
      g.fillRect(0, 0, w, h);
      for (let i = 0; i < 40; i++) {
        const x = r() * w;
        const y = r() * h;
        const rad = 30 + r() * 70;
        const grad = g.createRadialGradient(x, y, 0, x, y, rad);
        const v = 50 + Math.floor(r() * 80);
        grad.addColorStop(0, `rgba(${v},${v},${v},0.5)`);
        grad.addColorStop(1, `rgba(${v},${v},${v},0)`);
        g.fillStyle = grad;
        g.fillRect(x - rad, y - rad, rad * 2, rad * 2);
      }
      for (let i = 0; i < 900; i++) {
        const v = 40 + Math.floor(r() * 140);
        g.fillStyle = `rgb(${v},${v},${v})`;
        g.fillRect(r() * w, r() * h, 1, 1);
      }
      g.fillStyle = '#d0d0d0';
      g.fillRect(0, 0, w, 1);
      g.fillRect(0, 0, 1, h);
    },
    false,
  );
  return { map: colour, rough };
}

/** A 2x2 carbon twill, for the forearm shell. */
export function carbonMaps() {
  const draw = (colour: boolean) => (g: CanvasRenderingContext2D, w: number, h: number) => {
    g.fillStyle = colour ? '#0c0e10' : '#777';
    g.fillRect(0, 0, w, h);
    const cell = w / 8;
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const over = (x + y) % 4 < 2;
        const grad = over ? g.createLinearGradient(x * cell, 0, (x + 1) * cell, 0) : g.createLinearGradient(0, y * cell, 0, (y + 1) * cell);
        if (colour) {
          grad.addColorStop(0, '#15191d');
          grad.addColorStop(0.5, '#5a646d');
          grad.addColorStop(1, '#15191d');
        } else {
          grad.addColorStop(0, '#555');
          grad.addColorStop(0.5, '#ddd');
          grad.addColorStop(1, '#555');
        }
        g.fillStyle = grad;
        g.fillRect(x * cell + 0.5, y * cell + 0.5, cell - 1, cell - 1);
      }
    }
  };
  return { map: paint(128, draw(true), true), bump: paint(128, draw(false), false) };
}

/** A soft dark disc: the contact shadow under a plinth or a foot. Alpha only; tint it with the material colour. */
export function shadowDisc() {
  return paint(
    128,
    (g, w, h) => {
      const grad = g.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w / 2);
      grad.addColorStop(0, 'rgba(0,0,0,0.85)');
      grad.addColorStop(0.45, 'rgba(0,0,0,0.5)');
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      g.fillStyle = grad;
      g.fillRect(0, 0, w, h);
    },
    false,
    false,
  );
}

/** The Co-scientist chip's die window: a dark ceramic substrate, gold routing out to the edge, a tiled silicon die and a status bar. `glow` carries only the lit teal parts, for the emissive map. */
export function chipDieMaps() {
  const S = 1024;
  const routes = (g: CanvasRenderingContext2D) => {
    const r = rng(41);
    g.lineJoin = 'round';
    g.lineCap = 'round';
    for (let side = 0; side < 4; side++) {
      g.save();
      g.translate(S / 2, S / 2);
      g.rotate((side * Math.PI) / 2);
      g.translate(-S / 2, -S / 2);
      for (let i = 0; i < 22; i++) {
        const x = 262 + 12 + i * 22.2;
        const reach = 70 + r() * 60;
        const bend = (i - 10.5) * 14;
        g.strokeStyle = i % 5 === 0 ? 'rgba(232,196,110,0.95)' : 'rgba(196,158,76,0.8)';
        g.lineWidth = i % 5 === 0 ? 4 : 2.6;
        g.beginPath();
        g.moveTo(x, 262);
        g.lineTo(x, 262 - 24);
        g.lineTo(x + bend * 0.5, 262 - 24 - Math.abs(bend) * 0.5 - 6);
        g.lineTo(x + bend, 262 - reach - 24);
        g.lineTo(x + bend, 56 + r() * 30);
        g.stroke();
        g.fillStyle = 'rgba(232,196,110,0.95)';
        g.beginPath();
        g.arc(x + bend, 76, 5, 0, Math.PI * 2);
        g.fill();
      }
      g.restore();
    }
  };
  const die = (g: CanvasRenderingContext2D, lit: boolean) => {
    const x0 = 262;
    const n = 10;
    const cell = 500 / n;
    if (!lit) {
      const gr = g.createLinearGradient(x0, x0, x0 + 500, x0 + 500);
      gr.addColorStop(0, '#22343b');
      gr.addColorStop(1, '#101c21');
      g.fillStyle = gr;
      g.fillRect(x0, x0, 500, 500);
    }
    g.strokeStyle = lit ? 'rgba(25,230,207,0.22)' : 'rgba(120,170,176,0.35)';
    g.lineWidth = 1.5;
    for (let i = 0; i <= n; i++) {
      g.beginPath();
      g.moveTo(x0 + i * cell, x0);
      g.lineTo(x0 + i * cell, x0 + 500);
      g.moveTo(x0, x0 + i * cell);
      g.lineTo(x0 + 500, x0 + i * cell);
      g.stroke();
    }
    const r = rng(77);
    // Four cores and a cache block, outlined; a few cells lit.
    const blocks: [number, number, number, number][] = [
      [1, 1, 3, 3],
      [6, 1, 3, 3],
      [1, 6, 3, 3],
      [6, 6, 3, 3],
      [4, 4, 2, 2],
    ];
    for (const [bx, by, bw, bh] of blocks) {
      g.strokeStyle = lit ? 'rgba(25,230,207,0.55)' : 'rgba(200,215,218,0.5)';
      g.lineWidth = 3;
      g.strokeRect(x0 + bx * cell + 6, x0 + by * cell + 6, bw * cell - 12, bh * cell - 12);
      if (!lit) {
        g.fillStyle = 'rgba(6,14,17,0.55)';
        g.fillRect(x0 + bx * cell + 9, x0 + by * cell + 9, bw * cell - 18, bh * cell - 18);
      }
    }
    for (let i = 0; i < 26; i++) {
      const cx = Math.floor(r() * n);
      const cy = Math.floor(r() * n);
      g.fillStyle = lit ? 'rgba(25,230,207,0.8)' : 'rgba(25,230,207,0.12)';
      g.fillRect(x0 + cx * cell + 15, y0(x0, cy, cell) + 15, cell - 30, cell - 30);
    }
    g.fillStyle = lit ? 'rgba(25,230,207,0.9)' : 'rgba(232,196,110,0.95)';
    for (let i = 0; i < 24; i++) {
      const p = x0 + 10 + i * 20.5;
      for (const [px, py] of [
        [p, x0 + 5],
        [p, x0 + 489],
        [x0 + 5, p],
        [x0 + 489, p],
      ] as const) {
        if (!lit) g.fillRect(px - 3, py - 3, 6, 6);
      }
    }
  };
  const y0 = (base: number, i: number, cell: number) => base + i * cell;
  const map = paint(
    S,
    (g, w, h) => {
      g.fillStyle = '#081114';
      g.fillRect(0, 0, w, h);
      g.strokeStyle = 'rgba(70,100,108,0.18)';
      g.lineWidth = 1;
      for (let i = 0; i <= w; i += 16) {
        g.beginPath();
        g.moveTo(i, 0);
        g.lineTo(i, h);
        g.moveTo(0, i);
        g.lineTo(w, i);
        g.stroke();
      }
      routes(g);
      die(g, false);
      g.fillStyle = 'rgba(25,230,207,0.25)';
      g.fillRect(262, 930, 500, 14);
      for (const [x, y] of [[40, 40], [984, 40], [40, 984], [984, 984]] as const) {
        g.strokeStyle = 'rgba(232,196,110,0.9)';
        g.lineWidth = 3;
        g.beginPath();
        g.arc(x, y, 12, 0, Math.PI * 2);
        g.stroke();
      }
    },
    true,
    false,
  );
  const glow = paint(
    S,
    (g, w, h) => {
      g.fillStyle = '#000';
      g.fillRect(0, 0, w, h);
      die(g, true);
      g.fillStyle = 'rgb(25,230,207)';
      g.fillRect(262, 930, 330, 14);
      g.fillRect(612, 930, 60, 14);
      g.fillRect(692, 930, 20, 14);
    },
    true,
    false,
  );
  return { map, glow };
}

/** Laser-etched marks for the chip's front frame, on a transparent canvas: a name, a code, a ruler, insert chevrons and a data block. */
export function chipEtch() {
  const w = 512;
  const h = 781;
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const g = canvas.getContext('2d')!;
  const ink = 'rgba(206,216,222,0.9)';
  g.fillStyle = ink;
  g.strokeStyle = ink;
  g.textBaseline = 'alphabetic';
  g.font = '700 26px ui-monospace, Menlo, Consolas, monospace';
  g.fillText('CO-SCIENTIST', 52, 66);
  g.font = '500 17px ui-monospace, Menlo, Consolas, monospace';
  g.fillText('NEURAL COPROCESSOR', 52, 92);
  g.font = '800 86px ui-monospace, Menlo, Consolas, monospace';
  g.fillText('DL-CS1', 50, 650);
  g.lineWidth = 2;
  for (let i = 0; i <= 40; i++) {
    const x = 52 + i * 10.25;
    g.beginPath();
    g.moveTo(x, 676);
    g.lineTo(x, i % 5 === 0 ? 704 : 692);
    g.stroke();
  }
  g.font = '500 20px ui-monospace, Menlo, Consolas, monospace';
  g.fillText('SN 0001-7A4C   REV B', 52, 742);
  g.lineWidth = 4;
  for (let i = 0; i < 3; i++) {
    const x = 392 + i * 24;
    g.beginPath();
    g.moveTo(x, 568);
    g.lineTo(x + 18, 584);
    g.lineTo(x, 600);
    g.stroke();
  }
  const r = rng(9);
  for (let yy = 0; yy < 9; yy++) for (let xx = 0; xx < 9; xx++) if (r() > 0.5 || xx === 0 || yy === 8) g.fillRect(398 + xx * 6, 706 + yy * 4.2, 5, 3.4);
  const tex = new CanvasTexture(canvas);
  tex.colorSpace = SRGBColorSpace;
  tex.anisotropy = aniso * 2;
  tex.generateMipmaps = true;
  tex.minFilter = LinearMipmapLinearFilter;
  tex.magFilter = LinearFilter;
  return tex;
}
