/**
 * THE GLOBE'S SUPERNOVA AND BLACK HOLE (owner, 2026-12-14: "make opening the liquid globe a supernova similar to the
 * explore page and closing it a black hole"). Explore's sky opens with a supernova and closes into a black hole
 * (components/explore/nebula/engine.ts); the navigator now does the same, at its own scale.
 *
 *   OPENING  the docked planet GATHERS (it draws in on itself) as it starts for the middle of the screen, then BLOWS:
 *            a flash of pastel light far wider than the globe, two shock rings, and pastel debris thrown out from the
 *            core and slowing as it cools, while the planet is reborn from the blast past its size and settles.
 *   CLOSING  the open planet falls into a black hole: an accretion ring of pastel light spins up round a black core,
 *            the planet and its pins spiral in and shrink to nothing, light streams inward, and the hole closes on a
 *            point. Only then does the globe go home, where it grows back out of that point on the dock. The close is
 *            held for the hole (HOLE_MS); a navigation from a pin happens underneath it.
 *
 * Everything is drawn INSIDE the globe button, so it rides the button's own open move and scale; it is ball-relative
 * (percentages of the docked ball), so the same figures serve the 64px phone ball and the 124px desktop one. Web
 * Animations on transform, the individual `scale`/`rotate` properties and opacity only: compositor work, no layout.
 * The parts are made for the move and removed after it.
 *
 * References (docs/design-sources.md, SR1/SR2, ideas only): the explore nebula's own supernova and black hole (the
 * gather, the blast and the shock front; the accretion ring and the horizon), Interstellar's Gargantua as the shape of
 * an accretion disc seen near edge-on, and the soft, glowing pastel debris of Active Theory's particle reveals.
 *
 * COST: about 30 small elements for 1.4s on open and 26 for 0.9s on close, transforms and opacity only; nothing at
 * rest. Under the Globe motion setting Still there is neither: the globe opens and closes as it always did.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { mulberry32 } from '@/lib/core/rng';

/** How long the close is held while the hole swallows the planet. */
export const HOLE_MS = 540;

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

/**
 * The closing. Plays the hole and calls `done` when the planet is gone (the caller closes the globe then), and grows
 * the planet back out of a point as it goes home. Returns a cancel (an opening while the hole plays stops it at once),
 * or null when it does not run (the caller closes straight away).
 */
export function globeBlackHole(ball: HTMLElement, root: HTMLElement, done: () => void): (() => void) | null {
  if (!canRun()) return null;
  const sky = stage(ball, 'hole');
  const rand = mulberry32((Date.now() & 0xffff) + 11);
  const anims: Animation[] = [];
  const opts = (extra: KeyframeAnimationOptions = {}): KeyframeAnimationOptions => ({
    duration: HOLE_MS,
    fill: 'both',
    ...extra,
  });

  const disc = part(sky, 'globe-cosmos__disc');
  anims.push(
    disc.animate(
      [
        { opacity: 0, rotate: '0deg', scale: '0.5' },
        { opacity: 1, rotate: '220deg', scale: '1.12', offset: 0.4 },
        { opacity: 1, rotate: '520deg', scale: '0.7', offset: 0.78 },
        { opacity: 0, rotate: '720deg', scale: '0.04' },
      ],
      opts({ easing: 'linear' }),
    ),
  );
  const core = part(sky, 'globe-cosmos__core');
  anims.push(
    core.animate(
      [
        { scale: '0' },
        { scale: '0.92', offset: 0.5 },
        { scale: '0.8', offset: 0.8 },
        { scale: '0' },
      ],
      opts({ easing: 'ease-in-out' }),
    ),
  );
  // Light streaming in: pastel motes falling from far out down a spiral to the core.
  for (let i = 0; i < 22; i++) {
    const a = rand() * Math.PI * 2;
    const r = 110 + rand() * 110;
    const turn = 1.4 + rand() * 0.8;
    const at = (k: number) => {
      const ang = a + turn * k;
      const rr = r * (1 - k);
      return `translate(calc(-50% + ${Math.cos(ang) * rr}cqi), calc(-50% + ${Math.sin(ang) * rr}cqi))`;
    };
    const mote = part(sky, 'globe-cosmos__bit', {
      width: `${2 + rand() * 2.2}%`,
      height: `${2 + rand() * 2.2}%`,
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
        opts({ duration: HOLE_MS * (0.75 + rand() * 0.25), delay: rand() * 80, easing: IN }),
      ),
    );
  }
  // The planet falls in, turning faster as it goes; the pins and the bar go with it.
  const bodies = planet(ball);
  const falls = bodies.map((body) =>
    body.animate(
      [
        { scale: '1', rotate: '0deg', opacity: 1 },
        { scale: '0.62', rotate: '40deg', opacity: 1, offset: 0.4 },
        { scale: '0.02', rotate: '200deg', opacity: 0 },
      ],
      opts({ duration: HOLE_MS * 0.82, easing: IN }),
    ),
  );
  const pins = root.querySelector<HTMLElement>('.globe-nav__pins');
  const pinFall = pins?.animate(
    [
      { scale: '1', rotate: '0deg', opacity: 1 },
      { scale: '0', rotate: '130deg', opacity: 0 },
    ],
    opts({ duration: HOLE_MS * 0.7, easing: IN }),
  );
  const bar = root.querySelector<HTMLElement>('.globe-nav__bar');
  const barFade = bar?.animate([{ opacity: 1 }, { opacity: 0 }], opts({ duration: 200, easing: 'ease-out' }));

  let over = false;
  const cleanup = () => {
    sky.remove();
    pinFall?.cancel();
    barFade?.cancel();
  };
  const timer = window.setTimeout(() => {
    if (over) return;
    over = true;
    done();
    // Home again: the planet grows back out of the point as it lands on the dock.
    falls.forEach((f) => f.cancel());
    for (const body of bodies) {
      body.animate(
        [
          { scale: '0.02', rotate: '-120deg', opacity: 0 },
          { scale: '1.08', rotate: '0deg', opacity: 1, offset: 0.7 },
          { scale: '1', rotate: '0deg', opacity: 1 },
        ],
        { duration: 520, easing: OUT },
      );
    }
    window.setTimeout(cleanup, 120);
  }, HOLE_MS);

  return () => {
    if (over) return;
    over = true;
    window.clearTimeout(timer);
    anims.forEach((a) => a.cancel());
    falls.forEach((f) => f.cancel());
    cleanup();
  };
}
