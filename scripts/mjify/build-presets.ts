/**
 * Solves the five built-in presets (site game art onto Marlon Jack) with the committed core and writes each as a
 * 128x128 source PNG plus u16 assignments under features/mjify/assets/presets. Deterministic: a second run is
 * byte-identical. Run with `pnpm mjify:presets`.
 */
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';
import { ALGORITHM_FAST } from '../../features/mjify/engine/abi';
import { PROXIMITY_DEFAULT, REFERENCE_SWAPS_PER_PIXEL, SOLVER_SEED } from '../../features/mjify/engine/constants';
import { instantiateCore } from '../../features/mjify/engine/core';
import { applyCrop, encodeAssignments, isPermutation, scaleProximity } from '../../features/mjify/engine/image';
import { CORE_WASM_PATH } from './core-hash.mjs';

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), '../..');
const ASSETS = path.join(ROOT, 'features/mjify/assets');
const OUT = path.join(ASSETS, 'presets');
const SIDE = 128;
const CELLS = SIDE * SIDE;
const IDS = ['altair', 'hearthworks', 'nightrail', 'dream-rift', 'cursed-logic'] as const;

async function rgbOf(file: string): Promise<{ width: number; height: number; data: Uint8Array }> {
  const { data, info } = await sharp(file)
    .removeAlpha()
    .toColourspace('srgb')
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { width: info.width, height: info.height, data: new Uint8Array(data) };
}

async function main(): Promise<void> {
  const core = await instantiateCore(await WebAssembly.compile(readFileSync(CORE_WASM_PATH as string)));
  const target = (await rgbOf(path.join(ASSETS, 'marlonjack-128.png'))).data;
  const weights = new Uint8Array(await sharp(path.join(ASSETS, 'weights-128.png')).extractChannel(0).raw().toBuffer());
  if (target.length !== CELLS * 3 || weights.length !== CELLS) throw new Error('target or weights are not 128x128');
  mkdirSync(OUT, { recursive: true });

  for (const id of IDS) {
    const image = await rgbOf(path.join(ROOT, 'public/images/games', `${id}.webp`));
    const source = applyCrop(image, { x: 0, y: 0, scale: 1 }, SIDE);
    const src = core.copyIn(source);
    const tgt = core.copyIn(target);
    const w = core.copyIn(weights);
    const handle = core.exports.solver_new(
      SIDE,
      src,
      tgt,
      w,
      scaleProximity(PROXIMITY_DEFAULT, SIDE),
      ALGORITHM_FAST,
      REFERENCE_SWAPS_PER_PIXEL,
      SOLVER_SEED,
    );
    if (handle === 0) throw new Error(`${id}: the core refused the input`);
    while (core.exports.solver_step(handle, 1) !== 1) {
      // one generation per call
    }
    const assignments = new Uint32Array(core.u32(core.exports.solver_assignments(handle), CELLS));
    core.exports.solver_free(handle);
    core.free(src, source.length);
    core.free(tgt, target.length);
    core.free(w, weights.length);
    if (!isPermutation(assignments)) throw new Error(`${id}: assignments are not a permutation`);

    const png = await sharp(source, { raw: { width: SIDE, height: SIDE, channels: 3 } })
      .png({ compressionLevel: 9 })
      .toBuffer();
    const bin = encodeAssignments(assignments);
    writeFileSync(path.join(OUT, `${id}.png`), png);
    writeFileSync(path.join(OUT, `${id}.bin`), bin);
    process.stdout.write(`${id}: png ${png.length} bytes, bin ${bin.length} bytes\n`);
  }
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});
