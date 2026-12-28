/**
 * The coin wheel's hand and its spin (CoinWheel.tsx). One frame loop draws the wheel while it is moving and stops when it
 * is at rest. It writes one canvas, and the text of the prize under the pointer when that changes.
 *
 * A flick, or `spin()`, draws the wheel back and lets it go. It keeps its speed until the server says what it won, then
 * brakes to a stop there.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { hapticsEnabled, vibrate } from '@/lib/shared/platform';
import { prizeAt, restAngle, SPOKES, stopAngle, stopAt, stopSpeed, type Prize, type Stop } from './wheel-motion';
import type { WheelPrint } from './wheel-print';

export interface WheelHost {
  /** The box a hand turns. */
  dial: HTMLElement;
  disc: HTMLElement;
  /** Print the wheel for its turn: asked for each time it starts to move, so it is in the page's current colours. */
  print: () => WheelPrint | null;
  prizes: readonly Prize[];
  angle: number;
  /** Which spoke of a prize to stop on. */
  seed: string;
  canSpin: () => boolean;
  /** Take the spin: the index the server landed on. */
  take: () => Promise<number>;
  /** The prize under the pointer changed; null when the wheel is too fast to read. */
  onPass: (prize: number | null) => void;
  onRest: (prize: number) => void;
  onFail: (error: unknown) => void;
}

export interface WheelSpin {
  spin: () => void;
  dispose: () => void;
}

const SPIN = 880;
/** Slower than this a flick only turns the wheel. */
const FLICK = 300;
const TOP = 1300;
/** The wheel is read out below this speed, in degrees a second. */
const LEGIBLE = 260;
const DRAW_BACK_S = 0.22;
const DRAW_BACK = 11;
const LET_GO_S = 0.3;

type Mode = 'rest' | 'hold' | 'coast' | 'draw' | 'run' | 'stop';

export function createWheel(host: WheelHost): WheelSpin {
  let mode: Mode = 'rest';
  let angle = host.angle;
  let speed = 0;
  let raf = 0;
  let last = 0;
  let clock = 0;
  let base = 0;
  let stop: Stop | null = null;
  let won: number | null = null;
  let passed: number | null = -1;
  let flap = 0;
  let notch = 0;
  let gone = false;
  let print: WheelPrint | null = null;

  const paint = () => {
    print?.draw(angle, Math.min(1, Math.max(0, (Math.abs(speed) - 320) / 420)), flap);
    const under = Math.abs(speed) > LEGIBLE ? null : prizeAt(host.prizes, angle);
    if (under !== passed) {
      passed = under;
      host.onPass(under);
    }
  };

  /** At rest the page's own drawing takes over, turned to where the picture stopped. */
  const settle = () => {
    host.disc.style.transform = `rotate(${angle.toFixed(3)}deg)`;
    host.dial.removeAttribute('data-moving');
  };

  const arrive = (prize: number) => {
    settle();
    if (hapticsEnabled()) vibrate(12);
    host.onRest(prize);
  };

  const wake = () => {
    if (raf || gone) return;
    last = performance.now();
    if (!host.dial.hasAttribute('data-moving')) {
      print = host.print();
      print?.draw(angle, 0, flap);
      host.dial.setAttribute('data-moving', '');
    }
    raf = requestAnimationFrame(frame);
  };

  function frame(now: number) {
    raf = 0;
    const dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
    last = now;
    clock += dt;
    const was = angle;
    if (mode === 'coast') {
      speed *= Math.exp(-2.4 * dt);
      angle += speed * dt;
    } else if (mode === 'draw') {
      const k = Math.min(1, clock / DRAW_BACK_S);
      angle = base - DRAW_BACK * (1 - (1 - k) ** 2);
      if (k === 1) {
        mode = 'run';
        clock = 0;
        speed = 0;
      }
    } else if (mode === 'run') {
      const way = Math.sign(speed) || 1;
      if (Math.abs(speed) < SPIN) speed = way * Math.min(SPIN, Math.abs(speed) + (SPIN / LET_GO_S) * dt);
      angle += speed * dt;
      if (won !== null && Math.abs(speed) >= SPIN) {
        stop = stopAt(angle, speed, restAngle(host.prizes[won]!, host.seed));
        mode = 'stop';
        clock = 0;
      }
    } else if (mode === 'stop' && stop) {
      angle = stopAngle(stop, clock);
      speed = stopSpeed(stop, clock);
    }

    // The pointer is a flap that each spoke knocks aside as it passes, and a spring that brings it back.
    const at = Math.floor((angle / 360) * SPOKES);
    if (at !== notch) {
      flap = -Math.sign(speed || angle - was || 1) * Math.min(26, 9 + Math.abs(speed) * 0.05);
      notch = at;
    } else flap *= Math.exp(-16 * dt);

    const ended = mode === 'stop' && !!stop && clock >= stop.seconds;
    if (ended) speed = 0;
    const idle = ended || ((mode === 'coast' || mode === 'hold') && Math.abs(speed) < 3);
    if (idle && Math.abs(flap) < 0.2) flap = 0;
    paint();
    if (idle && flap === 0) {
      if (ended) {
        mode = 'rest';
        arrive(won!);
      } else if (mode === 'coast') {
        mode = 'rest';
        speed = 0;
        settle();
      }
      return;
    }
    raf = requestAnimationFrame(frame);
  }

  /** Ask for the prize. The wheel is already turning when the answer comes. */
  const take = () => {
    won = null;
    host.take().then(
      (prize) => {
        if (gone) return;
        won = prize;
        if (!motionStill()) return;
        angle = restAngle(host.prizes[prize]!, host.seed);
        paint();
        arrive(prize);
      },
      (error: unknown) => {
        if (gone) return;
        mode = 'coast';
        wake();
        host.onFail(error);
      },
    );
  };
  const free = () => (mode === 'rest' || mode === 'coast' || mode === 'hold') && host.canSpin();
  const spin = () => {
    if (!free()) return;
    take();
    if (motionStill()) return;
    mode = 'draw';
    clock = 0;
    base = angle;
    speed = 0;
    wake();
  };

  // The hand: the wheel follows it, and the last tenth of a second sets the speed it leaves at.
  let hand: number | null = null;
  let trail: { t: number; a: number }[] = [];
  const angleOf = (e: PointerEvent) => {
    const box = host.dial.getBoundingClientRect();
    return (Math.atan2(e.clientY - box.top - box.height / 2, e.clientX - box.left - box.width / 2) * 180) / Math.PI;
  };
  const down = (e: PointerEvent) => {
    if (e.button !== 0 || (mode !== 'rest' && mode !== 'coast') || motionStill() || !host.canSpin()) return;
    if ((e.target as Element).closest('button')) return;
    host.dial.setPointerCapture(e.pointerId);
    hand = angleOf(e);
    trail = [{ t: e.timeStamp, a: angle }];
    mode = 'hold';
    speed = 0;
    wake();
  };
  const move = (e: PointerEvent) => {
    if (hand === null) return;
    const a = angleOf(e);
    let by = a - hand;
    if (by > 180) by -= 360;
    if (by < -180) by += 360;
    hand = a;
    angle += by;
    trail.push({ t: e.timeStamp, a: angle });
    while (trail.length > 2 && e.timeStamp - trail[0]!.t > 100) trail.shift();
    wake();
  };
  const up = (e: PointerEvent) => {
    if (hand === null) return;
    hand = null;
    const first = trail[0]!;
    const since = (e.timeStamp - first.t) / 1000;
    speed = since > 0.008 ? Math.max(-TOP, Math.min(TOP, (angle - first.a) / since)) : 0;
    if (Math.abs(speed) >= FLICK && host.canSpin() && e.type === 'pointerup') {
      take();
      mode = 'run';
      clock = 0;
    } else mode = 'coast';
    wake();
  };

  host.dial.addEventListener('pointerdown', down);
  host.dial.addEventListener('pointermove', move);
  host.dial.addEventListener('pointerup', up);
  host.dial.addEventListener('pointercancel', up);
  host.disc.style.transform = `rotate(${angle.toFixed(3)}deg)`;

  return {
    spin,
    dispose: () => {
      gone = true;
      cancelAnimationFrame(raf);
      raf = 0;
      host.dial.removeAttribute('data-moving');
      host.dial.removeEventListener('pointerdown', down);
      host.dial.removeEventListener('pointermove', move);
      host.dial.removeEventListener('pointerup', up);
      host.dial.removeEventListener('pointercancel', up);
    },
  };
}
