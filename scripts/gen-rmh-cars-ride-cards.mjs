/**
 * Recipe for public/images/rmh-cars/ride-*.webp, the class pictures on the RMH Cars ride card row.
 * Each is the class's ancestor picture (public/images/rmh-cars/ancestor-*.jpg, recorded in CREDITS.md) taken to
 * greyscale, stretched to full range, inverted so the ink of the drawing becomes light, and mapped onto the ride
 * app's two colours: slate #16212b to hail amber #ffc533. Run: node scripts/gen-rmh-cars-ride-cards.mjs
 */
import sharp from 'sharp';
import path from 'node:path';

const dir = path.resolve('public/images/rmh-cars');
const lo = [0x1b, 0x2a, 0x37];
const hi = [0xff, 0xc5, 0x33];
// slug: crop of the source as fractions [left, top, width, height] chosen so the vehicle fills the card
const cards = {
  x: [0.0, 0.17, 1.0, 0.74],
  comfort: [0.04, 0.12, 0.92, 0.78],
  black: [0.04, 0.1, 0.92, 0.8],
  green: [0.0, 0.08, 1.0, 0.84],
  xl: [0.04, 0.12, 0.92, 0.78],
  bike: [0.02, 0.3, 0.55, 0.45],
  heli: [0.2, 0.2, 0.6, 0.31],
};
for (const [slug, [l, t, w, h]] of Object.entries(cards)) {
  const src = path.join(dir, `ancestor-${slug}.jpg`);
  const meta = await sharp(src).metadata();
  const region = {
    left: Math.round(meta.width * l),
    top: Math.round(meta.height * t),
    width: Math.round(meta.width * w),
    height: Math.round(meta.height * h),
  };
  const { data, info } = await sharp(src)
    .extract(region)
    .resize(360, 216, { fit: 'cover' })
    .greyscale()
    .normalise({ lower: 3, upper: 97 })
    .raw()
    .toBuffer({ resolveWithObject: true });
  const out = Buffer.alloc(info.width * info.height * 3);
  for (let i = 0; i < info.width * info.height; i++) {
    const k = (255 - data[i]) / 255;
    for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(lo[c] + (hi[c] - lo[c]) * k);
  }
  await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } })
    .webp({ quality: 68 })
    .toFile(path.join(dir, `ride-${slug}.webp`));
}
