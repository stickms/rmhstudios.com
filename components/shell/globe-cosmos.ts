/**
 * THE GLOBE'S SUPERNOVA AND BLACK HOLE (owner, 2026-12-14: "make opening the liquid globe a supernova similar to the
 * explore page and closing it a black hole"). Explore's sky opens with a supernova and closes into a black hole
 * (components/explore/nebula/engine.ts); the navigator now does the same, at its own scale.
 *
 *   OPENING  the docked planet GATHERS (it draws in on itself) as it starts for the middle of the screen, then BLOWS:
 *            a flash of pastel light far wider than the globe, two shock rings, and pastel debris thrown out from the
 *            core and slowing as it cools, while the planet is reborn from the blast past its size and settles.
 *   CLOSING  a black hole opens at the dock, where the globe lives (the stem on a desktop, the bottom on a phone), and
 *            the open planet is pulled home into it, stretched along the line and thinned across it, and is gone at
 *            the horizon; the hole closes on a point and the planet grows back out of it. Nothing is held: the globe
 *            closes at once and the page takes input again on the first frame (globeBlackHole).
 *
 * The supernova is drawn INSIDE the globe button, so it rides the button's own open move and scale; the hole is drawn
 * beside the ball on its resting box, so it stays at the dock while the ball falls to it. Both are ball-relative
 * (percentages of the docked ball), so the same figures serve the 64px phone ball and the 124px desktop one. Web
 * Animations on transform, the individual `scale`/`rotate` properties and opacity only: compositor work, no layout.
 * The parts are made for the move and removed after it.
 *
 * References (docs/design-sources.md, SR1/SR2, ideas only): the explore nebula's own supernova and black hole (the
 * gather, the blast and the shock front; the accretion ring and the horizon), Interstellar's Gargantua as the shape of
 * an accretion disc seen near edge-on, and the soft, glowing pastel debris of Active Theory's particle reveals.
 *
 * COST: about 30 small elements for 1.4s on open and 20 for 0.9s on close, transforms and opacity only; nothing at
 * rest. Under the Globe motion setting Still there is neither: the globe opens and closes as it always did.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { mulberry32 } from '@/lib/core/rng';

const PASTELS = ['--pastel-lilac', '--pastel-rose', '--pastel-peach', '--pastel-sky', '--pastel-mint', '--pastel-cream'];
const OUT = 'cubic-bezier(0.1, 0.7, 0.2, 1)';
const IN = 'cubic-bezier(0.55, 0, 0.9, 0.4)';

const canRun = () =>
  typeof document !== 'undefined' && typeof Element.prototype.animate === 'function' && !motionStill();

function part(parent: HTMLElement, cls: string, style?: Partial<CSSStyleDeclaration>): HTMLElement {
  const el = document.createElement('span');
  el.className = cls;
  if (style) Object.assign(el.style, style);
  parent.append(el);
  return el;
}

function stage(ball: HTMLElement, kind: 'nova' | 'hole'): HTMLElement {
  ball.querySelectorAll('.globe-cosmos').forEach((el) => el.remove());
  const el = document.createElement('span');
  el.className = `globe-cosmos globe-cosmos--${kind}`;
  el.setAttribute('aria-hidden', 'true');
  ball.append(el);
  return el;
}

/** The planet itself: the drawn body and the first paint under it. */
const planet = (ball: HTMLElement) =>
  Array.from(ball.querySelectorAll<HTMLElement>(':scope > canvas, :scope > .globe-nav__first'));

/** The opening: gather, then the blast. */
export function globeSupernova(ball: HTMLElement): void {
  if (!canRun()) return;
  const sky = stage(ball, 'nova');
  const rand = mulberry32((Date.now() & 0xffff) + 7);
  const anims: Animation[] = [];

  const flash = part(sky, 'globe-cosmos__flash');
  anims.push(
    flash.animate(
      [
        { opacity: 0, transform: 'scale(0.15)' },
        { opacity: 1, transform: 'scale(0.75)', offset: 0.22 },
        { opacity: 0, transform: 'scale(1.25)' },
      ],
      { duration: 1000, delay: 140, easing: OUT, fill: 'both' },
    ),
  );
  [
    { cls: 'globe-cosmos__shock', to: 3.3, delay: 190, duration: 900 },
    { cls: 'globe-cosmos__shock globe-cosmos__shock--2', to: 2.5, delay: 300, duration: 1000 },
  ].forEach((s) => {
    const ring = part(sky, s.cls);
    anims.push(
      ring.animate(
        [
          { opacity: 0, transform: 'scale(0.7)' },
          { opacity: 0.95, transform: 'scale(1)', offset: 0.12 },
          { opacity: 0, transform: `scale(${s.to})` },
        ],
        { duration: s.duration, delay: s.delay, easing: OUT, fill: 'both' },
      ),
    );
  });
  for (let i = 0; i < 28; i++) {
    const a = rand() * Math.PI * 2;
    const reach = 90 + rand() * 150; // percent of the ball's diameter
    const size = 2.2 + rand() * 3;
    const bit = part(sky, 'globe-cosmos__bit', {
      width: `${size}%`,
      height: `${size}%`,
      background: `var(${PASTELS[i % PASTELS.length]})`,
    });
    const x = Math.cos(a) * reach;
    const y = Math.sin(a) * reach;
    anims.push(
      bit.animate(
        [
          { opacity: 0, transform: 'translate(-50%, -50%) scale(1)' },
          { opacity: 1, transform: `translate(calc(-50% + ${x * 0.18}cqi), calc(-50% + ${y * 0.18}cqi)) scale(1)`, offset: 0.1 },
          { opacity: 0, transform: `translate(calc(-50% + ${x}cqi), calc(-50% + ${y}cqi)) scale(0.35)` },
        ],
        { duration: 900 + rand() * 600, delay: 170 + rand() * 120, easing: OUT, fill: 'both' },
      ),
    );
  }
  // The planet gathers, then is thrown out of the blast past its size and settles.
  for (const body of planet(ball)) {
    anims.push(
      body.animate(
        [
          { scale: '1', opacity: 1 },
          { scale: '0.58', opacity: 0.85, offset: 0.2 },
          { scale: '1.07', opacity: 1, offset: 0.62 },
          { scale: '1', opacity: 1 },
        ],
        { duration: 820, easing: 'ease-in-out' },
      ),
    );
  }
  void Promise.allSettled(anims.map((a) => a.finished)).then(() => sky.remove());
}

/** How long the globe takes to fall home on a close: it accelerates into the hole, so it is a little longer than the
 *  open move and eased in. */
const FALL_MS = 520;
/** The hole's whole life at the dock, from opening to closing on a point. */
const HOLE_LIFE_MS = 860;

/**
 * The closing (owner, 2026-12-15: "start the black hole where the globe resides, sidebar on desktop, bottom on mobile,
 * so the globe gets attracted there as it's stretched; the animation should allow input on the rest of the site
 * faster"). The hole opens AT THE DOCK, where the globe lives, and the open planet is pulled home into it: it falls
 * along the line to the dock with an accelerating ease, stretched along that line and thinned across it (the tidal
 * pull), and is gone at the horizon; the hole then closes on a point and the planet grows back out of it.
 *
 * Nothing is held: the caller closes the globe at once (the veil, the pins and the page's input are back on the first
 * frame), and everything here is decoration riding the ordinary close move, which this only re-times. Must be called
 * BEFORE the globe is closed, while the ball still stands open (it reads the line home from the ball's transform).
 * Returns a cancel (an opening while it plays stops it), and calls `settled` when it has finished; null under Still,
 * where the globe simply closes.
 */
export function globeBlackHole(ball: HTMLElement, root: HTMLElement, settled: () => void): (() => void) | null {
  if (!canRun()) return null;
  // The line home: the open ball's translate is its offset from the dock (it scales about its own centre).
  const m = new DOMMatrixReadOnly(getComputedStyle(ball).transform === 'none' ? undefined : getComputedStyle(ball).transform);
  const dx = -m.e;
  const dy = -m.f;
  const angle = Math.hypot(dx, dy) > 1 ? (Math.atan2(dy, dx) * 180) / Math.PI : 90;
  const along = (sx: number, sy: number) => `rotate(${angle}deg) scale(${sx}, ${sy}) rotate(${-angle}deg)`;

  // The hole stands where the ball rests: a sibling of the ball in the dock, on the ball's untransformed box.
  ball.parentElement?.querySelectorAll(':scope > .globe-cosmos').forEach((el) => el.remove());
  ball.querySelectorAll('.globe-cosmos').forEach((el) => el.remove());
  const sky = document.createElement('span');
  sky.className = 'globe-cosmos globe-cosmos--hole';
  sky.setAttribute('aria-hidden', 'true');
  Object.assign(sky.style, {
    inset: 'auto',
    left: `${ball.offsetLeft}px`,
    top: `${ball.offsetTop}px`,
    width: `${ball.offsetWidth}px`,
    height: `${ball.offsetHeight}px`,
  });
  ball.after(sky);

  const rand = mulberry32((Date.now() & 0xffff) + 11);
  const anims: Animation[] = [];
  const life = (extra: KeyframeAnimationOptions = {}): KeyframeAnimationOptions => ({
    duration: HOLE_LIFE_MS,
    fill: 'both',
    ...extra,
  });

  // The hole opens as the planet leaves the middle, is widest as it arrives, and closes on a point after.
  const disc = part(sky, 'globe-cosmos__disc');
  anims.push(
    disc.animate(
      [
        { opacity: 0, rotate: '0deg', scale: '0.2' },
        { opacity: 1, rotate: '260deg', scale: '1.2', offset: 0.34 },
        { opacity: 1, rotate: '560deg', scale: '1', offset: 0.62 },
        { opacity: 0, rotate: '760deg', scale: '0.04' },
      ],
      life({ easing: 'linear' }),
    ),
  );
  const core = part(sky, 'globe-cosmos__core');
  anims.push(
    core.animate(
      [{ scale: '0' }, { scale: '0.95', offset: 0.3 }, { scale: '0.9', offset: 0.64 }, { scale: '0' }],
      life({ easing: 'ease-in-out' }),
    ),
  );
  // Light streaming in round the dock: pastel motes falling down a spiral to the core.
  for (let i = 0; i < 18; i++) {
    const a = rand() * Math.PI * 2;
    const r = 90 + rand() * 90;
    const turn = 1.4 + rand() * 0.8;
    const at = (k: number) => {
      const ang = a + turn * k;
      const rr = r * (1 - k);
      return `translate(calc(-50% + ${Math.cos(ang) * rr}cqi), calc(-50% + ${Math.sin(ang) * rr}cqi))`;
    };
    const mote = part(sky, 'globe-cosmos__bit', {
      width: `${3 + rand() * 3}%`,
      height: `${3 + rand() * 3}%`,
      background: `var(${PASTELS[i % PASTELS.length]})`,
    });
    anims.push(
      mote.animate(
        [
          { opacity: 0, transform: `${at(0)} scale(1)` },
          { opacity: 1, transform: `${at(0.35)} scale(1)`, offset: 0.3 },
          { opacity: 1, transform: `${at(0.8)} scale(0.7)`, offset: 0.8 },
          { opacity: 0, transform: `${at(1)} scale(0.2)` },
        ],
        { duration: FALL_MS * (0.8 + rand() * 0.3), delay: rand() * 120, easing: IN, fill: 'both' },
      ),
    );
  }

  // The fall: the ordinary close move, re-timed to accelerate into the hole. The pins ride the same variables.
  root.style.setProperty('--globe-dur', `${FALL_MS}ms`);
  root.style.setProperty('--globe-ease', IN);
  const restore = window.setTimeout(() => {
    root.style.removeProperty('--globe-dur');
    root.style.removeProperty('--globe-ease');
  }, FALL_MS + 60);

  // The planet stretched along the line home and thinned across it, then gone at the horizon.
  const bodies = planet(ball);
  const falls = bodies.map((body) =>
    body.animate(
      [
        { transform: along(1, 1), opacity: 1 },
        { transform: along(1.22, 0.86), opacity: 1, offset: 0.45 },
        { transform: along(1.9, 0.42), opacity: 1, offset: 0.82 },
        { transform: along(0.4, 0.04), opacity: 0 },
      ],
      { duration: FALL_MS, easing: IN, fill: 'both' },
    ),
  );
  const pins = root.querySelector<HTMLElement>('.globe-nav__pins');
  const pinFall = pins?.animate(
    [
      { scale: '1', opacity: 1 },
      { scale: '0', opacity: 0 },
    ],
    { duration: FALL_MS * 0.7, easing: IN, fill: 'both' },
  );

  let over = false;
  const timers: number[] = [restore];
  const cleanup = () => {
    over = true;
    timers.forEach((t) => window.clearTimeout(t));
    root.style.removeProperty('--globe-dur');
    root.style.removeProperty('--globe-ease');
    anims.forEach((a) => a.cancel());
    pinFall?.cancel();
    sky.remove();
  };
  // Out of the point again: once the hole has closed on it, the planet grows back on the dock.
  timers.push(
    window.setTimeout(() => {
      if (over) return;
      falls.forEach((f) => f.cancel());
      pinFall?.cancel();
      for (const body of bodies) {
        body.animate(
          [
            { scale: '0.02', rotate: '-120deg', opacity: 0 },
            { scale: '1.08', rotate: '0deg', opacity: 1, offset: 0.7 },
            { scale: '1', rotate: '0deg', opacity: 1 },
          ],
          { duration: 460, easing: OUT },
        );
      }
    }, HOLE_LIFE_MS * 0.8),
  );
  timers.push(
    window.setTimeout(() => {
      if (over) return;
      cleanup();
      settled();
    }, HOLE_LIFE_MS + 40),
  );

  return () => {
    if (over) return;
    falls.forEach((f) => f.cancel());
    cleanup();
  };
}
