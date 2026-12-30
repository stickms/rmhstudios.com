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

/**
 * What the probe is asked: the page's own inks, or the theme's where a page has no ground of its own
 * (web-rs/crates/ui/sheets/ground.css). Written on the element, above every sheet: an extension that recolours the page
 * would recolour the drawing with it, and only in part.
 */
const INKS = Object.entries({
  display: 'none',
  color: 'var(--ground,var(--site-bg))',
  'border-top-color': 'var(--set,color-mix(in oklab,var(--site-accent) 38%,var(--site-bg)))',
  'border-bottom-color': 'var(--ground-lit,color-mix(in oklab,var(--site-surface) 80%,var(--site-accent)))',
  'border-left-color': 'oklch(from var(--set-hue,var(--site-accent)) calc(var(--site-ground-l,.8)*.42) calc(c*.7) h)',
  'border-right-color': 'var(--site-accent)',
  'outline-color': 'var(--planet-dye-1)',
  'caret-color': 'var(--planet-dye-2)',
  'text-decoration-color': 'var(--planet-dye-3)',
  'column-rule-color': 'var(--planet-dye-4)',
})
  .map(([name, ink]) => `${name}:${ink}!important`)
  .join(';');
let probe: HTMLElement | undefined;
let dot: CanvasRenderingContext2D | null = null;

/** The inks of this page, or of the pages of a set, as the browser works them out for this theme (INKS). */
export function inksOf(set?: string): Inks {
  if (!probe) {
    probe = document.createElement('i');
    probe.className = 'space-ink';
    probe.style.cssText = INKS;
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
