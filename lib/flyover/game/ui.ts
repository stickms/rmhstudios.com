/**
 * The contract between the run (lib, framework-free) and its React half (`components/flyover/game/`), and the slot that
 * joins them (Sprint 16, feature 22, FR-6). `lib/` never imports `components/`, so `components/flyover/boot.ts` hands this
 * module a loader (`setGameUi(() => import('./game/ui'))`) and the run asks for it only when the pad is first up: the
 * React components and their stylesheet's consumers cost the boot chunk a loader and nothing more.
 */
import type { Action } from './keys';
import { orFallback } from '@/lib/errors/settle';

export type Labels = Readonly<Record<string, string>>;

/** What the start bar on the pad shows. */
export interface BarProps {
  labels: Labels;
  /** "4,310 px to the finish", the number in the page's locale. */
  finish: string;
  /** "Speed 700 px/s". */
  speed: string;
  onStart(): void;
}

export type OverlayPhase = 'idle' | 'playing' | 'fell' | 'finished';

export interface ResultView {
  fell: boolean;
  time: string;
  grade: string;
  breakdown: string;
  /** "Best 1:02.3", or empty. */
  best: string;
  newBest: boolean;
}

export interface OverlayView {
  phase: OverlayPhase;
  muted: boolean;
  /** The pointer is coarse: show the four touch controls. */
  touch: boolean;
  result: ResultView | null;
}

export interface OverlayHandlers {
  onMute(): void;
  onClose(): void;
  onAgain(): void;
  onTouch(action: Exclude<Action, 'quit'>, down: boolean): void;
}

export interface OverlayHandle {
  /** The root element in the hud layer (the live region and every control are inside it). */
  readonly el: HTMLElement;
  render(view: OverlayView): void;
  /** The timer's text, written straight to its node (no render). */
  setTime(text: string): void;
  /** Say something in the polite live region. */
  announce(text: string): void;
  /** Move focus: to the play group (keys work, nothing activates on Space) or to the finish card's first button. */
  focus(target: 'play' | 'card'): void;
  /** The boxes of the controls now on screen, viewport px, in four fixed slots (null for a control not shown): the keep-outs. */
  boxes(): Array<DOMRect | null>;
  dispose(): void;
}

export interface GameUi {
  /** Mounts the start bar into `el` (the hud plane posed with the pad); returns the unmount. */
  mountBar(el: HTMLElement, props: BarProps): () => void;
  /** Mounts the hud root (timer, mute, close, touch controls, the finish card, the live region) into `parent`. */
  mountOverlay(parent: HTMLElement, labels: Labels, handlers: OverlayHandlers): OverlayHandle;
}

let loader: (() => Promise<GameUi>) | null = null;
let loaded: Promise<GameUi | null> | null = null;

/** Called once by `boot.ts` with a dynamic import of the React half. */
export function setGameUi(next: () => Promise<GameUi>): void {
  loader = next;
  loaded = null;
}

/** The React half, loaded on first use; null when none was registered or it failed to load (the game is then simply absent). */
export function loadGameUi(): Promise<GameUi | null> {
  if (!loader) return Promise.resolve(null);
  loaded ??= orFallback<GameUi | null, null>(loader, null, { source: 'flyover:game-ui' });
  return loaded;
}
