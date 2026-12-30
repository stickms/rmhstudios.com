/**
 * ffmpeg.wasm for the Rust file tools (/tools/crop, /tools/clip, /tools/compress, /tools/convert): the engine React's
 * tools run, with its download progress, retries, the two builds and cancel. A plan comes in as
 * `web-rs/crates/ui/src/calc/tool/pictures/args.rs` wrote it; a failure comes back as its reason and the log's tail.
 */
import {
  cancelFfmpeg,
  FfmpegError,
  probe,
  runPlan,
  type LoadProgress,
} from '@/components/toolbox/convert/ffmpeg-engine';
import type { FfmpegPlan } from '@/lib/toolbox/convert/ffmpeg-args';
import { register } from './register';

type Loaded = (loaded: number, total: number) => void;

const failed = (err: unknown) =>
  err instanceof FfmpegError ? { reason: err.reason, log: err.log } : { reason: 'unknown', log: String(err) };
const report = (onLoad: Loaded) => (p: LoadProgress) => onLoad(p.loaded, p.total);

register('ffmpeg', {
  async run(
    plan: FfmpegPlan,
    inputs: Blob[],
    duration: number | null,
    onProgress: (fraction: number) => void,
    onLoad: Loaded,
  ) {
    try {
      return await runPlan(plan, inputs, { duration, onProgress, onLoadProgress: report(onLoad) });
    } catch (err) {
      return failed(err);
    }
  },
  async probe(file: Blob, ext: string, onLoad: Loaded) {
    try {
      return await probe(file, ext, report(onLoad));
    } catch (err) {
      return failed(err);
    }
  },
  cancel() {
    cancelFfmpeg();
  },
});
