/**
 * Contracts of the idle takeover (design: docs/superpowers/specs/2026-12-06-mjify-design.md, section 8). The
 * controller is a state machine over these interfaces so it can be tested with fakes; `overlay.ts` is the real
 * engine and `IdleMjifyMount.tsx` the real environment. Type-only.
 */

export type IdleState = 'armed' | 'prep' | 'waiting' | 'morph' | 'settled' | 'return';

/** A takeover that is ready to show: the page is captured, the assignment solved, the overlay built but invisible. */
export interface PreparedTakeover {
  /** Fade the overlay in and start the forward morph. `onSettled` fires when the morph has come to rest. */
  show(onSettled: () => void): void;
  /** Quick reverse, fade out, release everything. Resolves when the page is clear. Never rejects. */
  returnHome(): Promise<void>;
  /** Remove the overlay and release everything now, without animation. Idempotent. */
  dispose(): void;
}

export interface IdleEngine {
  /**
   * Capture, solve and build. Resolves null when the takeover cannot run (capture refused, no WebGL2, aborted).
   * Rejects only on an unexpected failure; the controller counts both a rejection and a null that is not an abort.
   * Must honour `signal`: once aborted it releases what it built and resolves null.
   */
  prepare(signal: AbortSignal): Promise<PreparedTakeover | null>;
}

/** Everything the controller reads from the outside world. */
export interface IdleEnv {
  now(): number;
  setTimeout(fn: () => void, ms: number): number;
  clearTimeout(id: number): void;
  /** FR-I8, evaluated at the moment of the call. */
  preconditionsOk(): boolean;
}

export interface IdleController {
  readonly state: IdleState;
  /**
   * The visitor has been idle since `idleSince` (env.now() clock) and the preparation lead has passed: check the
   * preconditions and begin. No-op unless armed. Calls `onArmed` if it declines.
   */
  begin(idleSince: number): void;
  /** Any qualifying input (FR-I1). */
  activity(): void;
  /** FR-I6: resize, hidden, blur, route change, pagehide. Immediate teardown. */
  interrupt(): void;
  /** Called whenever the controller is back in `armed` and the mount should restart its idle timer. */
  onArmed: (() => void) | null;
  dispose(): void;
}

/**
 * controller.ts exports: createIdleController(engine: IdleEngine, env: IdleEnv): IdleController
 * overlay.ts exports:    createIdleEngine(): IdleEngine
 * capture.ts exports:    capturePageSquare(signal: AbortSignal): Promise<{ canvas: HTMLCanvasElement; side: number; scale: number; rect: { left: number; top: number; size: number } } | null>
 * preconditions.ts exports: idlePreconditionsOk(): boolean ; idleAllowedByPref(): boolean
 */
