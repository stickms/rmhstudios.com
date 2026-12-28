/**
 * The brain worker: fetches the connectome when the page asks (never before), decodes it, and runs the network in
 * slices of at most ~12 ms of compute, posting a frame about every 66 ms of wall time. Between slices it yields to
 * the message queue, so a pause, a step or a new drive arrives within one slice. `speed` caps brain time per wall
 * time (Infinity runs flat out); when the device cannot keep up it runs as fast as it can and says so in the frame.
 * It never touches `document` or `window`.
 */
import { compileWasm } from '@/lib/core/compile-wasm';
import { decodeGraph, maybeGunzip } from './graph';
import type { FlyMeta, FromWorker, ToWorker } from './protocol';
import { BrainRunner } from './runner';
import coreUrl from './wasm/fly_core.wasm?url';

interface WorkerScope {
  postMessage: (message: FromWorker, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: ToWorker }) => void) => void;
}
const scope = globalThis as unknown as WorkerScope;

const SLICE_MS = 12;
const FRAME_MS = 66;
const STEPS_PER_CHECK = 20;

let runner: BrainRunner | null = null;
let running = false;
let speed = 1;
let timer: ReturnType<typeof setTimeout> | null = null;
// pacing: brain time is held to `speed` x wall time since the anchor
let anchorWall = 0;
let anchorBrain = 0;
let lastFrameWall = 0;
// measured over a sliding second: brain ms advanced, wall ms elapsed, wall ms spent computing
const hist: { wall: number; brain: number; busy: number }[] = [];

function post(msg: FromWorker, transfer: Transferable[] = []): void {
  scope.postMessage(msg, transfer);
}

function measure(): { rtf: number; capacity: number } {
  if (hist.length < 2) return { rtf: 0, capacity: 0 };
  const a = hist[0]!;
  const b = hist[hist.length - 1]!;
  const wall = b.wall - a.wall;
  const brain = b.brain - a.brain;
  const busy = b.busy - a.busy;
  return { rtf: wall > 0 ? brain / wall : 0, capacity: busy > 0 ? brain / busy : 0 };
}

let busyTotal = 0;
function note(): void {
  const now = performance.now();
  hist.push({ wall: now, brain: runner!.timeMs, busy: busyTotal });
  while (hist.length > 2 && now - hist[0]!.wall > 1000) hist.shift();
}

function sendFrame(): void {
  if (!runner) return;
  const m = measure();
  const msg = runner.endFrame({ rtf: m.rtf, capacity: m.capacity, running });
  post(msg, [msg.rates.buffer, msg.counts.buffer, msg.classHz.buffer, msg.raster.buffer, msg.dots.buffer]);
  lastFrameWall = performance.now();
}

// A zero-delay yield through a MessageChannel: nested setTimeout(0) is clamped to 4 ms, a quarter of each slice.
const yieldChannel = new MessageChannel();
let yieldPending = false;
yieldChannel.port1.onmessage = () => {
  yieldPending = false;
  tick();
};

function schedule(delay: number): void {
  if (timer !== null) clearTimeout(timer);
  timer = null;
  if (delay <= 0) {
    if (!yieldPending) {
      yieldPending = true;
      yieldChannel.port2.postMessage(null);
    }
  } else timer = setTimeout(tick, delay);
}

function tick(): void {
  timer = null;
  if (!runner || !running) return;
  const start = performance.now();
  const dt = runner.brain.p.dt;
  // more than 200 ms behind the cap: let the debt go rather than race to repay it later
  if (Number.isFinite(speed) && anchorBrain + (start - anchorWall) * speed - runner.timeMs > 200) {
    anchorWall = start;
    anchorBrain = runner.timeMs;
  }
  while (performance.now() - start < SLICE_MS) {
    const target = Number.isFinite(speed) ? anchorBrain + (performance.now() - anchorWall) * speed : Infinity;
    if (runner.timeMs >= target) break;
    const steps = Number.isFinite(target)
      ? Math.max(1, Math.min(STEPS_PER_CHECK, Math.ceil((target - runner.timeMs) / dt)))
      : STEPS_PER_CHECK;
    runner.run(steps);
  }
  const end = performance.now();
  busyTotal += end - start;
  note();
  if (end - lastFrameWall >= FRAME_MS) sendFrame();
  // ahead of the cap: sleep until the next frame is due; otherwise yield and continue
  const ahead = Number.isFinite(speed) && runner.timeMs >= anchorBrain + (end - anchorWall) * speed;
  schedule(ahead ? Math.max(4, FRAME_MS - (end - lastFrameWall)) : 0);
}

function startRun(nextSpeed: number): void {
  speed = nextSpeed > 0 ? nextSpeed : Infinity;
  anchorWall = performance.now();
  anchorBrain = runner ? runner.timeMs : 0;
  hist.length = 0;
  busyTotal = 0;
  running = true;
  schedule(0);
}

async function load(url: string, metaUrl: string, seed: number): Promise<void> {
  const core = compileWasm(coreUrl);
  // Awaited once the connectome is here; a failure before then must not count as unhandled.
  core.catch(() => {});
  const metaRes = await fetch(metaUrl);
  if (!metaRes.ok) throw new Error(`The neuron list did not load (HTTP ${metaRes.status}).`);
  const meta = (await metaRes.json()) as FlyMeta;
  const res = await fetch(url);
  if (!res.ok || !res.body) throw new Error(`The connectome did not load (HTTP ${res.status}).`);
  const total = Number(res.headers.get('content-length')) || meta.bytes;
  const reader = res.body.getReader();
  const chunks: Uint8Array[] = [];
  let loaded = 0;
  let lastPost = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    loaded += value.byteLength;
    const now = performance.now();
    if (now - lastPost > 80) {
      post({ type: 'progress', loaded, total, phase: 'download' });
      lastPost = now;
    }
  }
  post({ type: 'progress', loaded, total, phase: 'decode' });
  const t0 = performance.now();
  const joined = new Uint8Array(loaded);
  let off = 0;
  for (const c of chunks) {
    joined.set(c, off);
    off += c.byteLength;
  }
  const raw = await maybeGunzip(joined.buffer);
  const graph = decodeGraph(raw);
  if (graph.n !== meta.neurons || graph.targets.length !== meta.edges) {
    throw new Error('The connectome file does not match its neuron list.');
  }
  runner = new BrainRunner(await core, graph, meta, seed);
  const decodeMs = performance.now() - t0;
  post({
    type: 'ready',
    meta,
    cls: graph.cls.slice(),
    pos: graph.pos.slice(),
    classSize: runner.classSize.slice(),
    fixedRows: runner.fixedRows.slice(),
    decodeMs,
  });
  sendFrame();
}

scope.addEventListener('message', (event) => {
  const msg = event.data;
  if (msg.type === 'load') {
    load(msg.url, msg.metaUrl, msg.seed).catch((err: unknown) =>
      post({ type: 'error', message: err instanceof Error ? err.message : String(err) }),
    );
    return;
  }
  if (!runner) return;
  switch (msg.type) {
    case 'run':
      startRun(msg.speed);
      break;
    case 'pause':
      running = false;
      if (timer !== null) clearTimeout(timer);
      timer = null;
      sendFrame();
      break;
    case 'step': {
      running = false;
      if (timer !== null) clearTimeout(timer);
      timer = null;
      const t0 = performance.now();
      runner.run(Math.round(msg.ms / runner.brain.p.dt));
      busyTotal += performance.now() - t0;
      sendFrame();
      break;
    }
    case 'drive':
      runner.setDrive(msg.name, msg.rate);
      break;
    case 'noise':
      runner.brain.noiseHz = Math.max(0, msg.hz);
      break;
    case 'reset':
      runner.reset();
      anchorWall = performance.now();
      anchorBrain = 0;
      hist.length = 0;
      sendFrame();
      break;
  }
});
