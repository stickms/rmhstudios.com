/**
 * Small surface textures, drawn once on a canvas at runtime so the scene downloads no image: brushed metal streaks,
 * painted wall panels with their seams, poured-resin floor speckle, a carbon twill and the soft disc that stands in for
 * a contact shadow. Data maps (roughness, bump) carry no colour space; colour maps are sRGB.
 */
import { CanvasTexture, LinearFilter, LinearMipmapLinearFilter, NoColorSpace, RepeatWrapping, SRGBColorSpace } from 'three';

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
  tex.anisotropy = 4;
  tex.generateMipmaps = true;
  tex.minFilter = LinearMipmapLinearFilter;
  tex.magFilter = LinearFilter;
  return tex;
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

/** Wall: painted panels 1.5 m wide and 1.65 m tall with a recessed seam round each. Returns colour and bump, one tile. */
export function wallPanelMaps() {
  const draw = (colour: boolean) => (g: CanvasRenderingContext2D, w: number, h: number) => {
    const r = rng(11);
    g.fillStyle = colour ? '#f4f6f7' : '#b4b4b4';
    g.fillRect(0, 0, w, h);
    // faint paint orange-peel
    for (let i = 0; i < 9000; i++) {
      const v = colour ? 238 + Math.floor(r() * 14) : 160 + Math.floor(r() * 50);
      g.fillStyle = `rgba(${v},${v},${v},0.5)`;
      g.fillRect(r() * w, r() * h, 2, 2);
    }
    // seams: a dark groove with a light lip beside it
    const seam = (x: number, y: number, sw: number, sh: number) => {
      g.fillStyle = colour ? 'rgba(54,62,70,0.85)' : '#000';
      g.fillRect(x, y, sw, sh);
      g.fillStyle = colour ? 'rgba(255,255,255,0.9)' : '#fff';
      if (sw > sh) g.fillRect(x, y + sh, sw, 1);
      else g.fillRect(x + sw, y, 1, sh);
    };
    seam(0, 0, w, 3);
    seam(0, 0, 3, h);
    if (colour) {
      // fastener dots at the corners of each panel
      g.fillStyle = 'rgba(70,80,90,0.7)';
      for (const [x, y] of [[18, 18], [w - 18, 18], [18, h - 18], [w - 18, h - 18]] as const) {
        g.beginPath();
        g.arc(x, y, 3, 0, Math.PI * 2);
        g.fill();
      }
    }
  };
  return { map: paint(512, draw(true), true), bump: paint(512, draw(false), false) };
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
    g.fillStyle = colour ? '#101316' : '#777';
    g.fillRect(0, 0, w, h);
    const cell = w / 8;
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const over = (x + y) % 4 < 2;
        const grad = over ? g.createLinearGradient(x * cell, 0, (x + 1) * cell, 0) : g.createLinearGradient(0, y * cell, 0, (y + 1) * cell);
        if (colour) {
          grad.addColorStop(0, '#0b0d0f');
          grad.addColorStop(0.5, '#262b30');
          grad.addColorStop(1, '#0b0d0f');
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
