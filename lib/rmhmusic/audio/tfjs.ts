/**
 * The TensorFlow.js that Basic Pitch runs on. `@spotify/basic-pitch` imports the whole `@tensorflow/tfjs`; the site's
 * build points that import here (`vite.config.ts`), so the layers and data APIs and the training gradients, which only
 * running a finished model never uses, stay out of the bundle.
 *
 * The packages are pinned to the one version `@tensorflow/tfjs` itself uses: two copies of the core would each have
 * their own backends. `__tests__/tfjs.test.ts` runs the model through this file.
 */
import '@tensorflow/tfjs-core/dist/public/chained_ops/reshape';
import '@tensorflow/tfjs-core/dist/public/chained_ops/slice';
import '@tensorflow/tfjs-backend-cpu';
import '@tensorflow/tfjs-backend-webgl';

export * from '@tensorflow/tfjs-core';
export { loadGraphModel } from '@tensorflow/tfjs-converter';
