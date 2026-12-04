/**
 * The debug view's model (Sprint 16, feature 23; REF-N14): what `?flyover-debug` shows, read from the engine's debug hook
 * (`window.__flyover`, installed only under that parameter) and from the engine's public status. Framework-free; the panel
 * that draws it is `components/flyover/DebugPanel.tsx`, loaded only when the parameter is present.
 *
 * Nothing here runs on its own clock (P-4): the model is re-read when the engine changes state, on each of its measured
 * frames (at most every `REFRESH_MS`) and when a control is used, so a page at rest costs nothing and the panel shows the
 * last frame's numbers.
 */
import { onFlyover } from './bridge';
import type { EngineProbe } from './telemetry';
import type { FlyoverOffReason, FlyoverState, QualityTier } from './types';

/** The query parameter that turns the debug view on. */
export const DEBUG_PARAM = 'flyover-debug';

/** The least time between two refreshes driven by frames, ms. */
export const REFRESH_MS = 120;

/** A box in viewport px: a plane as painted, or a margin reservation. */
export interface OutlineBox {
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface PlaneOutline extends OutlineBox {
  kind: string;
}
export interface MarginOutline extends OutlineBox {
  family: string;
  side: 'start' | 'end';
  granted: boolean;
}

/** The slice of `window.__flyover` this view reads and drives (a hook missing a member reads as "nothing to show"). */
export interface DebugHookLike {
  readonly state?: FlyoverState;
  readonly reason?: FlyoverOffReason | null;
  readonly tier?: QualityTier;
  readonly planeCount?: number;
  readonly pending?: { frame: boolean; timer: boolean; channels: readonly string[] };
  readonly families?: readonly string[];
  readonly outlines?: { planes: readonly PlaneOutline[]; margins: readonly MarginOutline[] };
  readonly quality?: { p50: number; p95: number; frames: number; ceiling: QualityTier; failCause: string | null };
  seek?(t: number | null, dir?: 'lift' | 'down'): void;
  setAmbientIdleMs?(ms: number): void;
}

export interface DebugSnapshot {
  state: FlyoverState | null;
  reason: FlyoverOffReason | null;
  tier: QualityTier | null;
  ceiling: QualityTier | null;
  driver: 'scroll' | 'frame';
  planeCount: number;
  families: string[];
  /** `frame`, `timer` and the channels asked for, or empty at rest. */
  pending: string[];
  p50: number;
  p95: number;
  frames: number;
  failCause: string | null;
  planes: PlaneOutline[];
  margins: MarginOutline[];
  /** Whether the engine's debug hook is installed (the controls work only then). */
  hooked: boolean;
}

export const EMPTY_SNAPSHOT: DebugSnapshot = {
  state: null,
  reason: null,
  tier: null,
  ceiling: null,
  driver: 'frame',
  planeCount: 0,
  families: [],
  pending: [],
  p50: 0,
  p95: 0,
  frames: 0,
  failCause: null,
  planes: [],
  margins: [],
  hooked: false,
};

/** What the pending report says, as a short list: nothing at rest. */
export function pendingList(p: { frame: boolean; timer: boolean; channels: readonly string[] } | undefined): string[] {
  if (!p) return [];
  const out: string[] = [];
  if (p.frame) out.push('frame');
  if (p.timer) out.push('timer');
  for (const ch of p.channels) out.push(ch);
  return out;
}

/** One reading of the engine: the hook where it is installed, the public status where it is not. */
export function readSnapshot(hook: DebugHookLike | undefined, engine: EngineProbe): DebugSnapshot {
  const status = engine.status();
  if (!hook) {
    return {
      ...EMPTY_SNAPSHOT,
      state: status?.state ?? null,
      reason: status?.reason ?? null,
      tier: status?.tier ?? null,
    };
  }
  const q = hook.quality;
  return {
    state: hook.state ?? status?.state ?? null,
    reason: hook.reason ?? status?.reason ?? null,
    tier: hook.tier ?? status?.tier ?? null,
    ceiling: q?.ceiling ?? null,
    driver: 'frame',
    planeCount: hook.planeCount ?? 0,
    families: [...(hook.families ?? [])],
    pending: pendingList(hook.pending),
    p50: q?.p50 ?? 0,
    p95: q?.p95 ?? 0,
    frames: q?.frames ?? 0,
    failCause: q?.failCause ?? null,
    planes: [...(hook.outlines?.planes ?? [])],
    margins: [...(hook.outlines?.margins ?? [])],
    hooked: true,
  };
}

export interface DebugController {
  snapshot(): DebugSnapshot;
  /** Hold the transition at `t` (0 flat to 1 settled); `null` lets it go on (04's `seek`). */
  seek(t: number | null): void;
  /** The ambient idle window, ms (01's `setAmbientIdleMs`). */
  setAmbientIdleMs(ms: number): void;
  stop(): void;
}

/**
 * Starts the model: calls `onChange` with a fresh snapshot now, on every engine state change and on measured frames
 * (throttled). `readHook` returns the debug hook (`window.__flyover`) or undefined.
 */
export function startDebug(
  engine: EngineProbe,
  readHook: () => DebugHookLike | undefined,
  now: () => number,
  onChange: (snap: DebugSnapshot) => void,
): DebugController {
  let last = EMPTY_SNAPSHOT;
  let at = Number.NEGATIVE_INFINITY;
  const refresh = (): void => {
    at = now();
    last = readSnapshot(readHook(), engine);
    onChange(last);
  };
  const offState = onFlyover('state', refresh);
  const offTransition = onFlyover('transition', () => {
    if (now() - at >= REFRESH_MS) refresh();
  });
  const offFrame = engine.onFrame(() => {
    if (now() - at >= REFRESH_MS) refresh();
  });
  refresh();
  return {
    snapshot: () => last,
    seek(t) {
      readHook()?.seek?.(t === null ? null : Math.min(1, Math.max(0, t)), 'lift');
      refresh();
    },
    setAmbientIdleMs(ms) {
      if (!Number.isFinite(ms)) return;
      readHook()?.setAmbientIdleMs?.(Math.max(0, Math.round(ms)));
      refresh();
    },
    stop() {
      offState();
      offTransition();
      offFrame();
    },
  };
}
