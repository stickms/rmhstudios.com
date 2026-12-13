/**
 * Compose's engine host: builds the network, steps it on a timer at the asked speed, and posts frames. It runs inside
 * compose.worker.ts, or on the main thread when there is no Worker (hosts.ts), through the same `post`.
 *
 * Pacing: every ~16 ms it steps as much simulated time as the speed asks for (`speed` simulated ms per wall second;
 * 0 means as fast as it goes), but never more than 12 ms of wall time, so a large network slows down instead of
 * blocking; the measured speed is reported with each frame. Nothing is scheduled while paused.
 */
import { Recorder, buildNetwork, patchNetwork, projectionWeights, stepNetwork } from '@/lib/adaptive-intelligence/lab/kernel';
import type { Network } from '@/lib/adaptive-intelligence/lab/kernel';
import { DT } from '@/lib/adaptive-intelligence/lab/types';
import type { Composition } from '@/lib/adaptive-intelligence/lab/types';
import type { ComposeIn, ComposeOut } from './protocol';

type Post = (msg: ComposeOut, transfer?: Transferable[]) => void;

const BUDGET_MS = 12;
const TICK_MS = 16;
const BIN_MS = 5;

export function createComposeHost(post: Post) {
  let comp: Composition | null = null;
  let net: Network | null = null;
  let rec: Recorder | null = null;
  let running = false;
  let speed = 1000;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let last = 0;
  let owed = 0;
  let probe = 0;
  const samples: { wall: number; sim: number }[] = [];

  const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());

  function build(c: Composition) {
    const t0 = now();
    if (net && comp && patchNetwork(net, c) === 'patched') {
      comp = c;
      postBuilt(now() - t0, true);
      return;
    }
    comp = c;
    const r = buildNetwork(c);
    if (!r.ok) {
      net = null;
      rec = null;
      post({ type: 'error', reason: r.reason });
      stop();
      return;
    }
    net = r.net;
    rec = new Recorder(net.pops.length, BIN_MS);
    rec.probe = Math.min(probe, net.n - 1);
    postBuilt(now() - t0, false);
    frame();
  }

  function postBuilt(buildMs: number, patched: boolean) {
    if (!net) return;
    post({
      type: 'built',
      n: net.n,
      synapses: net.synapses,
      buildMs,
      rows: net.rows,
      pops: net.pops.map((p) => ({ id: p.id, start: p.start, size: p.end - p.start, rowStart: p.rowStart, rows: p.rows })),
      patched,
    });
  }

  function measured(): number {
    if (samples.length < 2) return 0;
    const a = samples[0]!;
    const b = samples[samples.length - 1]!;
    return b.wall > a.wall ? ((b.sim - a.sim) / (b.wall - a.wall)) * 1000 : 0;
  }

  function frame() {
    if (!net || !rec) return;
    const spikes = rec.spikes.slice(0, rec.nSpikes * 2);
    const bins = rec.bins.slice(0, rec.nBins * net.pops.length);
    const trace = rec.trace.slice(0, rec.nTrace);
    const nBins = rec.nBins;
    rec.clear();
    post(
      {
        type: 'frame',
        t: net.step * DT,
        spikes,
        binMs: BIN_MS,
        bins,
        nBins,
        trace,
        speed: running ? measured() : 0,
        running,
      },
      [spikes.buffer, bins.buffer, trace.buffer],
    );
  }

  function tick() {
    timer = null;
    if (!running || !net || !rec) return;
    const t = now();
    const wall = t - last;
    last = t;
    // Simulated ms wanted this tick: the speed's share of the wall time, plus what earlier ticks could not deliver
    // (held to 50 ms, so a slow network falls behind gracefully rather than racing to catch up).
    const want = speed > 0 ? Math.min(50, owed + (wall * speed) / 1000) : Infinity;
    let done = 0;
    const t0 = now();
    while (done + DT <= want && now() - t0 < BUDGET_MS) {
      const steps = Math.max(1, Math.min(20, Math.floor((want - done) / DT)));
      stepNetwork(net, steps, rec);
      done += steps * DT;
    }
    owed = speed > 0 ? Math.max(0, want - done) : 0;
    samples.push({ wall: t, sim: net.step * DT });
    while (samples.length > 2 && samples[0]!.wall < t - 1000) samples.shift();
    frame();
    timer = setTimeout(tick, TICK_MS);
  }

  function start() {
    if (running || !net) return;
    running = true;
    last = now();
    owed = 0;
    samples.length = 0;
    timer = setTimeout(tick, 0);
  }
  function stop() {
    running = false;
    if (timer) clearTimeout(timer);
    timer = null;
    samples.length = 0;
  }

  return {
    onMessage(msg: ComposeIn) {
      switch (msg.type) {
        case 'load':
          build(msg.comp);
          break;
        case 'run':
          speed = msg.speed;
          start();
          break;
        case 'pause':
          stop();
          frame();
          break;
        case 'step':
          stop();
          if (net && rec) {
            stepNetwork(net, Math.max(1, Math.round(msg.ms / DT)), rec);
            frame();
          }
          break;
        case 'reset':
          if (comp) {
            const c = comp;
            net = null;
            build(c);
          }
          break;
        case 'probe':
          probe = Math.max(0, msg.cell | 0);
          if (rec && net) rec.probe = Math.min(probe, net.n - 1);
          break;
        case 'weights': {
          if (!net) break;
          const w = projectionWeights(net, msg.proj);
          let max = 0;
          for (let i = 0; i < w.length; i++) if (w[i]! > max) max = w[i]!;
          const hist = new Array<number>(24).fill(0);
          if (max > 0) for (let i = 0; i < w.length; i++) hist[Math.min(23, Math.floor((w[i]! / max) * 24))]!++;
          post({ type: 'weights', proj: msg.proj, hist, max, count: w.length });
          break;
        }
      }
    },
    dispose() {
      stop();
      net = null;
      rec = null;
    },
  };
}
