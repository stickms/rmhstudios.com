#!/usr/bin/env node
// Builds features/mjify/assets/weights-128.png, the solver's per-cell color weight for the default target
// (design: docs/superpowers/specs/2026-12-06-mjify-design.md, 7.1). Modelled on obamify's weights256.png: the
// subject weighs 255, the background 1, with a soft edge, so the face gets the good color matches and the
// background takes what is left. The subject is every pixel of marlonjack-128.png that is not the black ground.
//
//   pnpm mjify:target
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import sharp from 'sharp';

const ASSETS = path.join(path.dirname(fileURLToPath(import.meta.url)), '../../features/mjify/assets');
const SIDE = 128;
/** A pixel brighter than this on any channel is subject. */
const GROUND_MAX = 12;
const EDGE_BLUR_SIGMA = 2;
/** Below this fraction of the height (the shoulders) the weight falls linearly to SHOULDER_FLOOR at the bottom. */
const SHOULDER_FROM = 0.74;
const SHOULDER_FLOOR = 0.8;

const { data: rgb, info } = await sharp(path.join(ASSETS, 'marlonjack-128.png'))
  .removeAlpha()
  .raw()
  .toBuffer({ resolveWithObject: true });
if (info.width !== SIDE || info.height !== SIDE || info.channels !== 3) {
  throw new Error(`marlonjack-128.png must be ${SIDE}x${SIDE} RGB, got ${info.width}x${info.height}x${info.channels}`);
}

const mask = Buffer.alloc(SIDE * SIDE);
for (let i = 0; i < SIDE * SIDE; i++) {
  mask[i] = Math.max(rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]) > GROUND_MAX ? 255 : 0;
}
const soft = await sharp(mask, { raw: { width: SIDE, height: SIDE, channels: 1 } })
  .blur(EDGE_BLUR_SIGMA)
  .toColourspace('b-w')
  .raw()
  .toBuffer();
if (soft.length !== SIDE * SIDE) throw new Error(`blurred mask has ${soft.length} bytes, expected ${SIDE * SIDE}`);

const weights = Buffer.alloc(SIDE * SIDE);
for (let y = 0; y < SIDE; y++) {
  const t = Math.max(0, (y / (SIDE - 1) - SHOULDER_FROM) / (1 - SHOULDER_FROM));
  const rowFactor = 1 - t * (1 - SHOULDER_FLOOR);
  for (let x = 0; x < SIDE; x++) {
    const i = y * SIDE + x;
    weights[i] = Math.max(1, Math.round(1 + 254 * (soft[i] / 255) * rowFactor));
  }
}

await sharp(weights, { raw: { width: SIDE, height: SIDE, channels: 1 } })
  .toColourspace('b-w')
  .png({ compressionLevel: 9 })
  .toFile(path.join(ASSETS, 'weights-128.png'));
process.stdout.write('wrote features/mjify/assets/weights-128.png\n');
