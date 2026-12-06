/**
 * The engine wiring of the /mjify page: the sim runner and renderer on the stage canvas, the preset list, solving,
 * GIF export and drawing mode. Every piece of imperative state lives in one ref (`m`) so the handlers stay valid
 * across renders; React state holds only what the markup shows, and frames never go through it.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { motionStill } from '@/lib/appearance/prefs';
import { toast } from '@/lib/toast';
import {
  APP_DST_FORCE,
  APP_SWAPS_PER_PIXEL,
  DRAW_COLORS,
  DRAW_SIDE,
  GIF_MAX_FRAMES,
  PROXIMITY_DEFAULT,
  SIDE_DEFAULT,
  SIM_SPACE,
  STAGE_MAX_BACKING,
} from '../engine/constants';
import type {
  BuiltinPresetRef,
  Core,
  DrawSession,
  DrawState,
  GenerationSettings,
  JobHandle,
  Preset,
  RgbImage,
  SimFrame,
  SimRunner,
  SolveResult,
  VoronoiRenderer,
} from '../engine/types';
import { getEngine, type Engine } from './engine';

export type AppState = 'loading' | 'ready' | 'solving' | 'recording' | 'drawing' | 'unsupported';

export interface Draft {
  settings: GenerationSettings;
  sourceImage: RgbImage | null;
  /** True once the visitor typed in the Name field; a new source image then keeps that name. */
  nameTouched: boolean;
}

export interface Progress {
  percent: number;
  /** False until the solver reports its first progress above zero. */
  started: boolean;
}

export interface CurrentPreset {
  id: string;
  name: string;
  builtin: boolean;
}

/** Progress is shown a few times a second at most. */
const PROGRESS_MIN_INTERVAL_MS = 250;
const NEW_CROP = { x: 0, y: 0, scale: 1 } as const;

interface Stroke {
  id: number;
  last: { x: number; y: number } | null;
  current: { x: number; y: number };
  released: boolean;
}

interface Internals {
  engine: Engine | null;
  core: Core | null;
  renderer: VoronoiRenderer | null;
  runner: SimRunner | null;
  canvas: HTMLCanvasElement | null;
  /** The cells at home, drawn while solving and for the still picture. */
  grid: Float32Array | null;
  /** Draw `grid` instead of the sim's positions. */
  gridMode: boolean;
  state: AppState;
  preset: Preset | null;
  previous: Preset | null;
  reverse: boolean;
  user: Preset[];
  loaded: Map<string, Preset>;
  selectToken: number;
  cssSize: number;
  disposed: boolean;
  last: { settings: GenerationSettings; sourceImage: RgbImage } | null;
  job: JobHandle<SolveResult> | JobHandle<Uint8Array> | null;
  cancelled: boolean;
  lastProgressAt: number;
  progressStarted: boolean;
  draw: {
    state: DrawState | null;
    session: DrawSession | null;
    stroke: Stroke | null;
    color: number;
    token: number;
  };
}

export function useMjify() {
  const { t } = useTranslation('mjify');
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [state, setStateValue] = useState<AppState>('loading');
  const [unsupportedReason, setUnsupportedReason] = useState<'webgl' | 'failed'>('webgl');
  const [userPresets, setUserPresets] = useState<Preset[]>([]);
  const [current, setCurrent] = useState<CurrentPreset | null>(null);
  const [reverse, setReverseValue] = useState(false);
  const [solve, setSolve] = useState<Progress>({ percent: 0, started: false });
  const [gif, setGif] = useState({ frames: 0, total: GIF_MAX_FRAMES });
  const [drawColor, setDrawColorValue] = useState(0);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [dialogKey, setDialogKey] = useState(0);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [imageError, setImageError] = useState<string | null>(null);
  const [firstUse, setFirstUse] = useState(false);
  const [hasLastImage, setHasLastImage] = useState(false);

  const mRef = useRef<Internals | null>(null);
  if (mRef.current === null) {
    mRef.current = {
      engine: null,
      core: null,
      renderer: null,
      runner: null,
      canvas: null,
      grid: null,
      gridMode: false,
      state: 'loading',
      preset: null,
      previous: null,
      reverse: false,
      user: [],
      loaded: new Map(),
      selectToken: 0,
      cssSize: 0,
      disposed: false,
      last: null,
      job: null,
      cancelled: false,
      lastProgressAt: 0,
      progressStarted: false,
      draw: { state: null, session: null, stroke: null, color: 0, token: 0 },
    };
  }
  const m = mRef.current;
  const gone = useCallback(() => m.disposed || m.state === 'unsupported', [m]);

  const setApp = useCallback(
    (next: AppState) => {
      m.state = next;
      setStateValue(next);
    },
    [m],
  );

  // ── Drawing a frame ────────────────────────────────────────────────────────────────────────────────────────

  const redraw = useCallback(() => {
    const { renderer, runner } = m;
    if (!renderer) return;
    if (m.gridMode && m.grid) renderer.draw(m.grid);
    else if (runner) renderer.draw(runner.positions());
  }, [m]);

  /** Drawing mode: apply the brush for the stroke in progress. Runs inside the runner's frame callback. */
  const brushFrame = useCallback(() => {
    const { engine, runner, renderer } = m;
    const { state: drawState, stroke } = m.draw;
    if (!engine || !runner || !renderer || !drawState || !stroke) return;
    const touched = engine.draw.brushSegment(
      drawState,
      runner.positions(),
      stroke.last,
      stroke.current,
      DRAW_COLORS[m.draw.color]!,
      stroke.id,
    );
    stroke.last = stroke.current;
    if (stroke.released) m.draw.stroke = null;
    if (touched.length === 0) return;
    const force = engine.draw.strokeForce(stroke.id);
    for (const index of touched) runner.paint(index, force, stroke.id);
    renderer.setColors(engine.draw.drawColorsRgba(drawState));
    m.draw.session?.update(engine.draw.drawColorsRgb(drawState), drawState.strokeIds);
  }, [m]);

  const onFrame = useCallback(
    (_frame: SimFrame) => {
      if (m.state === 'drawing') brushFrame();
      redraw();
    },
    [m, brushFrame, redraw],
  );

  const ensureRunner = useCallback(
    (side: number, fresh = false): SimRunner => {
      const { engine, core } = m;
      if (!engine || !core) throw new Error('engine not ready');
      if (m.runner && m.runner.side === side && !fresh) return m.runner;
      m.runner?.dispose();
      const runner = engine.simRunner.createSimRunner(core, side, SIM_SPACE);
      runner.onFrame = onFrame;
      m.runner = runner;
      m.grid = engine.gl.gridPositions(side, SIM_SPACE);
      return runner;
    },
    [m, onFrame],
  );

  /** Show a preset: play it, or (reduced motion) draw the settled picture without moving anything. */
  const showPreset = useCallback(
    (preset: Preset, how: 'play' | 'still') => {
      const { engine, renderer } = m;
      if (!engine || !renderer) return;
      const runner = ensureRunner(preset.side);
      runner.stop();
      m.preset = preset;
      runner.setAssignments(preset.assignments);
      runner.setDstForce(APP_DST_FORCE);
      if (how === 'still') {
        const colors = new Uint8Array(preset.side * preset.side * 4);
        for (let cell = 0; cell < preset.assignments.length; cell++) {
          const from = preset.assignments[cell]! * 3;
          colors[cell * 4] = preset.source[from]!;
          colors[cell * 4 + 1] = preset.source[from + 1]!;
          colors[cell * 4 + 2] = preset.source[from + 2]!;
          colors[cell * 4 + 3] = 255;
        }
        renderer.setCells(preset.side, SIM_SPACE, colors);
        m.gridMode = true;
        redraw();
      } else {
        renderer.setCells(preset.side, SIM_SPACE, engine.image.rgbToRgba(preset.source));
        m.gridMode = false;
        runner.play(m.reverse);
        redraw();
      }
      setCurrent({ id: preset.id, name: preset.name, builtin: preset.builtin });
    },
    [m, ensureRunner, redraw],
  );

  const resize = useCallback(
    (cssSize: number) => {
      m.cssSize = cssSize;
      if (!m.renderer || cssSize <= 0) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      m.renderer.resize(Math.min(Math.round(cssSize * dpr), STAGE_MAX_BACKING));
      redraw();
    },
    [m, redraw],
  );

  // ── Presets ────────────────────────────────────────────────────────────────────────────────────────────────

  const loadPreset = useCallback(
    async (id: string): Promise<Preset | null> => {
      const { engine } = m;
      if (!engine) return null;
      const cached = m.loaded.get(id);
      if (cached) return cached;
      const user = m.user.find((p) => p.id === id);
      if (user) return user;
      const ref: BuiltinPresetRef | undefined = engine.presets.BUILTIN_PRESETS.find((p) => p.id === id);
      if (!ref) return null;
      const preset = await engine.presets.loadBuiltinPreset(ref);
      m.loaded.set(id, preset);
      return preset;
    },
    [m],
  );

  const selectPreset = useCallback(
    async (id: string) => {
      if (m.state !== 'ready') return;
      const token = ++m.selectToken;
      try {
        const preset = await loadPreset(id);
        if (!preset || token !== m.selectToken || m.disposed || m.state !== 'ready') return;
        showPreset(preset, 'play');
      } catch {
        toast.error(t('error.preset', { defaultValue: 'That preset could not be loaded.' }));
      }
    },
    [m, loadPreset, showPreset, t],
  );

  const play = useCallback(() => {
    if (m.state !== 'ready' || !m.runner || !m.preset) return;
    m.gridMode = false;
    if (m.engine) m.renderer?.setCells(m.preset.side, SIM_SPACE, m.engine.image.rgbToRgba(m.preset.source));
    m.runner.play(m.reverse);
    redraw();
  }, [m, redraw]);

  const setReverse = useCallback(
    (value: boolean) => {
      m.reverse = value;
      setReverseValue(value);
      if (m.state === 'ready') play();
    },
    [m, play],
  );

  const deleteSelected = useCallback(async () => {
    const { engine, preset } = m;
    if (!engine || !preset || preset.builtin || m.state !== 'ready') return;
    await engine.storage.deleteUserPreset(preset.id);
    m.user = m.user.filter((p) => p.id !== preset.id);
    setUserPresets(m.user);
    const first = engine.presets.BUILTIN_PRESETS[0];
    if (first) void selectPreset(first.id);
  }, [m, selectPreset]);

  // ── New image and solving ──────────────────────────────────────────────────────────────────────────────────

  const makeDraft = useCallback((): Draft => {
    const id = newId();
    const last = m.last;
    if (last && m.engine) {
      return {
        settings: { ...last.settings, id, name: m.engine.image.nextVersionName(last.settings.name) },
        sourceImage: last.sourceImage,
        nameTouched: false,
      };
    }
    return {
      settings: {
        id,
        name: '',
        proximity: PROXIMITY_DEFAULT,
        algorithm: 'fast',
        side: SIDE_DEFAULT,
        sourceCrop: { ...NEW_CROP },
        targetCrop: { ...NEW_CROP },
        customTarget: null,
      },
      sourceImage: null,
      nameTouched: false,
    };
  }, [m]);

  const openDialog = useCallback(
    (base?: Draft) => {
      setDraft(base ?? makeDraft());
      setImageError(null);
      setDialogKey((k) => k + 1);
      setDialogOpen(true);
    },
    [makeDraft],
  );

  const chooseFile = useCallback(
    async (file: File, target: 'source' | 'target') => {
      const { engine } = m;
      if (!engine || m.state !== 'ready') return;
      let image: RgbImage;
      try {
        image = await engine.image.decodeImage(file);
      } catch {
        if (m.disposed || m.state !== 'ready') return;
        const message = t('error.unreadable', { defaultValue: 'That file could not be read as an image.' });
        toast.error(message);
        if (!dialogOpenRef.current) openDialog();
        setImageError(message);
        return;
      }
      if (m.disposed || m.state !== 'ready') return;
      setImageError(null);
      const base = dialogOpenRef.current ? null : makeDraft();
      setDraft((previous) => {
        const from = base ?? previous ?? makeDraft();
        if (target === 'source') {
          return {
            ...from,
            sourceImage: image,
            settings: {
              ...from.settings,
              name: from.nameTouched ? from.settings.name : engine.image.defaultPresetName(file.name),
              sourceCrop: { ...NEW_CROP },
            },
          };
        }
        return { ...from, settings: { ...from.settings, customTarget: image, targetCrop: { ...NEW_CROP } } };
      });
      if (!dialogOpenRef.current) {
        setDialogKey((k) => k + 1);
        setDialogOpen(true);
      }
    },
    [m, makeDraft, openDialog, t],
  );

  const dialogOpenRef = useRef(false);
  dialogOpenRef.current = dialogOpen;

  const closeDialog = useCallback(() => setDialogOpen(false), []);

  const restorePrevious = useCallback(() => {
    if (gone()) return;
    const previous = m.previous;
    m.job = null;
    setApp('ready');
    if (previous) showPreset(previous, 'play');
  }, [m, gone, setApp, showPreset]);

  const startSolve = useCallback(async () => {
    const { engine, renderer } = m;
    if (!engine || !renderer || m.state !== 'ready' || !draft?.sourceImage) return;
    const sourceImage = draft.sourceImage;
    const settings: GenerationSettings = { ...draft.settings, name: draft.settings.name.trim() || 'untitled' };
    const { side } = settings;
    m.last = { settings, sourceImage };
    setHasLastImage(true);
    m.previous = m.preset;
    m.cancelled = false;
    m.lastProgressAt = 0;
    m.progressStarted = false;
    setDialogOpen(false);
    setSolve({ percent: 0, started: false });
    setApp('solving');

    try {
      const source = engine.image.applyCrop(sourceImage, settings.sourceCrop, side);
      m.runner?.stop();
      m.gridMode = true;
      ensureRunner(side);
      m.grid = engine.gl.gridPositions(side, SIM_SPACE);
      renderer.setCells(side, SIM_SPACE, engine.image.rgbToRgba(source));
      redraw();

      const resolved = await engine.target.resolveTarget(settings);
      const client = await engine.clientModule.getMjifyClient();
      if (gone()) return;
      if (m.cancelled) {
        restorePrevious();
        return;
      }
      const job = client.solve(
        {
          side,
          source,
          target: resolved.target,
          weights: resolved.weights,
          proximity: engine.image.scaleProximity(settings.proximity, side),
          algorithm: settings.algorithm,
          swapsPerPixel: APP_SWAPS_PER_PIXEL,
          preview: true,
        },
        (value, preview) => {
          if (gone() || m.state !== 'solving') return;
          if (preview) {
            m.renderer?.setColors(engine.image.rgbToRgba(preview));
            redraw();
          }
          const percent = Math.min(99, Math.floor(value * 100));
          const now = performance.now();
          const first = value > 0 && !m.progressStarted;
          if (now - m.lastProgressAt < PROGRESS_MIN_INTERVAL_MS && !first) return;
          m.lastProgressAt = now;
          if (value > 0) m.progressStarted = true;
          const started = m.progressStarted;
          setSolve((prev) => (prev.percent === percent && prev.started === started ? prev : { percent, started }));
        },
      );
      m.job = job;
      const result = await job.result;
      if (gone()) return;
      m.job = null;
      // A result that lands after Cancel was pressed is discarded: the visitor asked for the previous preset back.
      if (!result || m.cancelled) {
        restorePrevious();
        return;
      }
      setSolve({ percent: 100, started: true });
      const preset: Preset = {
        id: settings.id,
        name: settings.name,
        side,
        source,
        assignments: result.assignments,
        builtin: false,
      };
      m.user = [...m.user, preset];
      setUserPresets(m.user);
      void engine.storage.saveUserPreset(preset);
      engine.storage.markMjifiedOnce();
      setFirstUse(false);
      setApp('ready');
      showPreset(preset, 'play');
    } catch (error) {
      if (gone()) return;
      toast.error(error instanceof Error && error.message ? error.message : t('error.solve', { defaultValue: 'The image could not be processed.' }));
      restorePrevious();
    }
  }, [m, gone, draft, setApp, ensureRunner, redraw, restorePrevious, showPreset, t]);

  const cancelJob = useCallback(() => {
    m.cancelled = true;
    m.job?.cancel();
  }, [m]);

  // ── GIF ────────────────────────────────────────────────────────────────────────────────────────────────────

  const saveGif = useCallback(async () => {
    const { engine, preset } = m;
    if (!engine || !preset || m.state !== 'ready') return;
    m.cancelled = false;
    m.lastProgressAt = 0;
    setGif({ frames: 0, total: GIF_MAX_FRAMES });
    setApp('recording');
    const reverseNow = m.reverse;
    try {
      const client = await engine.clientModule.getMjifyClient();
      if (gone()) return;
      if (m.cancelled) {
        setApp('ready');
        return;
      }
      const job = client.exportGif(
        { side: preset.side, source: preset.source, assignments: preset.assignments, reverse: reverseNow },
        (frames, total) => {
          if (gone()) return;
          const now = performance.now();
          if (now - m.lastProgressAt < PROGRESS_MIN_INTERVAL_MS && frames < total) return;
          m.lastProgressAt = now;
          setGif({ frames, total });
        },
      );
      m.job = job;
      const bytes = await job.result;
      if (gone()) return;
      m.job = null;
      setApp('ready');
      if (bytes) download(bytes, engine.image.gifFileName(preset.name, reverseNow));
    } catch (error) {
      if (gone()) return;
      m.job = null;
      setApp('ready');
      toast.error(error instanceof Error && error.message ? error.message : t('error.gif', { defaultValue: 'The GIF could not be recorded.' }));
    }
  }, [m, gone, setApp, t]);

  // ── Drawing mode ───────────────────────────────────────────────────────────────────────────────────────────

  const beginDraw = useCallback(async () => {
    const { engine, renderer } = m;
    if (!engine || !renderer) return;
    const token = ++m.draw.token;
    m.draw.session?.stop();
    m.draw.session = null;
    m.draw.stroke = null;
    const drawState = engine.draw.createDrawState();
    m.draw.state = drawState;
    m.gridMode = false;
    const runner = ensureRunner(DRAW_SIDE, true);
    runner.setAssignments(Uint32Array.from({ length: DRAW_SIDE * DRAW_SIDE }, (_, i) => i));
    renderer.setCells(DRAW_SIDE, SIM_SPACE, engine.draw.drawColorsRgba(drawState));
    runner.setKeepAlive(true);
    redraw();
    try {
      const resolved = await engine.target.resolveTarget({
        side: DRAW_SIDE,
        targetCrop: { ...NEW_CROP },
        customTarget: null,
      });
      const client = await engine.clientModule.getMjifyClient();
      if (gone() || token !== m.draw.token || m.state !== 'drawing') return;
      m.draw.session = client.startDrawing(
        {
          target: resolved.target,
          weights: resolved.weights,
          proximity: engine.image.scaleProximity(PROXIMITY_DEFAULT, DRAW_SIDE),
        },
        (assignments) => {
          if (token === m.draw.token && m.state === 'drawing') m.runner?.setAssignments(assignments);
        },
      );
    } catch (error) {
      if (gone() || token !== m.draw.token) return;
      toast.error(error instanceof Error && error.message ? error.message : t('error.draw', { defaultValue: 'Drawing mode could not start.' }));
    }
  }, [m, gone, ensureRunner, redraw, t]);

  const startDraw = useCallback(() => {
    if (m.state !== 'ready') return;
    m.previous = m.preset;
    m.runner?.stop();
    setApp('drawing');
    void beginDraw();
  }, [m, setApp, beginDraw]);

  const leaveDraw = useCallback(() => {
    m.draw.token++;
    m.draw.session?.stop();
    m.draw.session = null;
    m.draw.stroke = null;
    // The drawing's stroke ids live in the sim, so the sim is not reused.
    m.runner?.dispose();
    m.runner = null;
  }, [m]);

  const backFromDraw = useCallback(() => {
    if (m.state !== 'drawing') return;
    leaveDraw();
    setApp('ready');
    if (m.previous) showPreset(m.previous, 'play');
  }, [m, leaveDraw, setApp, showPreset]);

  const resetDraw = useCallback(() => {
    if (m.state !== 'drawing') return;
    void beginDraw();
  }, [m, beginDraw]);

  const setDrawColor = useCallback(
    (index: number) => {
      m.draw.color = index;
      setDrawColorValue(index);
    },
    [m],
  );

  useEffect(() => {
    if (state !== 'drawing') return;
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) return;
      const index = Number(event.key) - 1;
      if (Number.isInteger(index) && index >= 0 && index < DRAW_COLORS.length) setDrawColor(index);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [state, setDrawColor]);

  const simPoint = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    return {
      x: ((event.clientX - rect.left) * SIM_SPACE) / (rect.width || 1),
      y: ((event.clientY - rect.top) * SIM_SPACE) / (rect.height || 1),
    };
  };

  const pointerDown = useCallback(
    (event: React.PointerEvent<HTMLCanvasElement>) => {
      const drawState = m.draw.state;
      if (m.state !== 'drawing' || !drawState || event.button !== 0) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      drawState.strokeCount += 1;
      m.draw.stroke = { id: drawState.strokeCount, last: null, current: simPoint(event), released: false };
    },
    [m],
  );

  const pointerMove = useCallback(
    (event: React.PointerEvent<HTMLCanvasElement>) => {
      const stroke = m.draw.stroke;
      if (m.state === 'drawing' && stroke && !stroke.released) stroke.current = simPoint(event);
    },
    [m],
  );

  const pointerUp = useCallback(
    (event: React.PointerEvent<HTMLCanvasElement>) => {
      const stroke = m.draw.stroke;
      if (m.state !== 'drawing' || !stroke) return;
      stroke.current = simPoint(event);
      stroke.released = true;
    },
    [m],
  );

  // ── Mount ──────────────────────────────────────────────────────────────────────────────────────────────────

  useEffect(() => {
    let alive = true;
    m.disposed = false;

    const fail = (reason: 'webgl' | 'failed') => {
      setUnsupportedReason(reason);
      setApp('unsupported');
    };

    void (async () => {
      let engine: Engine;
      try {
        engine = await getEngine();
      } catch {
        if (alive) fail('failed');
        return;
      }
      if (!alive) return;
      const canvas = canvasRef.current;
      if (!engine.gl.webgl2Available() || !canvas) {
        fail('webgl');
        return;
      }
      const renderer = engine.gl.createVoronoiRenderer(canvas, { textured: false, transparent: false });
      if (!renderer) {
        fail('webgl');
        return;
      }
      m.engine = engine;
      m.renderer = renderer;
      m.canvas = canvas;
      try {
        m.core = await engine.coreLoader.getPageCore();
        if (!alive) return;
        m.user = await engine.storage.listUserPresets();
        if (!alive) return;
        setUserPresets(m.user);
        setFirstUse(!engine.storage.hasMjifiedOnce());
        const refs = engine.presets.BUILTIN_PRESETS;
        const ref = refs[Math.floor(Math.random() * refs.length)]!;
        const preset = await loadPreset(ref.id);
        if (!alive || !preset) return;
        resize(m.cssSize || canvas.clientWidth);
        const still = motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        setApp('ready');
        showPreset(preset, still ? 'still' : 'play');
      } catch {
        if (alive) fail('failed');
      }
    })();

    const onLost = (event: Event) => {
      event.preventDefault();
      m.cancelled = true;
      m.job?.cancel();
      m.job = null;
      leaveDraw();
      setDialogOpen(false);
      fail('webgl');
    };
    const canvasEl = canvasRef.current;
    canvasEl?.addEventListener('webglcontextlost', onLost);

    return () => {
      alive = false;
      m.disposed = true;
      canvasEl?.removeEventListener('webglcontextlost', onLost);
      m.job?.cancel();
      m.job = null;
      m.draw.session?.stop();
      m.draw.session = null;
      m.runner?.dispose();
      m.runner = null;
      m.renderer?.dispose();
      m.renderer = null;
    };
    // The mount effect runs once; every handler it calls reads live state from `m`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return {
    t,
    canvasRef,
    state,
    unsupportedReason,
    engine: m.engine,
    userPresets,
    current,
    reverse,
    solve,
    gif,
    drawColor,
    dialogOpen,
    dialogKey,
    draft,
    setDraft,
    imageError,
    firstUse,
    hasLastImage,
    resize,
    selectPreset,
    play,
    setReverse,
    deleteSelected,
    openDialog: () => openDialog(),
    closeDialog,
    chooseFile,
    startSolve,
    cancelJob,
    saveGif,
    startDraw,
    resetDraw,
    backFromDraw,
    setDrawColor,
    pointerDown,
    pointerMove,
    pointerUp,
  };
}

export type Mjify = ReturnType<typeof useMjify>;

function newId(): string {
  const c = globalThis.crypto;
  if (c && typeof c.randomUUID === 'function') return c.randomUUID();
  return `p${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}

function download(bytes: Uint8Array, fileName: string): void {
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'image/gif' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = fileName;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
