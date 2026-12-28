import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import * as tf from '../tfjs';

const root = process.cwd();
const read = (path: string) => readFileSync(join(root, path));

it('has every TensorFlow function Basic Pitch calls', () => {
  const source = read('node_modules/@spotify/basic-pitch/esm/inference.js').toString();
  const used = [...new Set([...source.matchAll(/\btf\.(\w+)/g)].map((m) => m[1]!))];
  expect(used).toContain('loadGraphModel');
  expect(used.filter((name) => !(name in tf))).toEqual([]);
});

it('runs the model: 172 frames of 88 keys for one window of sound', { timeout: 30_000 }, async () => {
  await tf.setBackend('cpu');
  const { modelTopology, weightsManifest } = JSON.parse(read('public/vendor/basic-pitch/model.json').toString()) as {
    modelTopology: object;
    weightsManifest: { weights: tf.io.WeightsManifestEntry[] }[];
  };
  const model = await tf.loadGraphModel(
    tf.io.fromMemory({
      modelTopology,
      weightSpecs: weightsManifest.flatMap((group) => group.weights),
      weightData: new Uint8Array(read('public/vendor/basic-pitch/group1-shard1of1.bin')).buffer,
    }),
  );
  const frames = model.execute(tf.zeros([1, 43844, 1]), 'Identity_1') as tf.Tensor3D;
  expect(frames.shape).toEqual([1, 172, 88]);
  // The two methods Basic Pitch calls on a tensor itself.
  expect(frames.slice([0, 15, 0], [-1, 142, -1]).reshape([142, 88]).shape).toEqual([142, 88]);
});
