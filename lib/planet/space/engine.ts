/**
 * The one worker that draws the space and the globe (./worker.ts), and the inks it draws them in. It is started once and
 * goes on through every page that takes another's place in the document.
 */
import type { Inks, Told } from './worker';

const root = document.documentElement;

let worker: Worker | null | undefined;
const heard = new Set<(said: string) => void>();
const broken = new Set<() => void>();

export const canDraw = (): boolean =>
  worker !== null && 'OffscreenCanvas' in window && 'transferControlToOffscreen' in HTMLCanvasElement.prototype;

export function tell(told: Told, move: Transferable[] = []): void {
  if (worker === undefined) {
    worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }: MessageEvent<string>) => heard.forEach((run) => run(data));
    // A browser that cannot run it keeps the drawings the page came with.
    worker.onerror = () => {
      worker = null;
      broken.forEach((run) => run());
    };
    document.addEventListener('visibilitychange', () => tell({ to: 'hide', hidden: document.hidden }));
  }
  worker?.postMessage(told, move);
}

export function listen(run: (said: string) => void, gone: () => void): void {
  heard.add(run);
  broken.add(gone);
}

let probe: HTMLElement | undefined;
let dot: CanvasRenderingContext2D | null = null;

/** The inks of this page, or of the pages of a set, as the browser works them out for this theme (globe-nav.css). */
export function inksOf(set?: string): Inks {
  if (!probe) {
    probe = document.createElement('i');
    probe.className = 'space-ink';
    // Beside the body, whose tones are the page's own.
    root.append(probe);
    dot = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', {
      willReadFrequently: true,
    });
  }
  if (set) probe.dataset.set = set;
  else delete probe.dataset.set;
  const s = getComputedStyle(probe);
  const inks = {
    ground: s.color,
    set: s.borderTopColor,
    lit: s.borderBottomColor,
    deep: s.borderLeftColor,
    signal: s.borderRightColor,
    dyes: [s.outlineColor, s.caretColor, s.textDecorationColor, s.columnRuleColor],
  };
  let night = false;
  if (dot) {
    dot.fillStyle = inks.ground;
    dot.fillRect(0, 0, 1, 1);
    const [r, g, b] = dot.getImageData(0, 0, 1, 1).data as unknown as [number, number, number];
    night = r * 0.3 + g * 0.59 + b * 0.11 < 128;
  }
  return { ...inks, night };
}
