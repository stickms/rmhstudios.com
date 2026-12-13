/**
 * The fly simulator: the FlyWire connectome running as a spiking network in a worker, a body and controller on the
 * page, the arena, and the instruments. Nothing is fetched or started until the reader presses Start (the size of the
 * download is on the button's line). Running, the worker posts a frame about 15 times a second; each frame steps the
 * body in brain time, sends the world's stimuli back as Poisson rates, and redraws the panels. The arena's own loop
 * (arena.ts) interpolates between frames.
 *
 * Stops: the worker and the arena pause when the simulator scrolls out of view or the tab is hidden, and resume when
 * it is back (under Still they stay paused until the reader presses Start). Live numbers are written to their nodes
 * at 4 Hz rather than re-rendering React at the frame rate.
 */
import { useCallback, useEffect, useImperativeHandle, useRef, useState } from 'react';
import type { Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { mulberry32 } from '@/lib/core/rng';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { createBrainClient } from '@/lib/adaptive-intelligence/fly/client';
import type { BrainClient } from '@/lib/adaptive-intelligence/fly/client';
import { CONTROLLER, createWorld, drives as worldDrives, stepWorld } from '@/lib/adaptive-intelligence/fly/body';
import type { Behaviour, Drives, World } from '@/lib/adaptive-intelligence/fly/body';
import { FLY_DATASET } from '@/lib/adaptive-intelligence/fly/dataset';
import { R, RASTER_ROWS } from '@/lib/adaptive-intelligence/fly/protocol';
import type { FlyMeta, FrameMsg, FromWorker, ReadyMsg } from '@/lib/adaptive-intelligence/fly/protocol';
import { SHIU_PARAMS } from '@/lib/adaptive-intelligence/fly/params';
import { useStill } from '../motion/prefers';
import { Arena, poseOf } from './arena';
import type { ArenaView } from './arena';
import { BrainMapPanel, RasterPanel, TracePanel, readInks } from './panels';

export interface SimulatorHandle {
  start(): void;
}

type Phase = 'idle' | 'loading' | 'ready' | 'error';
type Speed = 0.25 | 0.5 | 1 | 0;

const LANES = ['walk', 'left', 'right', 'back', 'feed', 'groom', 'escape'] as const;
type Lane = (typeof LANES)[number];
const LANE_MAX: Record<Lane, number> = { walk: 160, left: 60, right: 60, back: 40, feed: 100, groom: 40, escape: 200 };

function laneValue(lane: Lane, r: Float32Array): number {
  switch (lane) {
    case 'walk':
      return (r[R.p9L]! + r[R.p9R]!) / 2;
    case 'left':
      return r[R.dna01L]! + r[R.dna02L]!;
    case 'right':
      return r[R.dna01R]! + r[R.dna02R]!;
    case 'back':
      return (r[R.mdnL]! + r[R.mdnR]!) / 2;
    case 'feed':
      return Math.max(r[R.mn9L]!, r[R.mn9R]!);
    case 'groom':
      return Math.max(r[R.adn1L]!, r[R.adn1R]!, r[R.abn1L]!, r[R.abn1R]!, r[R.adn2L]!, r[R.adn2R]!);
    case 'escape':
      return Math.max(r[R.gfL]!, r[R.gfR]!);
  }
}

const MB = (bytes: number) => bytes / 1e6;

export function Simulator({ ref }: { ref?: Ref<SimulatorHandle> }) {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const still = useStill();

  const [phase, setPhase] = useState<Phase>('idle');
  const [progress, setProgress] = useState<{ loaded: number; total: number; decode: boolean }>({
    loaded: 0,
    total: FLY_DATASET.bytes,
    decode: false,
  });
  const [error, setError] = useState('');
  const [running, setRunning] = useState(false);
  const [speed, setSpeed] = useState<Speed>(1);
  const [view, setView] = useState<ArenaView>('follow');
  const [noise, setNoise] = useState(0);
  const [walk, setWalk] = useState(true);
  const [behaviour, setBehaviour] = useState<Behaviour>('stand');
  const [stim, setStim] = useState({ sugar: false, tasting: false, touch: false, loom: false });
  const [flat, setFlat] = useState(false);
  const [classes, setClasses] = useState<{ name: string; hz: number }[]>([]);
  // the gate folds away after the network is built: shown, inert, while its animation runs, then gone
  const [gateGone, setGateGone] = useState(false);

  const rootRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLDivElement>(null);
  const gateRef = useRef<HTMLDivElement>(null);
  const mainBtn = useRef<HTMLButtonElement>(null);
  const rasterRef = useRef<HTMLCanvasElement>(null);
  const mapBaseRef = useRef<HTMLCanvasElement>(null);
  const mapGlowRef = useRef<HTMLCanvasElement>(null);
  const laneCanvas = useRef<Partial<Record<Lane, HTMLCanvasElement | null>>>({});
  const laneValueEl = useRef<Partial<Record<Lane, HTMLElement | null>>>({});
  const out = useRef<Record<'time' | 'rtf' | 'cap' | 'spikes' | 'active', HTMLElement | null>>({
    time: null,
    rtf: null,
    cap: null,
    spikes: null,
    active: null,
  });

  const client = useRef<BrainClient | null>(null);
  const arena = useRef<Arena | null>(null);
  const raster = useRef<RasterPanel | null>(null);
  const traces = useRef<Partial<Record<Lane, TracePanel>>>({});
  const map = useRef<BrainMapPanel | null>(null);
  const meta = useRef<FlyMeta | null>(null);
  const world = useRef<World>(createWorld());
  const loomAt = useRef({ x: 0, y: 0 });
  const sent = useRef<Partial<Drives>>({});
  const rand = useRef(mulberry32(783));
  const wantRun = useRef(false);
  const visible = useRef(true);
  const lastText = useRef(0);
  const speedRef = useRef<Speed>(1);
  const classNames = useRef<string[]>([]);
  const behaviourRef = useRef<Behaviour>('stand');
  const stimRef = useRef(stim);
  const phaseRef = useRef<Phase>('idle');
  phaseRef.current = phase;
  speedRef.current = speed;

  const sendDrives = useCallback((force = false) => {
    const c = client.current;
    if (!c) return;
    const d = worldDrives(world.current);
    for (const k of ['p9L', 'p9R', 'sugar', 'jon', 'loom'] as const) {
      const prev = sent.current[k];
      if (force || prev === undefined || Math.abs(prev - d[k]) > Math.max(0.5, 0.04 * d[k])) {
        c.send({ type: 'drive', name: k, rate: d[k] });
        sent.current[k] = d[k];
      }
    }
  }, []);

  const writeText = useCallback(
    (msg: FrameMsg) => {
      const o = out.current;
      const sec = msg.t / 1000;
      if (o.time) o.time.textContent = `${lf.number(sec, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} s`;
      if (o.rtf) o.rtf.textContent = msg.running ? `${lf.number(msg.rtf, { maximumFractionDigits: 2 })}×` : '—';
      if (o.cap) o.cap.textContent = msg.capacity ? `${lf.number(msg.capacity, { maximumFractionDigits: 2 })}×` : '—';
      const ms = Math.max(1e-6, msg.t - msg.t0);
      if (o.spikes) o.spikes.textContent = lf.number(Math.round((msg.spikes / ms) * 1000));
      if (o.active) o.active.textContent = lf.number(msg.active);
      for (const lane of LANES) {
        const el = laneValueEl.current[lane];
        if (el) el.textContent = `${lf.number(laneValue(lane, msg.rates), { maximumFractionDigits: 0 })} Hz`;
      }
    },
    [lf],
  );

  const onFrame = useCallback(
    (msg: FrameMsg) => {
      const w = world.current;
      if (msg.t < w.t - 1) {
        world.current = createWorld();
        world.current.walking = w.walking;
      }
      const wd = world.current;
      let left = msg.t - wd.t;
      let gf = msg.counts[R.gfL]! + msg.counts[R.gfR]!;
      while (left > 1e-6) {
        const step = Math.min(10, left);
        stepWorld(wd, step, msg.rates, gf);
        gf = 0;
        left -= step;
      }
      wd.t = msg.t;
      sendDrives();
      const now = performance.now();
      arena.current?.push(poseOf(wd, loomAt.current), now);

      raster.current?.add(msg.raster, msg.t0, SHIU_PARAMS.dt);
      raster.current?.draw(msg.t);
      for (const lane of LANES) {
        const tr = traces.current[lane];
        tr?.add(msg.t, laneValue(lane, msg.rates));
        tr?.draw(msg.t);
      }
      map.current?.add(msg.dots);

      if (wd.fly.behaviour !== behaviourRef.current) {
        behaviourRef.current = wd.fly.behaviour;
        setBehaviour(wd.fly.behaviour);
      }
      const d = worldDrives(wd);
      const nextStim = { sugar: wd.drop !== null, tasting: d.sugar > 0, touch: d.jon > 0, loom: d.loom > 0 };
      const s0 = stimRef.current;
      if (
        nextStim.sugar !== s0.sugar ||
        nextStim.tasting !== s0.tasting ||
        nextStim.touch !== s0.touch ||
        nextStim.loom !== s0.loom
      ) {
        stimRef.current = nextStim;
        setStim(nextStim);
      }
      if (now - lastText.current > 250 || !msg.running) {
        lastText.current = now;
        writeText(msg);
        setClasses(classNames.current.map((name, i) => ({ name, hz: msg.classHz[i] ?? 0 })));
      }
    },
    [sendDrives, writeText],
  );

  const onReady = useCallback(
    async (msg: ReadyMsg) => {
      meta.current = msg.meta;
      classNames.current = msg.meta.classes;
      const root = rootRef.current;
      const canvas = canvasRef.current;
      if (!root || !canvas) return;
      const inks = readInks(root);
      if (rasterRef.current) raster.current = new RasterPanel(rasterRef.current, RASTER_ROWS, msg.fixedRows.length, inks);
      for (const lane of LANES) {
        const c = laneCanvas.current[lane];
        if (c) traces.current[lane] = new TracePanel(c, inks, LANE_MAX[lane]);
      }
      if (mapBaseRef.current && mapGlowRef.current) {
        map.current = new BrainMapPanel(mapBaseRef.current, mapGlowRef.current, msg.pos, inks);
      }
      const a = await Arena.create(canvas, { still });
      arena.current = a;
      a.setView(view);
      a.setVisible(visible.current);
      setFlat(a.flat);
      a.element.addEventListener('pointerup', (e) => {
        if (e.button !== 0) return;
        const p = a.pick(e.clientX, e.clientY);
        if (!p) return;
        if (Math.hypot(p.x, p.y) > CONTROLLER.arenaRadius - 2.5) return;
        world.current.drop = { x: p.x, y: p.y, amount: 1 };
        sendDrives();
        arena.current?.push(poseOf(world.current, loomAt.current), performance.now());
      });
      // focus was on the gate's Start, which is about to go: hand it to the Pause button in its place
      if (gateRef.current?.contains(document.activeElement)) mainBtn.current?.focus({ preventScroll: true });
      setPhase('ready');
      sendDrives(true);
      client.current?.send({ type: 'noise', hz: noise });
      wantRun.current = true;
      client.current?.send({ type: 'run', speed: speedRef.current });
      setRunning(true);
      a.setRunning(true);
    },
    // view, noise and still are read once at start; later changes have their own effects
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [sendDrives],
  );

  const handle = useCallback(
    (msg: FromWorker) => {
      switch (msg.type) {
        case 'progress':
          setProgress({ loaded: msg.loaded, total: msg.total, decode: msg.phase === 'decode' });
          break;
        case 'ready':
          void onReady(msg);
          break;
        case 'frame':
          onFrame(msg);
          break;
        case 'error':
          setError(msg.message);
          setPhase('error');
          break;
      }
    },
    [onFrame, onReady],
  );

  const load = useCallback(() => {
    if (client.current) return;
    setPhase('loading');
    setError('');
    client.current = createBrainClient(handle, (m) => {
      setError(m);
      setPhase('error');
    });
    client.current.send({
      type: 'load',
      url: FLY_DATASET.url,
      metaUrl: FLY_DATASET.metaUrl,
      seed: 783,
    });
  }, [handle]);

  const run = useCallback(() => {
    if (phaseRef.current === 'idle' || phaseRef.current === 'error') {
      if (phaseRef.current === 'error') {
        client.current?.terminate();
        client.current = null;
      }
      load();
      return;
    }
    if (phaseRef.current !== 'ready') return;
    wantRun.current = true;
    setRunning(true);
    arena.current?.setRunning(true);
    if (visible.current && !document.hidden) client.current?.send({ type: 'run', speed: speedRef.current });
  }, [load]);

  const pause = useCallback(() => {
    wantRun.current = false;
    setRunning(false);
    arena.current?.setRunning(false);
    client.current?.send({ type: 'pause' });
  }, []);

  useImperativeHandle(ref, () => ({ start: run }), [run]);

  // off screen or hidden: pause the worker and the arena; back: resume what the reader had running
  useEffect(() => {
    const root = rootRef.current;
    if (!root) return;
    const apply = () => {
      const on = visible.current && !document.hidden;
      arena.current?.setVisible(visible.current);
      if (!client.current || phaseRef.current !== 'ready') return;
      if (!on) {
        if (wantRun.current) client.current.send({ type: 'pause' });
        arena.current?.setRunning(false);
        if (still && wantRun.current) {
          wantRun.current = false;
          setRunning(false);
        }
      } else if (wantRun.current) {
        client.current.send({ type: 'run', speed: speedRef.current });
        arena.current?.setRunning(true);
      }
    };
    const io = new IntersectionObserver((entries) => {
      visible.current = entries.some((e) => e.isIntersecting);
      apply();
    });
    io.observe(root);
    document.addEventListener('visibilitychange', apply);
    return () => {
      io.disconnect();
      document.removeEventListener('visibilitychange', apply);
    };
  }, [still]);

  useEffect(() => {
    arena.current?.setStill(still);
  }, [still]);

  // the gate's closing animation (fly.css); with none to run (Still, reduced motion) it goes at once
  useEffect(() => {
    if (phase !== 'ready' || gateGone) return;
    const el = gateRef.current;
    if (!el || getComputedStyle(el).animationName === 'none') {
      setGateGone(true);
      return;
    }
    const done = () => setGateGone(true);
    el.addEventListener('animationend', done, { once: true });
    const timer = window.setTimeout(done, 400);
    return () => {
      el.removeEventListener('animationend', done);
      window.clearTimeout(timer);
    };
  }, [phase, gateGone]);

  useEffect(
    () => () => {
      client.current?.terminate();
      client.current = null;
      arena.current?.dispose();
      arena.current = null;
    },
    [],
  );

  const chooseSpeed = (s: Speed) => {
    setSpeed(s);
    speedRef.current = s;
    if (wantRun.current && visible.current) client.current?.send({ type: 'run', speed: s });
  };
  const chooseView = (v: ArenaView) => {
    setView(v);
    arena.current?.setView(v);
  };
  const step = () => {
    pause();
    client.current?.send({ type: 'step', ms: 10 });
  };
  const reset = () => {
    const walking = world.current.walking;
    world.current = createWorld();
    world.current.walking = walking;
    sent.current = {};
    raster.current?.clear();
    for (const lane of LANES) traces.current[lane]?.clear();
    map.current?.clear();
    client.current?.send({ type: 'reset' });
    sendDrives(true);
  };
  const placeSugar = () => {
    const f = world.current.fly;
    const r = rand.current;
    for (let tries = 0; tries < 20; tries++) {
      const a = f.heading + (r() - 0.5) * 2.2;
      const d = 7 + r() * 7;
      const x = f.x + Math.cos(a) * d;
      const y = f.y + Math.sin(a) * d;
      if (Math.hypot(x, y) < CONTROLLER.arenaRadius - 3) {
        world.current.drop = { x, y, amount: 1 };
        break;
      }
    }
    sendDrives();
    arena.current?.push(poseOf(world.current, loomAt.current), performance.now());
  };
  const touch = () => {
    world.current.touchUntil = world.current.t + CONTROLLER.touchMs;
    sendDrives();
  };
  const loom = () => {
    world.current.loomStart = world.current.t;
    loomAt.current = { x: world.current.fly.x, y: world.current.fly.y };
    sendDrives();
  };
  const changeNoise = (hz: number) => {
    setNoise(hz);
    client.current?.send({ type: 'noise', hz });
  };
  const changeWalk = (on: boolean) => {
    setWalk(on);
    world.current.walking = on;
    sendDrives();
  };

  const ready = phase === 'ready';
  const behaviourWord: Record<Behaviour, string> = {
    stand: t('fly.do.stand', { defaultValue: 'Standing' }),
    walk: t('fly.do.walk', { defaultValue: 'Walking' }),
    feed: t('fly.do.feed', { defaultValue: 'Feeding' }),
    groom: t('fly.do.groom', { defaultValue: 'Grooming' }),
    jump: t('fly.do.jump', { defaultValue: 'Taking off' }),
  };
  const behaviourGlyph: Record<Behaviour, string> = { stand: '■', walk: '▶', feed: '●', groom: '◆', jump: '▲' };
  const laneLabel: Record<Lane, string> = {
    walk: t('fly.lane.walk', { defaultValue: 'P9, forward walking' }),
    left: t('fly.lane.left', { defaultValue: 'DNa01 and DNa02, left' }),
    right: t('fly.lane.right', { defaultValue: 'DNa01 and DNa02, right' }),
    back: t('fly.lane.back', { defaultValue: 'MDN, backward walking' }),
    feed: t('fly.lane.feed', { defaultValue: 'MN9, proboscis' }),
    groom: t('fly.lane.groom', { defaultValue: 'aDN1, aBN1, aDN2, grooming' }),
    escape: t('fly.lane.escape', { defaultValue: 'Giant fiber, takeoff' }),
  };
  const className = (id: string): string => {
    switch (id) {
      case 'sensory':
        return t('fly.class.sensory', { defaultValue: 'Sensory' });
      case 'sensory_ascending':
        return t('fly.class.sensory-ascending', { defaultValue: 'Sensory ascending' });
      case 'ascending':
        return t('fly.class.ascending', { defaultValue: 'Ascending' });
      case 'central':
        return t('fly.class.central', { defaultValue: 'Central brain' });
      case 'visual_projection':
        return t('fly.class.visual-projection', { defaultValue: 'Visual projection' });
      case 'visual_centrifugal':
        return t('fly.class.visual-centrifugal', { defaultValue: 'Visual centrifugal' });
      case 'optic':
        return t('fly.class.optic', { defaultValue: 'Optic lobe' });
      case 'descending':
        return t('fly.class.descending', { defaultValue: 'Descending' });
      case 'motor':
        return t('fly.class.motor', { defaultValue: 'Motor' });
      case 'endocrine':
        return t('fly.class.endocrine', { defaultValue: 'Endocrine' });
      default:
        return t('fly.class.unknown', { defaultValue: 'Unannotated' });
    }
  };
  const maxClassHz = Math.max(1, ...classes.map((c) => c.hz));
  const size = lf.number(MB(FLY_DATASET.bytes), { maximumFractionDigits: 1 });

  return (
    <div ref={rootRef} className="fly-sim" data-phase={phase} data-running={running ? '' : undefined}>
      <dl className="fly-readouts" aria-label={t('fly.readouts.label', { defaultValue: 'The run' })}>
        <div>
          <dt>{t('fly.readouts.time', { defaultValue: 'Brain time' })}</dt>
          <dd ref={(el) => void (out.current.time = el)}>—</dd>
        </div>
        <div>
          <dt>{t('fly.readouts.rtf', { defaultValue: 'Against real time' })}</dt>
          <dd ref={(el) => void (out.current.rtf = el)}>—</dd>
        </div>
        <div>
          <dt>{t('fly.readouts.cap', { defaultValue: 'Flat out here' })}</dt>
          <dd ref={(el) => void (out.current.cap = el)}>—</dd>
        </div>
        <div>
          <dt>{t('fly.readouts.spikes', { defaultValue: 'Spikes per second' })}</dt>
          <dd ref={(el) => void (out.current.spikes = el)}>—</dd>
        </div>
        <div>
          <dt>{t('fly.readouts.active', { defaultValue: 'Neurons off rest' })}</dt>
          <dd ref={(el) => void (out.current.active = el)}>—</dd>
        </div>
      </dl>

      <div className="fly-rig">
        <div className="fly-stage">
          <div
            ref={canvasRef}
            className="fly-canvas-host"
            role="img"
            aria-label={t('fly.arena.alt', {
              defaultValue:
                'A round arena seen from above and behind a fruit fly. The fly walks, feeds at sugar, grooms its antennae and jumps, moved by the simulated brain.',
            })}
          />
          <span className="fly-corner" data-c="ss" aria-hidden="true" />
          <span className="fly-corner" data-c="se" aria-hidden="true" />
          <span className="fly-corner" data-c="es" aria-hidden="true" />
          <span className="fly-corner" data-c="ee" aria-hidden="true" />
          {ready ? (
            <p className="fly-doing" aria-live="polite">
              <span key={behaviour} className="fly-doing-word">
                <span className="fly-doing-glyph" aria-hidden="true">
                  {behaviourGlyph[behaviour]}
                </span>{' '}
                {behaviourWord[behaviour]}
              </span>
              {flat ? (
                <span className="fly-doing-note">
                  {t('fly.arena.flat', { defaultValue: 'Drawn from above, as this device runs no 3D view.' })}
                </span>
              ) : null}
            </p>
          ) : null}
          {gateGone ? null : (
            <div
              ref={gateRef}
              className="fly-gate"
              data-state={ready ? 'closing' : undefined}
              inert={ready}
            >
              {phase === 'idle' ? (
                <>
                  <p className="fly-gate-line">
                    {t('fly.gate.line', {
                      defaultValue: '{{neurons}} neurons and {{edges}} connections, run here in your browser.',
                      neurons: lf.number(FLY_DATASET.neurons),
                      edges: lf.number(FLY_DATASET.edges),
                    })}
                  </p>
                  {/* ui-handrolled-ok: the keynote scheme's blue pill on the stage; the kit's Button follows the site theme */}
                  <button type="button" className="ai-btn" onClick={run}>
                    {t('fly.start', { defaultValue: 'Start' })}
                  </button>
                  <p className="fly-gate-meta">
                    {t('fly.gate.size', {
                      defaultValue: 'Starting downloads {{size}} MB of connectome.',
                      size,
                    })}
                  </p>
                </>
              ) : phase !== 'error' ? (
                <div className="fly-load" role="status">
                  <p className="fly-gate-line">
                    {progress.decode
                      ? t('fly.gate.decode', { defaultValue: 'Building the network' })
                      : t('fly.gate.download', {
                          defaultValue: 'Downloading {{loaded}} of {{total}} MB',
                          loaded: lf.number(MB(progress.loaded), { maximumFractionDigits: 1 }),
                          total: lf.number(MB(progress.total), { maximumFractionDigits: 1 }),
                        })}
                  </p>
                  <progress
                    className="fly-progress"
                    max={progress.total}
                    value={progress.decode ? progress.total : progress.loaded}
                    aria-label={t('fly.gate.progress', { defaultValue: 'Download' })}
                  />
                </div>
              ) : (
                <div role="alert">
                  <p className="fly-gate-line">
                    {t('fly.gate.error', {
                      defaultValue: 'The connectome did not load. Check your connection and try again.',
                    })}
                  </p>
                  {error ? <p className="fly-gate-meta">{error}</p> : null}
                  {/* ui-handrolled-ok: the keynote scheme's blue pill on the stage; the kit's Button follows the site theme */}
                  <button type="button" className="ai-btn" onClick={run}>
                    {t('fly.retry', { defaultValue: 'Try again' })}
                  </button>
                </div>
              )}
            </div>
          )}
        </div>

        <aside className="fly-side" aria-labelledby="fly-map-h">
          <h3 id="fly-map-h" className="fly-panel-h">
            {t('fly.map.title', { defaultValue: 'Where the spikes are' })}
          </h3>
          <div className="fly-map">
            <canvas ref={mapBaseRef} className="fly-map-base" aria-hidden="true" />
            <canvas
              ref={mapGlowRef}
              className="fly-map-glow"
              role="img"
              aria-label={t('fly.map.alt', {
                defaultValue:
                  'The brain in outline, one faint point per neuron, with each spike of the last moment lit where its neuron sits.',
              })}
            />
            <span className="fly-map-side" data-side="l" aria-hidden="true">
              {t('fly.map.left', { defaultValue: 'L' })}
            </span>
            <span className="fly-map-side" data-side="r" aria-hidden="true">
              {t('fly.map.right', { defaultValue: 'R' })}
            </span>
          </div>
          <p className="fly-note">
            {t('fly.map.note', { defaultValue: 'Sides as the FlyWire annotations name them.' })}
          </p>
          <h3 className="fly-panel-h">{t('fly.classes.title', { defaultValue: 'Rate by class' })}</h3>
          <ul className="fly-classes">
            {classes.map((c) => (
              <li key={c.name}>
                <span className="fly-class-name">{className(c.name)}</span>
                <span className="fly-class-bar" aria-hidden="true">
                  <span style={{ inlineSize: `${Math.min(100, (c.hz / maxClassHz) * 100)}%` }} />
                </span>
                <span className="fly-class-hz">
                  {lf.number(c.hz, { minimumFractionDigits: 2, maximumFractionDigits: 2 })} Hz
                </span>
              </li>
            ))}
            {classes.length === 0 ? (
              <li className="fly-note">{t('fly.classes.empty', { defaultValue: 'No run yet.' })}</li>
            ) : null}
          </ul>
        </aside>
      </div>

      <div className="fly-controls">
        <div className="fly-group" role="group" aria-label={t('fly.controls.run', { defaultValue: 'Run' })}>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button ref={mainBtn} type="button" className="ai-btn fly-main" onClick={running ? pause : run} disabled={phase === 'loading'}>
            {running ? t('fly.pause', { defaultValue: 'Pause' }) : t('fly.start', { defaultValue: 'Start' })}
          </button>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button type="button" className="ai-btn ai-btn--ghost" onClick={step} disabled={!ready}>
            {t('fly.step', { defaultValue: 'Step 10 ms' })}
          </button>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button type="button" className="ai-btn ai-btn--ghost" onClick={reset} disabled={!ready}>
            {t('fly.reset', { defaultValue: 'Reset' })}
          </button>
        </div>

        <fieldset className="fly-seg">
          <legend className="fly-legend">{t('fly.speed.label', { defaultValue: 'Brain speed' })}</legend>
          <div className="fly-seg-in">
            {(
              [
                [0.25, t('fly.speed.quarter', { defaultValue: '¼×' })],
                [0.5, t('fly.speed.half', { defaultValue: '½×' })],
                [1, t('fly.speed.one', { defaultValue: '1×' })],
                [0, t('fly.speed.max', { defaultValue: 'Fastest' })],
              ] as const
            ).map(([s, label]) => (
              <label key={s} className="fly-seg-opt">
                {/* ui-handrolled-ok: a radio in the stage's segmented pill, drawn by fly.css */}
                <input type="radio" name="fly-speed" checked={speed === s} onChange={() => chooseSpeed(s)} />
                <span>{label}</span>
              </label>
            ))}
          </div>
        </fieldset>

        <fieldset className="fly-seg">
          <legend className="fly-legend">{t('fly.view.label', { defaultValue: 'Camera' })}</legend>
          <div className="fly-seg-in">
            {(
              [
                ['follow', t('fly.view.follow', { defaultValue: 'Follow' })],
                ['arena', t('fly.view.arena', { defaultValue: 'Arena' })],
              ] as const
            ).map(([v, label]) => (
              <label key={v} className="fly-seg-opt">
                {/* ui-handrolled-ok: a radio in the stage's segmented pill, drawn by fly.css */}
                <input type="radio" name="fly-view" checked={view === v} onChange={() => chooseView(v)} />
                <span>{label}</span>
              </label>
            ))}
          </div>
        </fieldset>

        <div className="fly-group fly-stims" role="group" aria-label={t('fly.controls.stim', { defaultValue: 'Stimuli' })}>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button type="button" className="ai-btn ai-btn--ghost fly-stim" onClick={placeSugar} disabled={!ready}>
            <span>{t('fly.stim.sugar', { defaultValue: 'Place sugar' })}</span>
            <span className="fly-stim-state">
              {stim.tasting
                ? t('fly.stim.tasting', { defaultValue: 'Tasting' })
                : stim.sugar
                  ? t('fly.stim.placed', { defaultValue: 'Placed' })
                  : ''}
            </span>
          </button>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button type="button" className="ai-btn ai-btn--ghost fly-stim" onClick={touch} disabled={!ready}>
            <span>{t('fly.stim.touch', { defaultValue: 'Touch antennae' })}</span>
            <span className="fly-stim-state">{stim.touch ? t('fly.stim.touched', { defaultValue: 'Touched' }) : ''}</span>
          </button>
          {/* ui-handrolled-ok: the keynote scheme's pills on the stage; the kit's Button follows the site theme */}
          <button type="button" className="ai-btn ai-btn--ghost fly-stim" onClick={loom} disabled={!ready}>
            <span>{t('fly.stim.loom', { defaultValue: 'Cast a shadow' })}</span>
            <span className="fly-stim-state">{stim.loom ? t('fly.stim.looming', { defaultValue: 'Looming' }) : ''}</span>
          </button>
        </div>

        <label className="fly-range">
          <span className="fly-legend">{t('fly.noise.label', { defaultValue: 'Spontaneous spikes' })}</span>
          {/* ui-handrolled-ok: a range input on the stage; the kit's slider takes the site tokens, which the page does not use */}
          <input
            type="range"
            min={0}
            max={2}
            step={0.1}
            value={noise}
            disabled={!ready}
            onChange={(e) => changeNoise(Number(e.target.value))}
            aria-valuetext={t('fly.noise.value', {
              defaultValue: '{{hz}} Hz per neuron',
              hz: lf.number(noise, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
            })}
          />
          <output className="fly-range-v">
            {t('fly.noise.value', {
              defaultValue: '{{hz}} Hz per neuron',
              hz: lf.number(noise, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
            })}
          </output>
        </label>

        <label className="fly-check">
          {/* ui-handrolled-ok: a checkbox on the stage; the kit's Switch takes the site tokens, which the page does not use */}
          <input type="checkbox" checked={walk} disabled={!ready} onChange={(e) => changeWalk(e.target.checked)} />
          <span>{t('fly.walk.label', { defaultValue: 'Walk drive to P9' })}</span>
        </label>
      </div>
      <p className="fly-note fly-hint">
        {t('fly.hint.pick', { defaultValue: 'Sugar goes wherever you tap the arena floor.' })}
      </p>

      <div className="fly-scope">
        <section className="fly-raster" aria-labelledby="fly-raster-h">
          <h3 id="fly-raster-h" className="fly-panel-h">
            {t('fly.raster.title', { defaultValue: 'Spikes, last second' })}
          </h3>
          <canvas
            ref={rasterRef}
            className="fly-raster-canvas"
            role="img"
            aria-label={t('fly.raster.alt', {
              defaultValue:
                'A spike raster of 192 neurons over the last second of brain time, with the readout neurons in the top rows and the most recently active of the rest below them.',
            })}
          />
          <p className="fly-note">
            <span className="fly-key" data-k="fixed" aria-hidden="true" />
            {t('fly.raster.key-fixed', { defaultValue: 'Above the rule, the 20 readout neurons.' })}{' '}
            <span className="fly-key" data-k="rest" aria-hidden="true" />
            {t('fly.raster.key-rest', { defaultValue: 'Below, the 172 others that fired most recently.' })}
          </p>
        </section>
        <section className="fly-lanes" aria-labelledby="fly-lanes-h">
          <h3 id="fly-lanes-h" className="fly-panel-h">
            {t('fly.lanes.title', { defaultValue: 'Descending neurons, last 6 s' })}
          </h3>
          <ul>
            {LANES.map((lane) => (
              <li key={lane} className="fly-lane">
                <span className="fly-lane-name">{laneLabel[lane]}</span>
                <span className="fly-lane-v" ref={(el) => void (laneValueEl.current[lane] = el)}>
                  —
                </span>
                <canvas className="fly-lane-canvas" ref={(el) => void (laneCanvas.current[lane] = el)} aria-hidden="true" />
              </li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}
