/**
 * The still gradient follows the pointer too: where the live field is not running (before it loads, no WebGL2, a
 * low-end device) the CSS gradient on `.rc-shift` carries a radial layer centred on the pointer (styles/motion.css),
 * driven by three custom properties on `.rmhc-root`: `--rc-px`, `--rc-py` (viewport px) and `--rc-pa` (strength 0..1).
 * The controller's one passive pointermove listener hands positions here; the easing runs on gsap.ticker only while
 * something is moving and writes the three properties on that one element. Three-free. No layout reads.
 */
import { gsap } from '../tape/gsap';
import { HOLD, easeTo, reachPx } from './pointer';

let root: HTMLElement | null = null;
let ticking = false;
let tx = -1;
let ty = -1;
let at = 0;
let gone = false;
let x = 0;
let y = 0;
let pa = 0;
let last = 0;

function host(): HTMLElement | null {
  if (root && root.isConnected) return root;
  root = document.querySelector<HTMLElement>('.rmhc-root');
  return root;
}

function tick() {
  const el = host();
  const now = performance.now();
  const dt = last ? Math.min(0.1, (now - last) / 1000) : 1 / 60;
  last = now;
  const want = !gone && tx >= 0 && now - at < HOLD;
  if (want && pa < 0.02) {
    x = tx;
    y = ty;
  } else if (want) {
    x = easeTo(x, tx, dt, 0.1);
    y = easeTo(y, ty, dt, 0.1);
  }
  pa = easeTo(pa, want ? 1 : 0, dt, want ? 0.25 : 0.6);
  const done = !want && pa < 0.004;
  if (done) pa = 0;
  if (el) {
    el.style.setProperty('--rc-px', `${x.toFixed(1)}px`);
    el.style.setProperty('--rc-py', `${y.toFixed(1)}px`);
    el.style.setProperty('--rc-pa', pa.toFixed(3));
    el.style.setProperty('--rc-pr', `${Math.round(reachPx(window.innerWidth))}px`);
  }
  if (done) stop();
}

function stop() {
  if (!ticking) return;
  ticking = false;
  last = 0;
  gsap.ticker.remove(tick);
}

/** The pointer moved to (px, py) in viewport px. */
export function stillMove(px: number, py: number): void {
  tx = px;
  ty = py;
  at = performance.now();
  gone = false;
  if (!ticking) {
    ticking = true;
    gsap.ticker.add(tick);
  }
}

/** The pointer left the window: the influence eases back to nothing. */
export function stillLeave(): void {
  gone = true;
}

/** Stops easing and clears the properties (the live field took over, or the controller stopped). */
export function stillOff(): void {
  stop();
  pa = 0;
  const el = root;
  if (el) for (const n of ['--rc-px', '--rc-py', '--rc-pa', '--rc-pr']) el.style.removeProperty(n);
}
