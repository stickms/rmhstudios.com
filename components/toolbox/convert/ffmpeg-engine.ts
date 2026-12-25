/**
 * ffmpeg.wasm for the file tools, loaded on first use and served from this site (never a CDN: SR6). The core is about
 * 28 MB of WebAssembly (about 10 MB compressed over the wire), fetched once with a progress report and then kept by the
 * browser's cache, since its file name carries a content hash. It runs in a Web Worker, so the page stays responsive.
 *
 * It comes in two builds. A browser with JavaScript Promise Integration gets the one made for it, which is faster and
 * 2 MB less to download; the others, and one that fails to start it, get the standard build.
 *
 * One instance runs one job at a time. Cancelling terminates the worker; so does any failed run, because a failed run
 * can leave the instance unusable (measured 2026-12-18: the next run on it crashed). The next job loads a fresh one,
 * from the cached WebAssembly.
 */
// Imported with the tool, not on first use: these are a small class and three addresses. As lazy chunks, one that failed
// to load made the site's stale-build recovery reload the page, and the visitor's files went with it.
import standardCoreURL from '@ffmpeg/core?url';
import jspiCoreURL from '@ffmpeg/core/jspi?url';
import jspiWasmURL from '@ffmpeg/core/jspi/wasm?url';
import standardWasmURL from '@ffmpeg/core/wasm?url';
import { FFmpeg } from '@ffmpeg/ffmpeg';
import classWorkerURL from '@ffmpeg/ffmpeg/worker?worker&url';
import { DownloadError, download, type LoadProgress } from '@/lib/toolbox/convert/download';
import { classifyFailure, logTail, parseProbe, type FfmpegFailure, type ProbeInfo } from '@/lib/toolbox/convert/ffmpeg-log';
import { inputName, type FfmpegPlan } from '@/lib/toolbox/convert/ffmpeg-args';

export class FfmpegError extends Error {
  constructor(
    /**
     * `load-failed`: the converter could not be downloaded. `outdated`: this page is older than the site's current
     * build, whose files have other names. `start-failed`: it was downloaded, and this browser could not run it.
     */
    readonly reason: FfmpegFailure | 'cancelled' | 'load-failed' | 'outdated' | 'start-failed',
    readonly log = '',
  ) {
    super(reason);
  }
}

export type { LoadProgress };

/** Starting takes about a second; a worker that has said nothing for this long never will (its errors are not relayed). */
const START_TIMEOUT_MS = 60_000;

interface Core {
  js: string;
  wasm: string;
}
const STANDARD: Core = { js: standardCoreURL, wasm: standardWasmURL };
const JSPI: Core = { js: jspiCoreURL, wasm: jspiWasmURL };
/** The build in use, chosen on the first load. */
let core: Core | null = null;

let instance: Promise<FFmpeg> | null = null;
let current: FFmpeg | null = null;
/** Stops the download or start in progress. */
let loading: AbortController | null = null;
let wasmBlobUrl: string | null = null;
let logLines: string[] = [];
let lineListener: ((line: string) => void) | null = null;
/** Told the seconds of output written so far, a few times a second. */
let timeListener: ((seconds: number) => void) | null = null;

/** The WebAssembly as a blob URL, fetched once with progress. */
async function wasmUrl(url: string, signal: AbortSignal, onProgress?: (p: LoadProgress) => void): Promise<string> {
  if (wasmBlobUrl) return wasmBlobUrl;
  const chunks = await download(url, { signal, onProgress });
  wasmBlobUrl = URL.createObjectURL(new Blob(chunks as BlobPart[], { type: 'application/wasm' }));
  return wasmBlobUrl;
}

/** Start `ff`, or throw: when it reports an error, when `signal` aborts, and when it never answers. */
async function startFfmpeg(ff: FFmpeg, coreURL: string, wasmURL: string, signal: AbortSignal): Promise<void> {
  const stop = new AbortController();
  const abort = () => stop.abort();
  signal.addEventListener('abort', abort);
  const timer = setTimeout(abort, START_TIMEOUT_MS);
  try {
    await ff.load({ coreURL: new URL(coreURL, location.href).href, wasmURL, classWorkerURL }, { signal: stop.signal });
  } finally {
    clearTimeout(timer);
    signal.removeEventListener('abort', abort);
  }
}

function loadError(err: unknown, cancelled: boolean): FfmpegError {
  if (cancelled) return new FfmpegError('cancelled');
  if (err instanceof DownloadError) {
    return new FfmpegError(err.reason === 'missing' ? 'outdated' : 'load-failed', err.message);
  }
  return new FfmpegError(classifyFailure(String(err)) === 'memory' ? 'memory' : 'start-failed', String(err));
}

/** The loaded instance, loading it the first time (or after a reset). */
export function loadFfmpeg(onProgress?: (p: LoadProgress) => void): Promise<FFmpeg> {
  if (instance) return instance;
  // Without WebAssembly (some locked-down browsers), do not spend the download.
  if (typeof WebAssembly === 'undefined') return Promise.reject(new FfmpegError('start-failed', 'WebAssembly is not available'));
  const controller = new AbortController();
  const { signal } = controller;
  loading = controller;
  const start = async (chosen: Core): Promise<FFmpeg> => {
    let ff: FFmpeg | null = null;
    try {
      // The worker loads its two scripts itself and reports nothing when one is missing. Fetching them here first puts
      // them in the browser's cache, with the same second tries, and tells a dropped connection from an old page.
      const [wasmURL] = await Promise.all([
        wasmUrl(chosen.wasm, signal, onProgress),
        download(classWorkerURL, { signal }),
        download(chosen.js, { signal }),
      ]);
      ff = new FFmpeg();
      ff.on('log', ({ message }) => {
        // The progress lines arrive together at the end, joined by carriage returns: keep the last of them.
        const line = message.slice(message.lastIndexOf('\r') + 1);
        logLines.push(line);
        if (logLines.length > 400) logLines = logLines.slice(-200);
        lineListener?.(line);
      });
      ff.on('progress', ({ time }) => timeListener?.(time / 1_000_000));
      await startFfmpeg(ff, chosen.js, wasmURL, signal);
      return ff;
    } catch (err) {
      ff?.terminate();
      throw err;
    }
  };
  instance = (async () => {
    try {
      core ??= 'Suspending' in WebAssembly ? JSPI : STANDARD;
      let ff: FFmpeg;
      try {
        ff = await start(core);
      } catch (err) {
        if (core === STANDARD || signal.aborted || err instanceof DownloadError) throw err;
        core = STANDARD;
        if (wasmBlobUrl) URL.revokeObjectURL(wasmBlobUrl);
        wasmBlobUrl = null;
        ff = await start(core);
      }
      current = ff;
      return ff;
    } catch (err) {
      const failure = loadError(err, signal.aborted);
      instance = null;
      // Stop the other downloads.
      controller.abort();
      throw failure;
    } finally {
      loading = null;
    }
  })();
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
  loading?.abort();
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
  /** Stops this run, whether it is waiting its turn or going. */
  signal?: AbortSignal;
}

export interface RunOutput {
  files: { name: string; data: Uint8Array }[];
}

let lastTurn: Promise<unknown> = Promise.resolve();
/** The instance's files and log are shared, so a run waits for the one before it to finish or fail. */
function inTurn<T>(run: () => Promise<T>): Promise<T> {
  const turn = lastTurn.then(run, run);
  lastTurn = turn;
  return turn;
}

/** Run `plan` on `inputs` (one blob per name in `plan.inputs`) and read back what it wrote. */
export function runPlan(plan: FfmpegPlan, inputs: readonly Blob[], opts: RunOptions = {}): Promise<RunOutput> {
  return inTurn(async () => {
    const { signal } = opts;
    if (signal?.aborted) throw new FfmpegError('cancelled');
    signal?.addEventListener('abort', cancelFfmpeg);
    try {
      return await runNow(plan, inputs, opts);
    } finally {
      signal?.removeEventListener('abort', cancelFfmpeg);
    }
  });
}

async function runNow(plan: FfmpegPlan, inputs: readonly Blob[], opts: RunOptions): Promise<RunOutput> {
  const ff = await loadFfmpeg(opts.onLoadProgress);
  cancelRequested = false;
  logLines = [];
  let duration = plan.span ?? opts.duration ?? null;
  lineListener = (line) => {
    if (duration == null) duration = parseProbe(line).duration;
  };
  timeListener = (seconds) => {
    if (duration && duration > 0 && seconds >= 0) opts.onProgress?.(Math.min(1, seconds / duration));
  };
  const written: string[] = [];
  try {
    for (let i = 0; i < plan.inputs.length; i++) {
      // writeFile transfers the buffer to the worker, so every run reads the file afresh.
      await ff.writeFile(plan.inputs[i]!, new Uint8Array(await inputs[i]!.arrayBuffer()));
      written.push(plan.inputs[i]!);
    }
    if (plan.extra) {
      await ff.writeFile(plan.extra.name, plan.extra.text);
      written.push(plan.extra.name);
    }
    const code = await ff.exec(plan.args);
    if (code !== 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logTail(logLines));
    const files: RunOutput['files'] = [];
    if (plan.output.kind === 'file') {
      const data = (await ff.readFile(plan.output.name)) as Uint8Array;
      if (data.length === 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logTail(logLines));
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
      if (files.length === 0) throw new FfmpegError(classifyFailure(logLines.join('\n')), logTail(logLines));
    }
    for (const name of written) await removeQuietly(ff, name);
    return { files };
  } catch (err) {
    // A failed or cancelled run can leave the instance broken: start the next one fresh.
    resetFfmpeg();
    if (cancelRequested) throw new FfmpegError('cancelled');
    if (err instanceof FfmpegError) throw err;
    throw new FfmpegError(classifyFailure(`${logLines.join('\n')}\n${String(err)}`), `${logTail(logLines)}\n${String(err)}`);
  } finally {
    lineListener = null;
    timeListener = null;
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
export function probe(file: Blob, ext: string, onLoadProgress?: (p: LoadProgress) => void): Promise<ProbeInfo> {
  return inTurn(() => probeNow(file, ext, onLoadProgress));
}

async function probeNow(file: Blob, ext: string, onLoadProgress?: (p: LoadProgress) => void): Promise<ProbeInfo> {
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
