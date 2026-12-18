/**
 * ffmpeg.wasm for the file tools, loaded on first use and served from this site (never a CDN: SR6). The core is about
 * 31 MB of WebAssembly (about 10 MB compressed over the wire), fetched once with a progress report and then kept by the
 * browser's cache, since its file name carries a content hash. It runs in a Web Worker, so the page stays responsive.
 *
 * One instance runs one job at a time. Cancelling terminates the worker; so does any failed run, because a failed run
 * can leave the instance unusable (measured 2026-12-18: the next run on it crashed). The next job loads a fresh one,
 * from the cached WebAssembly.
 */
import type { FFmpeg } from '@ffmpeg/ffmpeg';
import { classifyFailure, parseProbe, progressSeconds, type FfmpegFailure, type ProbeInfo } from '@/lib/toolbox/convert/ffmpeg-log';
import { inputName, type FfmpegPlan } from '@/lib/toolbox/convert/ffmpeg-args';

export class FfmpegError extends Error {
  constructor(
    readonly reason: FfmpegFailure | 'cancelled' | 'load-failed',
    readonly log = '',
  ) {
    super(reason);
  }
}

export interface LoadProgress {
  loaded: number;
  /** 0 when the server did not say. */
  total: number;
}

let instance: Promise<FFmpeg> | null = null;
let current: FFmpeg | null = null;
let wasmBlobUrl: string | null = null;
let logLines: string[] = [];
let lineListener: ((line: string) => void) | null = null;

/** The WebAssembly as a blob URL, fetched once with progress. */
async function wasmUrl(onProgress?: (p: LoadProgress) => void): Promise<string> {
  if (wasmBlobUrl) return wasmBlobUrl;
  const { default: url } = await import('@ffmpeg/core/wasm?url');
  const res = await fetch(url);
  if (!res.ok || !res.body) throw new FfmpegError('load-failed');
  const total = Number(res.headers.get('content-length')) || 0;
  const reader = res.body.getReader();
  const chunks: Uint8Array[] = [];
  let loaded = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    loaded += value.length;
    onProgress?.({ loaded, total });
  }
  wasmBlobUrl = URL.createObjectURL(new Blob(chunks as BlobPart[], { type: 'application/wasm' }));
  return wasmBlobUrl;
}

/** The loaded instance, loading it the first time (or after a reset). */
export function loadFfmpeg(onProgress?: (p: LoadProgress) => void): Promise<FFmpeg> {
  if (instance) return instance;
  instance = (async () => {
    const [{ FFmpeg }, { default: coreURL }, { default: classWorkerURL }] = await Promise.all([
      import('@ffmpeg/ffmpeg'),
      import('@ffmpeg/core?url'),
      import('@ffmpeg/ffmpeg/worker?worker&url'),
    ]);
    const wasmURL = await wasmUrl(onProgress);
    const ff = new FFmpeg();
    ff.on('log', ({ message }) => {
      logLines.push(message);
      if (logLines.length > 400) logLines = logLines.slice(-200);
      lineListener?.(message);
    });
    await ff.load({ coreURL: new URL(coreURL, location.href).href, wasmURL, classWorkerURL });
    current = ff;
    return ff;
  })().catch((err: unknown) => {
    instance = null;
    throw err instanceof FfmpegError ? err : new FfmpegError('load-failed', String(err));
  });
  return instance;
}

/** Whether the WebAssembly has been downloaded this session (the next load is quick). */
export function ffmpegDownloaded(): boolean {
  return wasmBlobUrl !== null;
}

/** Stop the worker; the next job loads a fresh instance. */
export function resetFfmpeg(): void {
  current?.terminate();
  current = null;
  instance = null;
}

let cancelRequested = false;

/** Cancel the job that is running, if any. */
export function cancelFfmpeg(): void {
  if (!current) return;
  cancelRequested = true;
  resetFfmpeg();
}

export interface RunOptions {
  /** 0 to 1, when the length is known. */
  onProgress?: (fraction: number) => void;
  /** The input's length in seconds, if known, for the progress fraction. */
  duration?: number | null;
  onLoadProgress?: (p: LoadProgress) => void;
}

export interface RunOutput {
  files: { name: string; data: Uint8Array }[];
}

/** Run `plan` on `inputs` (one blob per name in `plan.inputs`) and read back what it wrote. */
export async function runPlan(plan: FfmpegPlan, inputs: readonly Blob[], opts: RunOptions = {}): Promise<RunOutput> {
  const ff = await loadFfmpeg(opts.onLoadProgress);
  cancelRequested = false;
  logLines = [];
  let duration = plan.span ?? opts.duration ?? null;
  lineListener = (line) => {
    if (duration == null) duration = parseProbe(line).duration;
    const t = progressSeconds(line);
    if (t != null && duration && duration > 0) opts.onProgress?.(Math.min(1, t / duration));
  };
  const written: string[] = [];
  try {
    for (let i = 0; i < plan.inputs.length; i++) {
      // writeFile transfers the buffer to the worker, so every run reads the file afresh.
      await ff.writeFile(plan.inputs[i]!, new Uint8Array(await inputs[i]!.arrayBuffer()));
      written.push(plan.inputs[i]!);
    }
    const code = await ff.exec(plan.args);
    if (code !== 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logLines.slice(-30).join('\n'));
    const files: RunOutput['files'] = [];
    if (plan.output.kind === 'file') {
      const data = (await ff.readFile(plan.output.name)) as Uint8Array;
      if (data.length === 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logLines.slice(-30).join('\n'));
      files.push({ name: plan.output.name, data });
      await ff.deleteFile(plan.output.name);
    } else {
      const { prefix, ext } = plan.output;
      const names = (await ff.listDir('.'))
        .map((entry) => entry.name)
        .filter((name) => name.startsWith(prefix) && name.endsWith(`.${ext}`) && !plan.inputs.includes(name))
        .sort();
      for (const name of names) {
        files.push({ name, data: (await ff.readFile(name)) as Uint8Array });
        await ff.deleteFile(name);
      }
      if (files.length === 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logLines.slice(-30).join('\n'));
    }
    for (const name of written) await removeQuietly(ff, name);
    return { files };
  } catch (err) {
    // A failed or cancelled run can leave the instance broken: start the next one fresh.
    resetFfmpeg();
    if (cancelRequested) throw new FfmpegError('cancelled');
    if (err instanceof FfmpegError) throw err;
    throw new FfmpegError(classifyFailure(`${logLines.join('\n')}\n${String(err)}`), `${logLines.slice(-30).join('\n')}\n${String(err)}`);
  } finally {
    lineListener = null;
  }
}

/**
 * Delete a file from ffmpeg's in-memory disk. A missing file is the only way this fails, and it leaves nothing to
 * clean up, so the failure is not worth a report.
 */
async function removeQuietly(ff: FFmpeg, name: string): Promise<void> {
  try {
    await ff.deleteFile(name);
  } catch {
    // Already gone.
  }
}

/** Length, picture size and streams of a file, from ffmpeg's reading of it (decodes nothing). */
export async function probe(file: Blob, ext: string, onLoadProgress?: (p: LoadProgress) => void): Promise<ProbeInfo> {
  const ff = await loadFfmpeg(onLoadProgress);
  const name = inputName(ext);
  logLines = [];
  try {
    await ff.writeFile(name, new Uint8Array(await file.arrayBuffer()));
    // `-t 0 -f null -` reads the headers and writes nothing, and exits cleanly.
    await ff.exec(['-i', name, '-t', '0', '-f', 'null', '-']);
    await removeQuietly(ff, name);
    return parseProbe(logLines.join('\n'));
  } catch {
    resetFfmpeg();
    return parseProbe(logLines.join('\n'));
  }
}
