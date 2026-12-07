/**
 * Rebar & Rutabaga: the treated photographs, reproduced from their sources.
 *
 *   node scripts/rebar-images.mjs [name ...]      # no names: every recipe
 *
 * Sources are fetched once into `$RR_SRC` (default `.cache/rebar-src`, not committed) from the Poly Haven CDN (CC0), the
 * Cleveland Museum of Art Open Access feed (CC0) and the Library of Congress (no known restrictions). Every recipe
 * writes WebP only into `public/images/rebar-rutabaga/`; the licence, author and treatment of each file are the row
 * beside it in that folder's CREDITS.md. Sharp does the work; the two small helpers below are the whole toolkit:
 * `reproject` turns a 360-degree equirectangular frame into the rectilinear view a lens would have made, and
 * `duotone` maps luminance onto a dark and a light ink (with a little grain), so every picture belongs to its page.
 */
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';

const OUT = 'public/images/rebar-rutabaga';
const SRC = process.env.RR_SRC ?? '.cache/rebar-src';
mkdirSync(SRC, { recursive: true });

const PH = (id) => `https://dl.polyhaven.org/file/ph-assets/HDRIs/extra/Tonemapped%20JPG/${id}.jpg`;

async function fetchOnce(name, url) {
  const file = join(SRC, name);
  if (!existsSync(file)) {
    const res = await fetch(url, { headers: { 'user-agent': 'rmhstudios-asset-recipe/1.0' } });
    if (!res.ok) throw new Error(`${url}: ${res.status}`);
    writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  }
  return file;
}

/** A rectilinear view out of an equirectangular frame: yaw and pitch in degrees, horizontal field of view in degrees. */
async function reproject(file, { yaw, pitch, fov, w, h, srcW = 4096 }) {
  const { data, info } = await sharp(file).resize(srcW).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const out = Buffer.alloc(w * h * 3);
  const f = w / 2 / Math.tan((fov * Math.PI) / 360);
  const yw = (yaw * Math.PI) / 180;
  const pt = (pitch * Math.PI) / 180;
  const [cy, sy, cp, sp] = [Math.cos(yw), Math.sin(yw), Math.cos(pt), Math.sin(pt)];
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const dx = x - w / 2;
      const dy = h / 2 - y;
      // ray in camera space (x right, y up, z forward), then pitch, then yaw
      const y1 = dy * cp + f * sp;
      const z1 = f * cp - dy * sp;
      const rx = dx * cy + z1 * sy;
      const rz = -dx * sy + z1 * cy;
      const lon = Math.atan2(rx, rz);
      const lat = Math.atan2(y1, Math.hypot(rx, rz));
      const u = ((lon / (2 * Math.PI) + 0.5) * info.width) % info.width;
      const v = (0.5 - lat / Math.PI) * (info.height - 1);
      const x0 = Math.floor(u);
      const y0 = Math.floor(v);
      const tx = u - x0;
      const ty = v - y0;
      for (let c = 0; c < 3; c++) {
        const px = (xx, yy) => data[(Math.min(info.height - 1, yy) * info.width + (xx % info.width)) * 3 + c];
        const a = px(x0, y0) * (1 - tx) + px(x0 + 1, y0) * tx;
        const b = px(x0, y0 + 1) * (1 - tx) + px(x0 + 1, y0 + 1) * tx;
        out[(y * w + x) * 3 + c] = a * (1 - ty) + b * ty;
      }
    }
  }
  return sharp(out, { raw: { width: w, height: h, channels: 3 } });
}

const hex = (s) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16));

/** Luminance onto two inks. `gamma` bends the midtones, `grain` is the amplitude of the noise laid over it (0 to 1). */
async function duotone(img, { dark, light, gamma = 1, contrast = 1, grain = 0.05, vignette = 0 }) {
  const { data, info } = await img
    .greyscale()
    .normalise({ lower: 1, upper: 99 })
    .raw()
    .toBuffer({ resolveWithObject: true });
  const [d, l] = [hex(dark), hex(light)];
  const out = Buffer.alloc(info.width * info.height * 3);
  let seed = 7;
  const rnd = () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;
  for (let y = 0; y < info.height; y++) {
    for (let x = 0; x < info.width; x++) {
      let t = data[y * info.width + x] / 255;
      t = Math.min(1, Math.max(0, (t - 0.5) * contrast + 0.5)) ** gamma;
      if (vignette) {
        const nx = x / info.width - 0.5;
        const ny = y / info.height - 0.5;
        t *= 1 - vignette * Math.min(1, (nx * nx + ny * ny) * 3.2);
      }
      t = Math.min(1, Math.max(0, t + (rnd() - 0.5) * grain));
      for (let c = 0; c < 3; c++) out[(y * info.width + x) * 3 + c] = d[c] + (l[c] - d[c]) * t;
    }
  }
  return sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } });
}


/**
 * The site's one picture recipe (docs/superpowers/specs/2026-12-07-rebar-site-scheme.md, section 7): luminance only,
 * black point 4%, gamma 0.9, then the tones are mapped from tempered steel #161220 at black to silver #d9d3c7 at white.
 * `top` scales the white end for stills that stand in for a dimmed live scene. A hard edge: no frame, no vignette.
 */
async function silver(img, { top = 1, grain = 0.02 } = {}) {
  const { data, info } = await img.greyscale().normalise({ lower: 1, upper: 99 }).raw().toBuffer({ resolveWithObject: true });
  const [d, l] = [hex('#161220'), hex('#d9d3c7')];
  const out = Buffer.alloc(info.width * info.height * 3);
  let seed = 11;
  const rnd = () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;
  for (let i = 0; i < info.width * info.height; i++) {
    let t = Math.max(0, (data[i] / 255 - 0.04) / 0.96) ** 0.9;
    t = Math.min(1, Math.max(0, (t + (rnd() - 0.5) * grain) * top));
    for (let c = 0; c < 3; c++) out[i * 3 + c] = d[c] + (l[c] - d[c]) * t;
  }
  return sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } });
}

const save = async (img, name, quality) => {
  await img.webp({ quality, effort: 6, smartSubsample: true }).toFile(join(OUT, name));
  console.log('wrote', name);
};

const RECIPES = {
  // The front of the house: the foundry panorama (live WebGL texture at 4096 and 2048) and the still shown before it.
  async hall() {
    const foundry = await fetchOnce('industrial_workshop_foundry.jpg', PH('industrial_workshop_foundry'));
    for (const [w, name, q] of [[4096, 'hall-4096.webp', 72], [2048, 'hall-2048.webp', 74]]) {
      await save(await silver(sharp(foundry).resize(w, w / 2)), name, q);
    }
    const view = await reproject(foundry, { yaw: 28, pitch: 10, fov: 78, w: 1600, h: 900 });
    await save(await silver(view, { top: 0.6 }), 'hall-1600.webp', 70);
  },
  // The cellar: the vault above the old oil store, and the slab the gauge is set on.
  async cellar() {
    const vault = await fetchOnce('castle_zavelstein_cellar.jpg', PH('castle_zavelstein_cellar'));
    const view = await reproject(vault, { yaw: 36, pitch: 6, fov: 72, w: 1600, h: 1000 });
    await save(await silver(view, { top: 0.7 }), 'cellar-vault-1600.webp', 68);
    const slab = await fetchOnce('hangar_concrete_floor_diff_1k.jpg', 'https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/hangar_concrete_floor/hangar_concrete_floor_diff_1k.jpg');
    await save(await silver(sharp(slab).resize(512, 512), { top: 0.8, grain: 0.04 }), 'cellar-slab-512.webp', 40);
  },
  // The House: the same kind of hall at two ends of its life, cold-grey and candle-warm.
  async 'house-hall'() {
    const foundry = await fetchOnce('industrial_workshop_foundry.jpg', PH('industrial_workshop_foundry'));
    const room = await fetchOnce('bush_restaurant.jpg', PH('bush_restaurant'));
    const then = await reproject(foundry, { yaw: 40, pitch: 14, fov: 78, w: 1200, h: 750 });
    await save(
      await duotone(then, {
        dark: '#0f0e0c',
        light: '#d9d6cc',
        gamma: 1.05,
        contrast: 1.12,
        grain: 0.07,
        vignette: 0.35,
      }),
      'house-hall-then-1200.webp',
      66,
    );
    const now = await reproject(room, { yaw: -62, pitch: -9, fov: 62, w: 1200, h: 750 });
    await save(
      await duotone(now, { dark: '#17110b', light: '#f1d3a6', gamma: 1.2, contrast: 1.2, grain: 0.06, vignette: 0.45 }),
      'house-hall-now-1200.webp',
      66,
    );
  },
};

const want = process.argv.slice(2);
for (const [name, fn] of Object.entries(RECIPES)) {
  if (want.length && !want.includes(name)) continue;
  await fn();
}
