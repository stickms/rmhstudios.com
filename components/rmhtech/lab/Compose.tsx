/**
 * Compose: the brain builder. The reader edits a composition in the diagram and the inspector; the engine (a Web
 * Worker, composeHost.ts) builds and runs it; three canvases sweep its raster, its population rates and one cell's
 * membrane. A composition saves to a JSON file and travels in the URL hash as a share link.
 *
 * When it runs. Without Still, the starting network runs by itself once the tool is near the screen. Under Still
 * (reduced motion or the Globe motion setting) nothing runs until the reader presses Run, and Step advances 10 ms.
 * The engine is paused whenever the tool is off screen or the tab is hidden, and resumes when it returns.
 *
 * Paint. A frame is drawn in a requestAnimationFrame scheduled by the engine's message, so nothing is requested while
 * nothing arrives: at rest, paused or off screen there is no loop.
 */
import { forwardRef, useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { PRESETS, presetById, starterComposition } from '@/lib/adaptive-intelligence/lab/presets';
import type { PresetId } from '@/lib/adaptive-intelligence/lab/presets';
import {
  HASH_KEY,
  LIMITS,
  decodeComposition,
  encodeComposition,
  expectedSynapses,
  parseComposition,
  totalCells,
} from '@/lib/adaptive-intelligence/lab/types';
import type { Composition } from '@/lib/adaptive-intelligence/lab/types';
import { useStill } from '../motion/prefers';
import { Btn, Pick, Range, Seg } from './controls';
import { Diagram } from './Diagram';
import type { DiagramHandle, Selection } from './Diagram';
import { startCompose } from './hosts';
import type { EngineLink } from './hosts';
import { Inspector } from './Inspector';
import type { ComposeIn, ComposeOut, PopLayout } from './protocol';
import { Scope, bandFractions } from './scope';
import { setText } from './text-node';
import { usePopNames, usePresetText } from './text';

export interface ComposeHandle {
  loadPreset: (id: PresetId) => void;
  load: (c: Composition) => void;
}

type Speed = 'slow' | 'real' | 'fast';
const SPEED_MS: Record<Speed, number> = { slow: 100, real: 1000, fast: 0 };

/** The part of a composition the engine needs: everything but names and diagram positions. */
function simKey(c: Composition): string {
  return JSON.stringify({ ...c, name: '', populations: c.populations.map((p) => ({ ...p, name: '', x: 0, y: 0 })) });
}

type Frame = Extract<ComposeOut, { type: 'frame' }>;

/** The point on a coarse grid farthest from every population already in the diagram, for a new one. */
function freeSpot(pops: readonly { x: number; y: number }[]): { x: number; y: number } {
  let best = { x: 0.5, y: 0.5 };
  let bestD = -1;
  for (let i = 0; i < 6; i++) {
    for (let j = 0; j < 4; j++) {
      const x = 0.12 + (i * 0.76) / 5;
      const y = 0.18 + (j * 0.64) / 3;
      let d = Infinity;
      for (const p of pops) d = Math.min(d, (p.x - x) ** 2 + ((p.y - y) * 0.6) ** 2);
      if (d > bestD) {
        bestD = d;
        best = { x, y };
      }
    }
  }
  return best;
}

export const Compose = forwardRef<ComposeHandle, { titleId: string }>(function Compose({ titleId }, ref) {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const still = useStill();
  const popNames = usePopNames();
  const presetText = usePresetText();
  const localize = useCallback(
    (c: Composition, presetId: string) => ({
      ...c,
      populations: c.populations.map((p) => ({ ...p, name: popNames[`${presetId}.${p.id}`] ?? p.name })),
    }),
    [popNames],
  );
  const [comp, setComp] = useState<Composition>(() => localize(starterComposition(), 'starter'));
  const [presetId, setPresetId] = useState<PresetId | 'starter' | 'custom'>('starter');
  const [sel, setSel] = useState<Selection>(null);
  const [running, setRunning] = useState(false);
  const [speed, setSpeed] = useState<Speed>('real');
  const [built, setBuilt] = useState<{ n: number; synapses: number; buildMs: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState('');
  const [probePop, setProbePop] = useState(comp.populations[0]!.id);
  const [probeCell, setProbeCell] = useState(0);
  const [weights, setWeights] = useState<Extract<ComposeOut, { type: 'weights' }> | null>(null);

  const root = useRef<HTMLDivElement>(null);
  const diagram = useRef<DiagramHandle>(null);
  const canvases = { raster: useRef<HTMLCanvasElement>(null), rates: useRef<HTMLCanvasElement>(null), trace: useRef<HTMLCanvasElement>(null) };
  const rateLabels = useRef<HTMLOListElement>(null);
  const clock = useRef<HTMLSpanElement>(null);
  const pace = useRef<HTMLSpanElement>(null);
  const engine = useRef<EngineLink<ComposeIn, ComposeOut> | null>(null);
  const scope = useRef<Scope | null>(null);
  const layout = useRef<PopLayout[]>([]);
  const compRef = useRef(comp);
  compRef.current = comp;
  const sentKey = useRef('');
  const pending = useRef<Frame[]>([]);
  const raf = useRef(0);
  const lastLabels = useRef(0);
  const want = useRef({ running: false, auto: false, visible: false, hidden: false });
  const inhRef = useRef('');
  const [layoutRev, setLayoutRev] = useState(0);

  const send = useCallback((m: ComposeIn) => engine.current?.send(m), []);

  /* ── drawing: one frame per engine message, in one animation frame ──── */
  const draw = useCallback(() => {
    raf.current = 0;
    const s = scope.current;
    const frames = pending.current.splice(0);
    if (!s || !frames.length) return;
    for (const f of frames) s.push(f.t, f.spikes, f.bins, f.nBins, f.binMs, f.trace);
    const f = frames[frames.length - 1]!;
    setText(clock.current, t('lab.compose.clock', { defaultValue: '{{t}} s', t: lf.number(f.t / 1000, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) }));
    setText(
      pace.current,
      f.running && f.speed > 0
        ? t('lab.compose.pace', { defaultValue: '{{x}}× real time', x: lf.number(f.speed / 1000, { maximumFractionDigits: f.speed < 1000 ? 2 : 1 }) })
        : t('lab.compose.paused', { defaultValue: 'Paused' }),
    );
    const now = performance.now();
    if (now - lastLabels.current > 250) {
      lastLabels.current = now;
      const ids = layout.current.map((p) => p.id);
      diagram.current?.setActivity(ids, s.latest);
      const items = rateLabels.current?.querySelectorAll<HTMLElement>('[data-hz]');
      items?.forEach((el, k) => {
        const v = s.latest[k] ?? 0;
        setText(el, t('lab.unit.hz', { defaultValue: '{{v}} Hz', v: lf.number(v, { maximumFractionDigits: v < 10 ? 1 : 0 }) }));
      });
    }
  }, [lf, t]);

  const onMessage = useCallback(
    (m: ComposeOut) => {
      if (m.type === 'built') {
        setError(null);
        setBuilt({ n: m.n, synapses: m.synapses, buildMs: m.buildMs });
        const inhIds = compRef.current.populations.filter((p) => p.kind === 'inh').map((p) => p.id);
        const inhKey = inhIds.join(' ');
        if (!m.patched) {
          layout.current = m.pops;
          inhRef.current = inhKey;
          scope.current?.setLayout(m.pops, m.rows, new Set(inhIds));
          setLayoutRev((r) => r + 1);
        } else if (inhKey !== inhRef.current) {
          // a population changed sign: redraw its rows in the other ink
          inhRef.current = inhKey;
          scope.current?.setLayout(layout.current, m.rows, new Set(inhIds));
        }
        // a fresh engine or a rebuilt network resumes whatever the reader last asked for
        if (want.current.running && want.current.visible && !want.current.hidden) send({ type: 'run', speed: SPEED_MS[speedRef.current] });
      } else if (m.type === 'error') {
        setBuilt(null);
        setRunning(false);
        want.current.running = false;
        setError(
          m.reason === 'too-many-synapses'
            ? t('lab.compose.err-synapses', {
                defaultValue: 'That would make more than {{n}} synapses. Lower a probability or a size.',
                n: lf.number(LIMITS.synapses),
              })
            : m.reason === 'too-many-cells'
              ? t('lab.compose.err-cells', { defaultValue: 'That is more than {{n}} cells. Make a population smaller.', n: lf.number(LIMITS.cells) })
              : t('lab.compose.err-empty', { defaultValue: 'There are no cells to run. Add a population.' }),
        );
      } else if (m.type === 'frame') {
        pending.current.push(m);
        if (pending.current.length > 120) pending.current.splice(0, pending.current.length - 120);
        if (!raf.current) raf.current = requestAnimationFrame(draw);
      } else if (m.type === 'weights') setWeights(m);
    },
    [draw, lf, send, t],
  );
  const speedRef = useRef(speed);
  speedRef.current = speed;

  /* ── the engine: started when the tool first comes near the screen ───── */
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const s = new Scope({ raster: canvases.raster.current!, rates: canvases.rates.current!, trace: canvases.trace.current! });
    scope.current = s;
    s.resize();
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(() => s.resize()) : null;
    ro?.observe(canvases.raster.current!);
    ro?.observe(canvases.rates.current!);
    const io = new IntersectionObserver(
      ([e]) => {
        const vis = !!e?.isIntersecting;
        want.current.visible = vis;
        if (vis && !engine.current) {
          const link = startCompose();
          link.onMessage = (m) => onMessageRef.current(m);
          engine.current = link;
          sentKey.current = simKey(compRef.current);
          link.send({ type: 'load', comp: compRef.current });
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
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const onMessageRef = useRef(onMessage);
  onMessageRef.current = onMessage;

  /** Tells the engine to run or pause from what the reader asked and whether the tool can be seen. */
  const applyRun = useCallback(() => {
    const w = want.current;
    const go = w.running && w.visible && !w.hidden;
    send(go ? { type: 'run', speed: SPEED_MS[speedRef.current] } : { type: 'pause' });
  }, [send]);

  // Without Still, the first network runs by itself; under Still nothing starts, and an automatic run stops.
  useEffect(() => {
    if (still) {
      if (want.current.auto) {
        want.current.running = false;
        want.current.auto = false;
        setRunning(false);
        applyRun();
      }
      return;
    }
    if (!want.current.running && !want.current.auto) {
      want.current.running = true;
      want.current.auto = true;
      setRunning(true);
      applyRun();
    }
  }, [still, applyRun]);

  /* ── composition changes go to the engine, debounced ─────────────────── */
  useEffect(() => {
    const key = simKey(comp);
    if (key === sentKey.current || !engine.current) return;
    const id = window.setTimeout(() => {
      sentKey.current = key;
      send({ type: 'load', comp });
    }, 150);
    return () => window.clearTimeout(id);
  }, [comp, send]);

  // the probe: a cell in the chosen population
  useEffect(() => {
    const p = layout.current.find((q) => q.id === probePop) ?? layout.current[0];
    if (!p) return;
    send({ type: 'probe', cell: p.start + Math.min(probeCell, p.size - 1) });
    scope.current?.resetTrace();
  }, [probePop, probeCell, layoutRev, send]);

  // the weight spread of a selected plastic projection, every second while it is selected
  useEffect(() => {
    if (sel?.kind !== 'proj') return;
    const pr = comp.projections.find((p) => p.id === sel.id);
    if (!pr?.plastic) return;
    send({ type: 'weights', proj: pr.id });
    const id = window.setInterval(() => send({ type: 'weights', proj: pr.id }), 1000);
    return () => window.clearInterval(id);
  }, [sel, comp.projections, send]);

  // a share link opens its composition
  useEffect(() => {
    const h = window.location.hash;
    const at = h.indexOf(HASH_KEY);
    if (at < 0) return;
    const c = decodeComposition(h.slice(at + HASH_KEY.length));
    if (c) {
      setComp(c);
      setPresetId('custom');
      setNote(t('lab.compose.from-link', { defaultValue: 'Opened from a link.' }));
    }
  }, [t]);

  const update = useCallback((fn: (c: Composition) => Composition) => {
    setComp((c) => fn(c));
    setPresetId((p) => (p === 'custom' ? p : 'custom'));
  }, []);

  const load = useCallback(
    (c: Composition, id: PresetId | 'starter' | 'custom') => {
      setComp(c);
      setPresetId(id);
      setSel(null);
      setProbePop(c.populations[0]?.id ?? '');
      setProbeCell(0);
      setNote('');
    },
    [],
  );

  useImperativeHandle(ref, () => ({
    loadPreset(id) {
      const p = presetById(id);
      if (p) load(localize(p.build(), id), id);
    },
    load(c) {
      load(c, 'custom');
    },
  }));

  const run = () => {
    want.current.running = !want.current.running;
    want.current.auto = false;
    setRunning(want.current.running);
    applyRun();
  };
  const step = () => {
    want.current.running = false;
    want.current.auto = false;
    setRunning(false);
    send({ type: 'step', ms: 10 });
  };
  const reset = () => send({ type: 'reset' });
  const changeSpeed = (s: Speed) => {
    setSpeed(s);
    speedRef.current = s;
    if (want.current.running) applyRun();
  };

  const addPop = () => {
    const ids = new Set(comp.populations.map((p) => p.id));
    let k = comp.populations.length + 1;
    while (ids.has(`p${k}`)) k++;
    const id = `p${k}`;
    if (comp.populations.length >= LIMITS.populations) return;
    const size = Math.max(1, Math.min(200, LIMITS.cells - totalCells(comp)));
    update((c) => ({
      ...c,
      populations: [
        ...c.populations,
        {
          id,
          name: t('lab.compose.new-pop', { defaultValue: 'Population {{n}}', n: k }),
          kind: 'exc',
          model: 'lif',
          izh: 'rs',
          size,
          noise: 1,
          drive: 1000,
          driveWeight: 1,
          pulse: null,
          ...freeSpot(c.populations),
        },
      ],
    }));
    setSel({ kind: 'pop', id });
  };
  const connect = (from: string, to: string) => {
    const existing = comp.projections.find((p) => p.from === from && p.to === to);
    if (existing) {
      setSel({ kind: 'proj', id: existing.id });
      return;
    }
    if (comp.projections.length >= LIMITS.projections) return;
    const ids = new Set(comp.projections.map((p) => p.id));
    let id = `${from}-${to}`.slice(0, 24);
    let k = 2;
    while (ids.has(id)) id = `${from}-${to}`.slice(0, 20) + `-${k++}`;
    const fromSize = comp.populations.find((p) => p.id === from)?.size ?? 1;
    const p = Math.min(1, Math.max(0.001, 50 / Math.max(1, fromSize)));
    update((c) => ({ ...c, projections: [...c.projections, { id, from, to, p, weight: 1, delay: 1.5, plastic: false }] }));
    setSel({ kind: 'proj', id });
  };

  /* ── files and links ─────────────────────────────────────────────────── */
  const fileInput = useRef<HTMLInputElement>(null);
  const save = () => {
    const blob = new Blob([JSON.stringify(comp, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `${comp.name.replace(/[^\w-]+/g, '-').toLowerCase() || 'brain'}.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    setNote(t('lab.compose.saved', { defaultValue: 'Saved as a file.' }));
  };
  const open = async (file: File | undefined) => {
    if (!file) return;
    if (file.size > 500_000) {
      setNote(t('lab.compose.file-big', { defaultValue: 'That file is too large to be a composition.' }));
      return;
    }
    try {
      const c = parseComposition(JSON.parse(await file.text()));
      if (!c) throw new Error('invalid');
      load(c, 'custom');
      setNote(t('lab.compose.opened', { defaultValue: 'Opened {{name}}.', name: c.name }));
    } catch {
      setNote(t('lab.compose.file-bad', { defaultValue: 'That file is not a composition. Open a file saved from the lab.' }));
    }
  };
  const share = async () => {
    const url = `${window.location.origin}${window.location.pathname}#${HASH_KEY}${encodeComposition(comp)}`;
    window.history.replaceState(null, '', url);
    try {
      await navigator.clipboard.writeText(url);
      setNote(t('lab.compose.copied', { defaultValue: 'Link copied. It holds the whole composition.' }));
    } catch {
      setNote(t('lab.compose.in-bar', { defaultValue: 'The link is in the address bar.' }));
    }
  };

  const presetOptions = useMemo(
    () => [
      { value: 'starter', label: t('lab.compose.starter', { defaultValue: 'A first network' }) },
      ...PRESETS.map((p) => ({ value: p.id, label: presetText[p.id].title })),
      ...(presetId === 'custom' ? [{ value: 'custom', label: t('lab.compose.custom', { defaultValue: 'Your composition' }) }] : []),
    ],
    [presetId, presetText, t],
  );

  const probeP = comp.populations.find((p) => p.id === probePop) ?? comp.populations[0];
  const rasterH = 300;
  const ratesH = Math.max(120, Math.min(640, layout.current.length * 26));
  const synEstimate = expectedSynapses(comp);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const bands = useMemo(() => bandFractions(layout.current), [layoutRev]);

  return (
    <div ref={root} className="lb-tool" aria-labelledby={titleId}>
      <div className="lb-bar">
        <div className="lb-bar-group">
          <Btn onClick={run} pressed={running}>
            {running ? t('lab.run.pause', { defaultValue: 'Pause' }) : t('lab.run.run', { defaultValue: 'Run' })}
          </Btn>
          <Btn ghost onClick={step} label={t('lab.compose.step-label', { defaultValue: 'Step 10 ms' })}>
            {t('lab.run.step', { defaultValue: 'Step' })}
          </Btn>
          <Btn ghost onClick={reset}>
            {t('lab.run.reset', { defaultValue: 'Reset' })}
          </Btn>
        </div>
        <Seg<Speed>
          legend={t('lab.compose.speed', { defaultValue: 'Speed' })}
          hideLegend
          value={speed}
          options={[
            { value: 'slow', label: t('lab.compose.slow', { defaultValue: 'Slow' }) },
            { value: 'real', label: t('lab.compose.real', { defaultValue: 'Real time' }) },
            { value: 'fast', label: t('lab.compose.fast', { defaultValue: 'Fast' }) },
          ]}
          onChange={changeSpeed}
        />
        <Pick
          label={t('lab.compose.preset', { defaultValue: 'Composition' })}
          hideLabel
          value={presetId}
          options={presetOptions}
          onChange={(v) => {
            if (v === 'starter') load(localize(starterComposition(), 'starter'), 'starter');
            else if (v !== 'custom') {
              const p = presetById(v);
              if (p) load(localize(p.build(), v), v as PresetId);
            }
          }}
        />
        <p className="lb-readout" aria-live="off">
          <span ref={clock} className="lb-num">
            {t('lab.compose.clock', { defaultValue: '{{t}} s', t: lf.number(0, { minimumFractionDigits: 2 }) })}
          </span>
          <span ref={pace}>{t('lab.compose.paused', { defaultValue: 'Paused' })}</span>
        </p>
      </div>

      <div className="lb-work">
        <div className="lb-canvas-col">
          <Diagram
            ref={diagram}
            comp={comp}
            sel={sel}
            onSelect={setSel}
            onMove={(id, x, y) => setComp((c) => ({ ...c, populations: c.populations.map((p) => (p.id === id ? { ...p, x, y } : p)) }))}
            onConnect={connect}
          />
          <p className="lb-hint">
            {t('lab.compose.key', {
              defaultValue: 'Plus marks an excitatory population and an arrow its connection. Minus and a bar mark inhibitory ones.',
            })}
          </p>

      <p className="lb-status" role="status">
        {error ??
          (built
            ? t('lab.compose.built', {
                defaultValue: '{{n}} cells, {{s}} synapses, built in {{ms}} ms.',
                n: lf.number(built.n),
                s: lf.number(built.synapses),
                ms: lf.number(Math.max(1, Math.round(built.buildMs))),
              })
            : t('lab.compose.estimate', {
                defaultValue: '{{n}} cells, about {{s}} synapses.',
                n: lf.number(totalCells(comp)),
                s: lf.number(Math.round(synEstimate)),
              }))}
      </p>

      <div className="lb-plots">
        <figure className="lb-plot lb-plot--raster">
          <figcaption className="lb-plot-head">
            <span className="lb-plot-title">{t('lab.plot.raster', { defaultValue: 'Spikes' })}</span>
            <span className="lb-plot-key">
              {t('lab.plot.raster-key', { defaultValue: 'One row per cell, the last second. Inhibitory cells draw taller ticks.' })}
            </span>
          </figcaption>
          <div className="lb-plot-body" dir="ltr">
            <ol className="lb-bands" aria-hidden="true" style={{ blockSize: rasterH }}>
              {layout.current.map((p, k) => {
                const name = comp.populations.find((q) => q.id === p.id)?.name ?? p.id;
                return (
                  <li key={p.id} style={{ insetBlockStart: `${bands.top[k]! * 100}%` }}>
                    {name}
                  </li>
                );
              })}
            </ol>
            <canvas
              ref={canvases.raster}
              className="lb-canvas"
              style={{ blockSize: rasterH }}
              role="img"
              aria-label={t('lab.plot.raster-alt-2', {
                defaultValue: 'A spike raster of the running network. Each tick is one spike, with rows grouped by population.',
              })}
            />
          </div>
        </figure>
        <figure className="lb-plot lb-plot--rates">
          <figcaption className="lb-plot-head">
            <span className="lb-plot-title">{t('lab.plot.rates', { defaultValue: 'Population rates' })}</span>
            <span className="lb-plot-key">{t('lab.plot.rates-key', { defaultValue: 'Each row scaled to its own peak, the last second.' })}</span>
          </figcaption>
          <div className="lb-plot-body lb-plot-body--rates" dir="ltr">
            <ol ref={rateLabels} className="lb-rate-list" style={{ blockSize: ratesH }}>
              {layout.current.map((p) => (
                <li key={p.id}>
                  <span className="lb-rate-name">{comp.populations.find((q) => q.id === p.id)?.name ?? p.id}</span>
                  <span className="lb-num" data-hz="">
                    {t('lab.unit.hz', { defaultValue: '{{v}} Hz', v: lf.number(0) })}
                  </span>
                </li>
              ))}
            </ol>
            <canvas
              ref={canvases.rates}
              className="lb-canvas"
              style={{ blockSize: ratesH }}
              role="img"
              aria-label={t('lab.plot.rates-alt', { defaultValue: 'The firing rate of each population over the last second.' })}
            />
          </div>
        </figure>
        <figure className="lb-plot lb-plot--trace">
          <figcaption className="lb-plot-head">
            <span className="lb-plot-title">{t('lab.plot.trace', { defaultValue: 'One cell’s membrane' })}</span>
            <span className="lb-plot-key">{t('lab.plot.trace-key', { defaultValue: 'The last half second.' })}</span>
          </figcaption>
          <div className="lb-probe">
            <Pick
              label={t('lab.plot.probe-pop', { defaultValue: 'Population' })}
              value={probeP?.id ?? ''}
              options={comp.populations.map((p) => ({ value: p.id, label: p.name }))}
              onChange={(v) => {
                setProbePop(v);
                setProbeCell(0);
              }}
            />
            {probeP && probeP.size > 1 ? (
              <Range
                label={t('lab.plot.probe-cell', { defaultValue: 'Cell' })}
                value={Math.min(probeCell, probeP.size - 1)}
                min={0}
                max={probeP.size - 1}
                step={1}
                format={(v) => lf.number(v + 1)}
                onChange={(v) => setProbeCell(Math.round(v))}
              />
            ) : null}
          </div>
          <canvas
            ref={canvases.trace}
            className="lb-canvas"
            style={{ blockSize: 150 }}
            dir="ltr"
            role="img"
            aria-label={t('lab.plot.trace-alt', { defaultValue: 'The membrane potential of the chosen cell over the last half second.' })}
          />
        </figure>
      </div>

        </div>
        <Inspector
          comp={comp}
          sel={sel}
          update={update}
          onSelect={setSel}
          onAdd={addPop}
          onConnect={connect}
          weights={weights}
        />
      </div>

      <div className="lb-files">
        <Btn ghost onClick={save}>
          {t('lab.files.save', { defaultValue: 'Save file' })}
        </Btn>
        <Btn ghost onClick={() => fileInput.current?.click()}>
          {t('lab.files.open', { defaultValue: 'Open file' })}
        </Btn>
        <Btn ghost onClick={() => void share()}>
          {t('lab.files.link', { defaultValue: 'Copy link' })}
        </Btn>
        {/* ui-handrolled-ok: the hidden file input behind "Open file"; the visible control is the pill above */}
        <input
          ref={fileInput}
          type="file"
          accept="application/json,.json"
          className="lb-sr"
          tabIndex={-1}
          aria-hidden="true"
          onChange={(e) => {
            void open(e.target.files?.[0]);
            e.target.value = '';
          }}
        />
        <p className="lb-note" role="status">
          {note}
        </p>
      </div>
    </div>
  );
});
