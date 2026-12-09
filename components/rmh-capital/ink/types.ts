/** The contract between the controller (three-free) and the lazy field chunk (InkField.tsx). Types only. */
import type { InkPalette } from './palette';
import type { FieldLayout, HeroOp, InkTone } from './registry';

export interface HeroInput {
  op: HeroOp;
  tone: InkTone;
  /** Eased pointer tilt, -1..1 on each axis. */
  tiltX: number;
  tiltY: number;
  /** 0..1: how strongly the ink brightens toward the pointer (deep only). */
  glow: number;
  /** The pointer inside the hero window, 0..1, y up. */
  glowX: number;
  glowY: number;
}

/** The eased pointer as the field sees it: viewport px, the pull's radius in px and its strength 0..1 (0 = at rest). */
export interface PointerInput {
  x: number;
  y: number;
  radius: number;
  pull: number;
}

export interface FrameInput {
  /** The noise phase: the drift plus the tape's position. */
  phase: number;
  layout: FieldLayout;
  paper: boolean;
  deep: boolean;
  hero: HeroInput | null;
  pointer: PointerInput;
}

/** The contrast of the frame just rendered, sampled after the blend onto each ground (development only). */
export interface FieldStats {
  paper: { min: number; mean: number } | null;
  tint: { min: number; mean: number } | null;
  deep: { min: number; mean: number } | null;
  hero: { min: number; mean: number } | null;
}

export interface FieldHandle {
  /** The detached canvas the copies read from. */
  readonly canvas: HTMLCanvasElement;
  /** Renders one frame (synchronously): the copies must follow in the same task. */
  frame(input: FrameInput, wantStats?: boolean): FieldStats | null;
  dispose(): void;
}

export interface FieldOptionsIn {
  palette: InkPalette;
  /** The WebGL context was lost: the controller falls back to the CSS state. */
  onLost: () => void;
}
