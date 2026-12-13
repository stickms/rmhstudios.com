/**
 * Evolve: selection over small spiking controllers. The engine (a Web Worker, evolveHost.ts) runs the world and the
 * generations; this draws the world on a canvas, the chosen agent's brain as a diagram, and the history of fitness and
 * network size, and sends the reader's settings back.
 *
 * When it runs. Without Still, the world runs by itself in watch mode once it is near the screen. Under Still nothing
 * runs until Run is pressed, and Step advances one 10 ms tick. The engine pauses off screen and while the tab is
 * hidden.
 *
 * Paint. The world is drawn in a requestAnimationFrame scheduled by each engine message (about 60 a second watching,
 * 10 a second in fast mode) and none is requested while none arrive. One frame fills up to 600 triangles, a few hundred
 * food squares and four diamonds on one path each, with no allocation; the brain's firing is written to at most 48
 * circles' opacity. Measured 2026-12-13 in headless Chromium at 1280px, DPR 2: about 0.6 ms of main-thread script a
 * frame watching, and nothing while paused, off screen or hidden.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { gameSurfaceDpr } from '@/lib/display-scale';
import { genomeToComposition } from '@/lib/adaptive-intelligence/lab/bridge';
import type { BrainNames } from '@/lib/adaptive-intelligence/lab/bridge';
import { FIRST_HIDDEN, N_IN } from '@/lib/adaptive-intelligence/lab/genome';
import type { Genome } from '@/lib/adaptive-intelligence/lab/genome';
import type { PointerEvent as ReactPointerEvent } from 'react';
import type { Composition } from '@/lib/adaptive-intelligence/lab/types';
import { DEFAULT_WORLD, TICK_MS, WORLD } from '@/lib/adaptive-intelligence/lab/world';
import type { GenerationStats, WorldConfig } from '@/lib/adaptive-intelligence/lab/world';
import { useStill } from '../motion/prefers';
import { Plot } from '../plot';
import { Btn, Range, Seg } from './controls';
import { startEvolve } from './hosts';
import { setText } from './text-node';
import type { EngineLink } from './hosts';
import type { AgentInfo, EvolveIn, EvolveMode, EvolveOut } from './protocol';

type Frame = Extract<EvolveOut, { type: 'frame' }>;
const HISTORY = 300;

/* ── the brain diagram's layout ──────────────────────────────────────────── */

const BW = 360;
const BH = 250;

interface BrainNode {
  /** Index in brain order (the order of `fired`). */
  i: number;
  gid: number;
  x: number;
  y: number;
  kind: 'sense' | 'motor' | 'exc' | 'inh';
}

function layoutBrain(g: Genome): { nodes: BrainNode[]; edges: { a: BrainNode; b: BrainNode; w: number; inh: boolean }[] } {
  const nodes: BrainNode[] = [];
  for (let i = 0; i < N_IN; i++) nodes.push({ i, gid: i, x: 26, y: 22 + (i * (BH - 44)) / (N_IN - 1), kind: 'sense' });
  for (let k = 0; k < 2; k++) nodes.push({ i: N_IN + k, gid: N_IN + k, x: BW - 26, y: BH / 2 - 40 + k * 80, kind: 'motor' });
  const modules = [...new Set(g.hidden.map((h) => h.module))];
  const cols: { h: Genome['hidden'][number]; i: number }[][] = [];
  for (const m of modules) {
    const members = g.hidden.map((h, k) => ({ h, i: FIRST_HIDDEN + k })).filter((e) => e.h.module === m);
    for (let k = 0; k < members.length; k += 7) cols.push(members.slice(k, k + 7));
  }
  cols.forEach((col, c) => {
    const x = cols.length === 1 ? BW / 2 : 90 + (c * (BW - 180)) / (cols.length - 1);
    col.forEach((e, k) => {
      const y = col.length === 1 ? BH / 2 : 26 + (k * (BH - 52)) / (col.length - 1);
      nodes.push({ i: e.i, gid: e.h.id, x, y: y + (c % 2 ? 8 : 0), kind: e.h.kind });
    });
  });
  const byGid = new Map(nodes.map((n) => [n.gid, n]));
  const edges = g.conns
    .map((c) => {
      const a = byGid.get(c.from);
      const b = byGid.get(c.to);
      return a && b ? { a, b, w: c.w, inh: a.kind === 'inh' } : null;
    })
    .filter((e): e is NonNullable<typeof e> => e !== null);
  return { nodes, edges };
}

/* ── the world's canvas ─────────────────────────────────────────────────── */

interface Ink {
  ink: string;
  mute: string;
  accent: string;
  warn: string;
  rule: string;
  bg: string;
  food: string;
}

function readInk(el: Element): Ink {
  const cs = getComputedStyle(el);
  const v = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
  return {
    ink: v('--p-ink', '#f5f5f7'),
    mute: v('--p-mute', '#a1a1a6'),
    accent: v('--p-accent', '#2997ff'),
    warn: v('--p-accent-2', '#ff9f0a'),
    rule: v('--p-rule', '#424245'),
    bg: v('--lb-plot-bg', '#000'),
    food: v('--lb-food', '#a1a1a6'),
  };
}

class WorldView {
  private ctx: CanvasRenderingContext2D | null;
  private ink: Ink;
  private scale = 1;
  /** Marks grow on a small canvas so a phone still shows them: 1 from 520 CSS px up. */
  private grow = 1;
  private glow: CanvasGradient | null = null;
  private glowAt = { x: -1, y: -1 };
  ok: boolean;

  constructor(private readonly canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d');
    this.ok = !!this.ctx;
    this.ink = readInk(canvas);
  }

  resize() {
    const css = this.canvas.clientWidth;
    if (!css || !this.ctx) return;
    const dpr = gameSurfaceDpr({ devicePixelRatio: window.devicePixelRatio });
    const px = Math.round(css * dpr);
    if (this.canvas.width !== px) {
      this.canvas.width = px;
      this.canvas.height = px;
    }
    this.scale = px / WORLD;
    this.grow = Math.max(1, Math.min(1.7, 520 / css));
    this.ink = readInk(this.canvas);
    this.glow = null;
  }

  draw(f: Frame) {
    const c = this.ctx;
    if (!c) return;
    const s = this.scale;
    const k = this.grow;
    const W = this.canvas.width;
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.fillStyle = this.ink.bg;
    c.fillRect(0, 0, W, W);
    c.setTransform(s, 0, 0, s, 0, 0);
    // the light: a soft disc, its gradient made again only when the light moves (once a generation)
    if (!this.glow || this.glowAt.x !== f.light.x || this.glowAt.y !== f.light.y) {
      const g = c.createRadialGradient(f.light.x, f.light.y, 0, f.light.x, f.light.y, 170);
      g.addColorStop(0, this.ink.ink);
      g.addColorStop(1, this.ink.bg);
      this.glow = g;
      this.glowAt = { x: f.light.x, y: f.light.y };
    }
    c.globalAlpha = 0.2;
    c.fillStyle = this.glow;
    c.fillRect(f.light.x - 170, f.light.y - 170, 340, 340);
    c.globalAlpha = 1;
    c.strokeStyle = this.ink.ink;
    c.lineWidth = 2;
    c.beginPath();
    c.arc(f.light.x, f.light.y, 9, 0, Math.PI * 2);
    c.stroke();
    // food
    c.fillStyle = this.ink.food;
    const food = f.food;
    const fh = 2.5 * k;
    for (let q = 0; q < food.length; q += 2) c.fillRect(food[q]! - fh, food[q + 1]! - fh, fh * 2, fh * 2);
    // agents: one path of triangles pointing along their heading
    const a = f.agents;
    c.fillStyle = this.ink.ink;
    c.beginPath();
    for (let q = 0; q < a.length; q += 4) {
      if (!a[q + 3]) continue;
      tri(c, a[q]!, a[q + 1]!, a[q + 2]!, 7 * k);
    }
    c.fill();
    // predators: diamonds with an outline
    const p = f.predators;
    c.fillStyle = this.ink.warn;
    c.strokeStyle = this.ink.bg;
    c.lineWidth = 2;
    c.beginPath();
    const d = 12 * k;
    for (let q = 0; q < p.length; q += 3) {
      const x = p[q]!;
      const y = p[q + 1]!;
      c.moveTo(x, y - d);
      c.lineTo(x + d, y);
      c.lineTo(x, y + d);
      c.lineTo(x - d, y);
      c.closePath();
    }
    c.fill();
    c.stroke();
    // the chosen agent: a ring and a larger triangle in the accent
    const i = f.selected * 4;
    if (i + 3 < a.length) {
      c.strokeStyle = this.ink.accent;
      c.lineWidth = 2.5;
      c.beginPath();
      c.arc(a[i]!, a[i + 1]!, 16 * k, 0, Math.PI * 2);
      c.stroke();
      if (a[i + 3]) {
        c.fillStyle = this.ink.accent;
        c.beginPath();
        tri(c, a[i]!, a[i + 1]!, a[i + 2]!, 9 * k);
        c.fill();
      }
    }
  }
}

function tri(c: CanvasRenderingContext2D, x: number, y: number, h: number, r: number) {
  const cos = Math.cos(h);
  const sin = Math.sin(h);
  c.moveTo(x + cos * r, y + sin * r);
  c.lineTo(x - cos * r * 0.7 - sin * r * 0.6, y - sin * r * 0.7 + cos * r * 0.6);
  c.lineTo(x - cos * r * 0.7 + sin * r * 0.6, y - sin * r * 0.7 - cos * r * 0.6);
  c.closePath();
}

/* ── the tool ───────────────────────────────────────────────────────────── */

export function Evolve({ titleId, onOpen }: { titleId: string; onOpen: (c: Composition) => void }) {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const still = useStill();
  const [running, setRunning] = useState(false);
  const [mode, setMode] = useState<EvolveMode>('watch');
  const [cfg, setCfg] = useState<WorldConfig>(DEFAULT_WORLD);
  const [applied, setApplied] = useState(true);
  const [history, setHistory] = useState<GenerationStats[]>([]);
  const [agent, setAgent] = useState<AgentInfo | null>(null);
  const [nAgents, setNAgents] = useState(DEFAULT_WORLD.population);
  const [noCanvas, setNoCanvas] = useState(false);
  const [brainRev, setBrainRev] = useState(0);

  const root = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const view = useRef<WorldView | null>(null);
  const engine = useRef<EngineLink<EvolveIn, EvolveOut> | null>(null);
  const genRef = useRef<HTMLSpanElement>(null);
  const timeRef = useRef<HTMLSpanElement>(null);
  const rateRef = useRef<HTMLSpanElement>(null);
  const stateRef = useRef<HTMLSpanElement>(null);
  const eatenRef = useRef<HTMLSpanElement>(null);
  const nodeEls = useRef<(SVGCircleElement | null)[]>([]);
  const glow = useRef(new Float32Array(64));
  const pending = useRef<Frame | null>(null);
  const raf = useRef(0);
  const want = useRef({ running: false, auto: false, visible: false, hidden: false });
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const cfgRef = useRef(cfg);
  cfgRef.current = cfg;

  const send = useCallback((m: EvolveIn) => engine.current?.send(m), []);
  const applyRun = useCallback(() => {
    const w = want.current;
    send(w.running && w.visible && !w.hidden ? { type: 'run' } : { type: 'pause' });
  }, [send]);

  const stateText = useCallback(
    (i: AgentInfo) =>
      i.alive
        ? t('lab.evolve.alive', { defaultValue: 'Alive' })
        : i.cause === 'caught'
          ? t('lab.evolve.caught', { defaultValue: 'Caught' })
          : t('lab.evolve.starved', { defaultValue: 'Starved' }),
    [t],
  );

  const draw = useCallback(() => {
    raf.current = 0;
    const f = pending.current;
    pending.current = null;
    if (!f) return;
    view.current?.draw(f);
    setText(genRef.current, lf.number(f.generation + 1));
    setText(
      timeRef.current,
      t('lab.evolve.time', {
        defaultValue: '{{t}} of {{total}} s',
        t: lf.number((f.tick * TICK_MS) / 1000, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
        total: lf.number((f.lifetime * TICK_MS) / 1000),
      }),
    );
    setText(rateRef.current, f.rate ? t('lab.evolve.rate', { defaultValue: '{{n}} generations a minute', n: lf.number(f.rate) }) : '');
    if (f.info) {
      setText(stateRef.current, stateText(f.info));
      setText(eatenRef.current, lf.number(f.info.eaten));
    }
    // the chosen brain's firing: a spike lights its circle, which fades over a few frames
    const g = glow.current;
    const els = nodeEls.current;
    for (let k = 0; k < els.length; k++) {
      g[k] = f.fired[k] ? 1 : g[k]! * 0.75;
      els[k]?.setAttribute('fill-opacity', (0.12 + 0.88 * g[k]!).toFixed(2));
    }
  }, [lf, stateText, t]);

  const onMessage = useCallback(
    (m: EvolveOut) => {
      if (m.type === 'frame') {
        pending.current = m;
        if (!raf.current) raf.current = requestAnimationFrame(draw);
      } else if (m.type === 'generation') {
        setHistory((h) => (h.length >= HISTORY ? [...h.slice(1), m.stats] : [...h, m.stats]));
        setApplied(true);
        setNAgents(cfgRef.current.population);
      } else if (m.type === 'brain') {
        glow.current.fill(0);
        setAgent(m.info);
        setBrainRev((r) => r + 1);
      }
    },
    [draw],
  );
  const onMessageRef = useRef(onMessage);
  onMessageRef.current = onMessage;

  useEffect(() => {
    const el = root.current;
    const cv = canvas.current;
    if (!el || !cv) return;
    const v = new WorldView(cv);
    view.current = v;
    if (!v.ok) setNoCanvas(true);
    v.resize();
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(() => v.resize()) : null;
    ro?.observe(cv);
    const io = new IntersectionObserver(
      ([e]) => {
        want.current.visible = !!e?.isIntersecting;
        if (want.current.visible && !engine.current) {
          const link = startEvolve();
          link.onMessage = (m) => onMessageRef.current(m);
          engine.current = link;
          link.send({ type: 'init', cfg: cfgRef.current });
          link.send({ type: 'mode', mode: modeRef.current });
        }
        applyRun();
      },
      { rootMargin: '200px 0px' },
    );
    io.observe(el);
    const onVis = () => {
      want.current.hidden = document.visibilityState === 'hidden';
      applyRun();
    };
    document.addEventListener('visibilitychange', onVis);
    return () => {
      io.disconnect();
      ro?.disconnect();
      document.removeEventListener('visibilitychange', onVis);
      if (raf.current) cancelAnimationFrame(raf.current);
      engine.current?.dispose();
      engine.current = null;
    };
  }, [applyRun]);

  useEffect(() => {
    if (still) {
      if (want.current.auto) {
        want.current = { ...want.current, running: false, auto: false };
        setRunning(false);
        applyRun();
      }
      return;
    }
    if (!want.current.running && !want.current.auto) {
      want.current = { ...want.current, running: true, auto: true };
      setRunning(true);
      applyRun();
    }
  }, [still, applyRun]);

  const run = () => {
    want.current = { ...want.current, running: !want.current.running, auto: false };
    setRunning(want.current.running);
    applyRun();
  };
  const step = () => {
    want.current = { ...want.current, running: false, auto: false };
    setRunning(false);
    send({ type: 'step' });
  };
  const restart = () => {
    setHistory([]);
    setApplied(true);
    setNAgents(cfg.population);
    send({ type: 'reset', cfg });
    applyRun();
  };
  const changeMode = (m: EvolveMode) => {
    setMode(m);
    send({ type: 'mode', mode: m });
  };
  const setting = (patch: Partial<WorldConfig>) => {
    setCfg((c) => ({ ...c, ...patch }));
    setApplied(false);
    send({ type: 'config', cfg: patch });
  };
  const pick = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    send({ type: 'pick', x: ((e.clientX - r.left) / r.width) * WORLD, y: ((e.clientY - r.top) / r.height) * WORLD });
  };
  const select = (index: number) => send({ type: 'select', index: (index + nAgents) % nAgents });

  const brain = useMemo(() => (agent ? layoutBrain(agent.genome) : null), [agent]);
  useEffect(() => {
    nodeEls.current.length = brain ? brain.nodes.length : 0;
  }, [brain]);

  const names: BrainNames = useMemo(
    () => ({
      'food-l': t('lab.sense.food-l', { defaultValue: 'Food, left eye' }),
      'food-r': t('lab.sense.food-r', { defaultValue: 'Food, right eye' }),
      'pred-l': t('lab.sense.pred-l', { defaultValue: 'Predator, left eye' }),
      'pred-r': t('lab.sense.pred-r', { defaultValue: 'Predator, right eye' }),
      'light-l': t('lab.sense.light-l', { defaultValue: 'Light, left eye' }),
      'light-r': t('lab.sense.light-r', { defaultValue: 'Light, right eye' }),
      'motor-l': t('lab.sense.motor-l', { defaultValue: 'Left motor' }),
      'motor-r': t('lab.sense.motor-r', { defaultValue: 'Right motor' }),
      hidden: (n: number) => t('lab.sense.hidden', { defaultValue: 'Neuron {{n}}', n }),
      title: t('lab.evolve.brain-title', { defaultValue: 'An evolved brain' }),
    }),
    [t],
  );
  const short = useMemo(
    () => [
      t('lab.sense.short-food', { defaultValue: 'Food' }),
      t('lab.sense.short-pred', { defaultValue: 'Predator' }),
      t('lab.sense.short-light', { defaultValue: 'Light' }),
    ],
    [t],
  );

  const gens = history.map((h) => h.generation + 1);
  const xMax = Math.max(10, gens[gens.length - 1] ?? 0);
  const xMin = gens[0] ?? 1;
  const fitMax = Math.max(4, ...history.map((h) => h.best));
  const sizeMax = Math.max(4, ...history.map((h) => h.meanConns));
  const ticks = (lo: number, hi: number, n = 4) => {
    const span = hi - lo;
    const raw = span / n;
    const p = 10 ** Math.floor(Math.log10(raw || 1));
    const stepv = [1, 2, 5, 10].map((m) => m * p).find((m) => span / m <= n) ?? 10 * p;
    const out: number[] = [];
    for (let v = Math.ceil(lo / stepv) * stepv; v <= hi + 1e-9; v += stepv) out.push(Math.round(v * 100) / 100);
    return out;
  };
  const last = history[history.length - 1];

  return (
    <div ref={root} className="lb-tool lb-tool--evolve" aria-labelledby={titleId}>
      <div className="lb-bar">
        <div className="lb-bar-group">
          <Btn onClick={run} pressed={running}>
            {running ? t('lab.run.pause', { defaultValue: 'Pause' }) : t('lab.run.run', { defaultValue: 'Run' })}
          </Btn>
          <Btn ghost onClick={step} label={t('lab.evolve.step-label', { defaultValue: 'Step 10 ms' })}>
            {t('lab.run.step', { defaultValue: 'Step' })}
          </Btn>
          <Btn ghost onClick={restart}>
            {t('lab.evolve.restart', { defaultValue: 'Start over' })}
          </Btn>
        </div>
        <Seg<EvolveMode>
          legend={t('lab.evolve.mode', { defaultValue: 'Pace' })}
          hideLegend
          value={mode}
          options={[
            { value: 'watch', label: t('lab.evolve.watch', { defaultValue: 'Watch' }) },
            { value: 'fast', label: t('lab.evolve.fast', { defaultValue: 'Fast' }) },
          ]}
          onChange={changeMode}
        />
        <p className="lb-readout">
          <span>
            {t('lab.evolve.generation', { defaultValue: 'Generation' })}{' '}
            <span ref={genRef} className="lb-num">
              {lf.number(1)}
            </span>
          </span>
          <span ref={timeRef} className="lb-num" />
          <span ref={rateRef} className="lb-num" />
        </p>
      </div>

      <div className="lb-work lb-work--evolve">
        <figure className="lb-world">
          <canvas
            ref={canvas}
            className="lb-world-canvas"
            dir="ltr"
            role="img"
            aria-label={t('lab.evolve.world-alt-2', {
              defaultValue: 'The world from above, with agents as triangles, food as small squares, predators as diamonds and the light as a ring.',
            })}
            onPointerDown={pick}
          />
          {noCanvas ? (
            <p className="lb-note">{t('lab.evolve.no-canvas', { defaultValue: 'This browser cannot draw the world. The charts below still run.' })}</p>
          ) : null}
          <figcaption>
            <ul className="lb-legend">
              <li>
                <svg viewBox="0 0 16 16" aria-hidden="true" className="lb-key lb-key--agent">
                  <path d="M14 8 3 2.5v11z" />
                </svg>
                {t('lab.evolve.key-agent', { defaultValue: 'Agent' })}
              </li>
              <li>
                <svg viewBox="0 0 16 16" aria-hidden="true" className="lb-key lb-key--chosen">
                  <circle cx="8" cy="8" r="6.5" />
                </svg>
                {t('lab.evolve.key-chosen', { defaultValue: 'Chosen agent' })}
              </li>
              <li>
                <svg viewBox="0 0 16 16" aria-hidden="true" className="lb-key lb-key--food">
                  <rect x="5" y="5" width="6" height="6" />
                </svg>
                {t('lab.evolve.key-food', { defaultValue: 'Food' })}
              </li>
              <li>
                <svg viewBox="0 0 16 16" aria-hidden="true" className="lb-key lb-key--pred">
                  <path d="M8 1 15 8 8 15 1 8z" />
                </svg>
                {t('lab.evolve.key-pred', { defaultValue: 'Predator' })}
              </li>
              <li>
                <svg viewBox="0 0 16 16" aria-hidden="true" className="lb-key lb-key--light">
                  <circle cx="8" cy="8" r="5" />
                </svg>
                {t('lab.evolve.key-light', { defaultValue: 'Light' })}
              </li>
            </ul>
          </figcaption>
        </figure>

        <section className="lb-agent" aria-labelledby={`${titleId}-agent`}>
          <h3 id={`${titleId}-agent`} className="lb-panel-title">
            {agent
              ? agent.index === 0
                ? t('lab.evolve.agent-best', { defaultValue: 'Agent 1, last generation’s best' })
                : t('lab.evolve.agent', { defaultValue: 'Agent {{n}}', n: lf.number(agent.index + 1) })
              : t('lab.evolve.no-agent', { defaultValue: 'No agent chosen' })}
          </h3>
          {agent ? (
            <dl className="lb-facts">
              <div>
                <dt>{t('lab.evolve.state', { defaultValue: 'State' })}</dt>
                <dd>
                  <span ref={stateRef}>{stateText(agent)}</span>
                </dd>
              </div>
              <div>
                <dt>{t('lab.evolve.eaten', { defaultValue: 'Food eaten' })}</dt>
                <dd className="lb-num">
                  <span ref={eatenRef}>{lf.number(agent.eaten)}</span>
                </dd>
              </div>
              <div>
                <dt>{t('lab.evolve.neurons', { defaultValue: 'Hidden neurons' })}</dt>
                <dd className="lb-num">{lf.number(agent.genome.hidden.length)}</dd>
              </div>
              <div>
                <dt>{t('lab.evolve.conns', { defaultValue: 'Connections' })}</dt>
                <dd className="lb-num">{lf.number(agent.genome.conns.length)}</dd>
              </div>
              <div>
                <dt>{t('lab.evolve.dups', { defaultValue: 'Module copies in line' })}</dt>
                <dd className="lb-num">{lf.number(agent.genome.duplications)}</dd>
              </div>
            </dl>
          ) : null}
          {brain ? (
            <svg
              key={brainRev}
              className="lb-brain"
              viewBox={`0 0 ${BW} ${BH}`}
              style={{ direction: 'ltr' }}
              role="img"
              aria-label={t('lab.evolve.brain-alt-2', {
                defaultValue: 'The chosen agent’s brain, with {{s}} senses on the left, {{h}} hidden neurons, two motors on the right, {{c}} connections. A circle lights when its neuron fires.',
                s: N_IN,
                h: agent?.genome.hidden.length ?? 0,
                c: agent?.genome.conns.length ?? 0,
              })}
            >
              <defs>
                <marker id={`${titleId}-ba`} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto">
                  <path d="M0 0 8 4 0 8z" className="lb-brain-arrow" />
                </marker>
                <marker id={`${titleId}-bb`} viewBox="0 0 8 8" refX="5" refY="4" markerWidth="6" markerHeight="6" orient="auto">
                  <path d="M4 0h2v8h-2z" className="lb-brain-bar" />
                </marker>
              </defs>
              <g aria-hidden="true">
                {brain.edges.map((e, k) => {
                  const dx = e.b.x - e.a.x;
                  const dy = e.b.y - e.a.y;
                  const len = Math.hypot(dx, dy) || 1;
                  const self = e.a === e.b;
                  const r = 11;
                  return self ? (
                    <path
                      key={k}
                      className={`lb-brain-edge ${e.inh ? 'is-inh' : ''}`}
                      d={`M${e.a.x - 4} ${e.a.y - r}c-14 -26 22 -26 8 0`}
                      strokeWidth={0.6 + e.w}
                    />
                  ) : (
                    <line
                      key={k}
                      className={`lb-brain-edge ${e.inh ? 'is-inh' : ''}`}
                      x1={e.a.x + (dx / len) * r}
                      y1={e.a.y + (dy / len) * r}
                      x2={e.b.x - (dx / len) * (r + 2)}
                      y2={e.b.y - (dy / len) * (r + 2)}
                      strokeWidth={0.6 + e.w}
                      markerEnd={`url(#${titleId}-${e.inh ? 'bb' : 'ba'})`}
                    />
                  );
                })}
              </g>
              <g>
                {brain.nodes.map((n, k) => (
                  <g key={n.gid} className={`lb-brain-node is-${n.kind}`}>
                    <circle
                      ref={(el) => {
                        nodeEls.current[k] = el;
                      }}
                      className="lb-brain-fire"
                      cx={n.x}
                      cy={n.y}
                      r={9}
                      fillOpacity={0.12}
                    />
                    <circle className="lb-brain-ring" cx={n.x} cy={n.y} r={9} />
                    {n.kind === 'inh' ? <path className="lb-brain-glyph" d={`M${n.x - 4} ${n.y}h8`} /> : null}
                    {n.kind === 'sense' ? (
                      <text className="lb-brain-label" x={n.x + 14} y={n.y + 4}>
                        {`${short[Math.floor(n.i / 2)]} ${n.i % 2 ? t('lab.sense.r', { defaultValue: 'R' }) : t('lab.sense.l', { defaultValue: 'L' })}`}
                      </text>
                    ) : null}
                    {n.kind === 'motor' ? (
                      <text className="lb-brain-label" x={n.x + 9} y={n.y - 15} textAnchor="end">
                        {n.i === N_IN ? t('lab.sense.motor-short-l', { defaultValue: 'Left motor' }) : t('lab.sense.motor-short-r', { defaultValue: 'Right motor' })}
                      </text>
                    ) : null}
                  </g>
                ))}
              </g>
            </svg>
          ) : null}
          <div className="lb-agent-acts">
            <Btn ghost onClick={() => select(0)}>
              {t('lab.evolve.best', { defaultValue: 'Best' })}
            </Btn>
            <Btn ghost onClick={() => select((agent?.index ?? 0) - 1)} label={t('lab.evolve.prev-label', { defaultValue: 'Previous agent' })}>
              {t('lab.evolve.prev', { defaultValue: 'Previous' })}
            </Btn>
            <Btn ghost onClick={() => select((agent?.index ?? 0) + 1)} label={t('lab.evolve.next-label', { defaultValue: 'Next agent' })}>
              {t('lab.evolve.next', { defaultValue: 'Next' })}
            </Btn>
            <Btn
              onClick={() => agent && onOpen(genomeToComposition(agent.genome, names, cfg.noise))}
              disabled={!agent}
            >
              {t('lab.evolve.open', { defaultValue: 'Open in Compose' })}
            </Btn>
          </div>
        </section>
      </div>

      <div className="lb-charts">
        <figure className="lb-chart">
          <figcaption className="lb-plot-head">
            <span className="lb-plot-title">{t('lab.evolve.fitness', { defaultValue: 'Fitness' })}</span>
            <span className="lb-plot-key">
              <span className="lb-line lb-line--solid" aria-hidden="true" />
              {t('lab.evolve.best-line', { defaultValue: 'Best' })}
              <span className="lb-line lb-line--dash" aria-hidden="true" />
              {t('lab.evolve.mean-line', { defaultValue: 'Mean' })}
            </span>
          </figcaption>
          <Plot
            width={520}
            height={220}
            xDomain={[xMin, xMax]}
            yDomain={[0, fitMax]}
            xTicks={ticks(xMin, xMax)}
            yTicks={ticks(0, fitMax)}
            xLabel={t('lab.evolve.x-gen', { defaultValue: 'Generation' })}
            yLabel={t('lab.evolve.y-fit', { defaultValue: 'Fitness' })}
            xFormat={(v) => lf.number(v)}
            yFormat={(v) => lf.number(v)}
            series={
              history.length > 1
                ? [
                    { x: gens, y: history.map((h) => h.best), stroke: 'var(--p-accent)', width: 2 },
                    { x: gens, y: history.map((h) => h.mean), stroke: 'var(--p-ink)', dash: '5 4', width: 1.75 },
                  ]
                : []
            }
            label={
              last
                ? t('lab.evolve.fitness-alt', {
                    defaultValue: 'Fitness by generation. In generation {{g}} the best scored {{b}} and the mean {{m}}.',
                    g: lf.number(last.generation + 1),
                    b: lf.number(last.best, { maximumFractionDigits: 1 }),
                    m: lf.number(last.mean, { maximumFractionDigits: 1 }),
                  })
                : t('lab.evolve.fitness-empty', { defaultValue: 'Fitness by generation. No generation has finished.' })
            }
          />
        </figure>
        <figure className="lb-chart">
          <figcaption className="lb-plot-head">
            <span className="lb-plot-title">{t('lab.evolve.size', { defaultValue: 'Network size' })}</span>
            <span className="lb-plot-key">
              <span className="lb-line lb-line--solid" aria-hidden="true" />
              {t('lab.evolve.conns-line', { defaultValue: 'Connections' })}
              <span className="lb-line lb-line--dash" aria-hidden="true" />
              {t('lab.evolve.hidden-line', { defaultValue: 'Hidden neurons' })}
            </span>
          </figcaption>
          <Plot
            width={520}
            height={220}
            xDomain={[xMin, xMax]}
            yDomain={[0, sizeMax]}
            xTicks={ticks(xMin, xMax)}
            yTicks={ticks(0, sizeMax)}
            xLabel={t('lab.evolve.x-gen', { defaultValue: 'Generation' })}
            yLabel={t('lab.evolve.y-size', { defaultValue: 'Mean per agent' })}
            xFormat={(v) => lf.number(v)}
            yFormat={(v) => lf.number(v)}
            series={
              history.length > 1
                ? [
                    { x: gens, y: history.map((h) => h.meanConns), stroke: 'var(--p-accent)', width: 2 },
                    { x: gens, y: history.map((h) => h.meanHidden), stroke: 'var(--p-ink)', dash: '5 4', width: 1.75 },
                  ]
                : []
            }
            label={
              last
                ? t('lab.evolve.size-alt', {
                    defaultValue: 'Mean network size by generation. In generation {{g}} an agent had {{c}} connections and {{h}} hidden neurons on average.',
                    g: lf.number(last.generation + 1),
                    c: lf.number(last.meanConns, { maximumFractionDigits: 1 }),
                    h: lf.number(last.meanHidden, { maximumFractionDigits: 1 }),
                  })
                : t('lab.evolve.size-empty', { defaultValue: 'Mean network size by generation. No generation has finished.' })
            }
          />
        </figure>
        {last ? (
          <p className="lb-note lb-gen-note">
            {t('lab.evolve.last', {
              defaultValue: 'Generation {{g}}: {{caught}} caught, {{starved}} starved, {{dup}}% carry a copied module.',
              g: lf.number(last.generation + 1),
              caught: lf.number(last.caught),
              starved: lf.number(last.starved),
              dup: lf.number(Math.round(last.duplicated * 100)),
            })}
          </p>
        ) : null}
      </div>

      <fieldset className="lb-settings">
        <legend className="lb-panel-title">{t('lab.evolve.settings', { defaultValue: 'The world' })}</legend>
        <Range
          label={t('lab.evolve.population', { defaultValue: 'Agents' })}
          value={cfg.population}
          min={50}
          max={600}
          step={50}
          format={(v) => lf.number(v)}
          onChange={(v) => setting({ population: v })}
        />
        <Range
          label={t('lab.evolve.predators', { defaultValue: 'Predators' })}
          value={cfg.predators}
          min={0}
          max={4}
          step={1}
          format={(v) => lf.number(v)}
          onChange={(v) => setting({ predators: v })}
        />
        <Range
          label={t('lab.evolve.food', { defaultValue: 'Food per agent' })}
          value={cfg.food}
          min={0.2}
          max={1.5}
          step={0.1}
          format={(v) => lf.number(v, { maximumFractionDigits: 1 })}
          onChange={(v) => setting({ food: v })}
        />
        <Range
          label={t('lab.evolve.mutation', { defaultValue: 'Mutation rate' })}
          value={cfg.mutation}
          min={0}
          max={3}
          step={0.1}
          format={(v) => t('lab.evolve.times', { defaultValue: '{{v}}×', v: lf.number(v, { maximumFractionDigits: 1 }) })}
          onChange={(v) => setting({ mutation: v })}
        />
        <Range
          label={t('lab.evolve.noise', { defaultValue: 'Neural noise' })}
          value={cfg.noise}
          min={0}
          max={0.3}
          step={0.01}
          format={(v) => lf.number(v, { maximumFractionDigits: 2 })}
          onChange={(v) => setting({ noise: v })}
        />
        <p className="lb-note" role="status">
          {applied ? '' : t('lab.evolve.pending', { defaultValue: 'New settings take hold at the next generation.' })}
        </p>
      </fieldset>
    </div>
  );
}
