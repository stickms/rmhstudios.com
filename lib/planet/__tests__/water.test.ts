import { describe, expect, it } from 'vitest';
import {
  Beat,
  CATCH_UP,
  CLOSING,
  POINTS,
  STEP,
  Skin,
  aim,
  carry,
  drop,
  ease,
  pack,
  rollSpeed,
  settle,
  spring,
  swing,
  unpack,
  whirl,
  winding,
  within,
} from '../water';
import { ARMS, ARM_FRAGMENT, ARM_VERTEX, DROPS, FRAGMENT, REACH, THREADS, dye } from '../shader';
import { cells } from '../painter';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE } from '@/lib/sidebar-nav';

const FRAME = 1 / 60;

describe('the globe rolling with the page', () => {
  it('goes the way the page goes, one to one when slow, and never so fast that its dots seem to turn back', () => {
    expect(rollSpeed(0)).toBe(0);
    expect(rollSpeed(30)).toBeCloseTo(0.5, 2);
    expect(rollSpeed(-30)).toBeCloseTo(-0.5, 2);
    expect(rollSpeed(8000)).toBeLessThanOrEqual(3.6);
  });
  it('holds a pull and a swipe inside its canvas', () => {
    expect(within(10, 88)).toBeCloseTo(10, 0);
    expect(within(-4000, 88)).toBeGreaterThanOrEqual(-88);
  });
});

describe('the hypersphere in the glass', () => {
  const dot = (a: readonly number[], b: readonly number[]) => a.reduce((sum, n, i) => sum + n * b[i]!, 0);
  it('has its twelve threads as far apart as twelve can be', () => {
    for (const thread of THREADS) {
      expect(dot(thread, thread)).toBeCloseTo(1, 5);
      const nearest = Math.max(...THREADS.filter((other) => other !== thread).map((other) => dot(thread, other)));
      expect(nearest).toBeCloseTo(1 / Math.sqrt(5), 5);
    }
  });
  it('finds the nearest thread by folding, as the shader does, where the list has it', () => {
    const [, a, b] = THREADS[0]!;
    for (let i = 0; i < 400; i++) {
      const z = 1 - (2 * (i + 0.5)) / 400;
      const turn = i * 2.39996;
      const at = [Math.sqrt(1 - z * z) * Math.cos(turn), Math.sqrt(1 - z * z) * Math.sin(turn), z];
      const [x, y, w] = at.map(Math.abs) as [number, number, number];
      expect(Math.max(y * a + w * b, x * b + w * a, x * a + y * b)).toBeCloseTo(
        Math.max(...THREADS.map((thread) => dot(thread, at))),
        5,
      );
    }
  });
  it.each([FRAGMENT, ARM_VERTEX, ARM_FRAGMENT])('goes to visitors without comments', (source) =>
    expect(source).not.toMatch(/\/\/|\/\*/),
  );
});

describe('a drop', () => {
  it('comes to rest where it was sent, so the loop can stop', () => {
    const d = drop();
    aim(d, 200, 100, 20);
    let busy = Infinity;
    let frames = 0;
    for (; busy > 1 && frames < 600; frames++) for (let i = 0; i < 2; i++) busy = spring(d, FRAME / 2, 150, 15);
    expect(frames).toBeLessThan(120);
    expect([d.x, d.y, d.r].map(Math.round)).toEqual([200, 100, 20]);
  });

  it('holds still once put in place', () => {
    const d = drop();
    aim(d, 5, 6, 7);
    settle(d);
    expect(spring(d, FRAME, 150, 15)).toBe(0);
  });

  it("is carried by what it stands on without trailing it: a phone's globe and Safari's toolbar", () => {
    const d = drop();
    aim(d, 195, 700, 36);
    settle(d);
    for (const y of [690, 672, 641, 650]) {
      carry(d, 0, y - d.y);
      aim(d, 195, y, 36);
      expect(spring(d, FRAME, 150, 14)).toBe(0);
      expect(d.y).toBe(y);
    }
  });

  it('stays finite on the longest step the loop takes', () => {
    const d = drop();
    aim(d, 1000, 0, 300);
    for (let i = 0; i < 400; i++) spring(d, 0.033 / 2, 200, 26);
    expect(d.x).toBeCloseTo(1000, 0);
  });
});

describe('time', () => {
  /** Where a drop is after 200 ms, drawn at a frame rate, with the steps the loop takes. */
  function after(rate: number): number {
    const d = drop();
    aim(d, 300, 0, 0);
    const steps = Math.max(2, Math.ceil(1 / rate / STEP));
    for (let i = 0; i < Math.round(0.2 * rate) * steps; i++) spring(d, 1 / rate / steps, 105, 15);
    return d.x;
  }

  it('moves the water as far on a slow screen as on a fast one', () => {
    const usual = after(60);
    expect(usual).toBeGreaterThan(150);
    for (const rate of [10, 20, 30, 120, 240]) expect(Math.abs(after(rate) - usual), `${rate} Hz`).toBeLessThan(9);
  });

  it('eases as far in one long frame as in four short ones', () => {
    const left = (dt: number, times: number) => (1 - ease(dt, 13)) ** times;
    expect(left(1 / 30, 1)).toBeCloseTo(left(1 / 120, 4), 6);
  });

  it('takes the tremble out of times a browser rounds to a whole millisecond', () => {
    const beat = new Beat();
    beat.next(null);
    const long = [16, 17, 17, 16, 17, 17, 16, 17].map((ms) => beat.next(ms / 1000));
    expect(Math.max(...long) - Math.min(...long)).toBeLessThan(0.0003);
  });

  it('knows a fast display at once, a dropped frame for what it is, and forgives a stall', () => {
    const beat = new Beat();
    beat.next(null);
    for (let i = 0; i < 3; i++) beat.next(1 / 120);
    expect(beat.next(1 / 120)).toBeCloseTo(1 / 120, 4);
    expect(beat.next(0.05)).toBe(0.05);
    expect(beat.next(3)).toBe(CATCH_UP);
    expect(beat.late(0.017, true)).toBe(false);
    expect(beat.late(0.034, true)).toBe(true);
  });
});

describe('from one page to the next', () => {
  it('goes on from the same place at the same speed', () => {
    const [a, b] = [drop(), drop()];
    for (const d of [a, b]) aim(d, 200, 90, 20);
    for (let i = 0; i < 9; i++) spring(a, STEP, 105, 15);
    unpack(b, JSON.parse(JSON.stringify(pack(a))));
    for (const d of [a, b]) spring(d, STEP, 105, 15);
    expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeLessThan(0.02);
    expect(b.vx).toBeGreaterThan(100);
  });

  it('leaves a drop alone when what was kept cannot be read', () => {
    const d = drop();
    for (const kept of [undefined, [], [1, 2, 3], [1, 2, 3, 4, 5, NaN]]) unpack(d, kept);
    expect(d).toEqual(drop());
    const skin = new Skin();
    skin.splash(0.5, 400);
    skin.step(STEP);
    const next = new Skin();
    next.unpack(skin.pack());
    expect(next.at(0.5)).toBeCloseTo(skin.at(0.5), 0);
  });
});

describe('the skin', () => {
  it('carries a splash along itself and settles flat', () => {
    const skin = new Skin();
    skin.splash(0.5, 400);
    let far = 0;
    let frames = 0;
    let busy = Infinity;
    for (; busy > 20 && frames < 900; frames++) {
      for (let i = 0; i < 2; i++) busy = skin.step(FRAME / 2);
      far = Math.max(far, Math.abs(skin.at(0.3)));
    }
    expect(far).toBeGreaterThan(0.05);
    expect(frames).toBeLessThan(420);
    expect(Math.max(...skin.height.map(Math.abs))).toBeLessThan(0.5);
  });

  it('swells toward a hand held to it, and stays finite', () => {
    const skin = new Skin();
    for (let i = 0; i < 300; i++) skin.step(0.033 / 2, (s) => 420 * Math.exp(-(((s - 0.5) * 12) ** 2)));
    expect(skin.at(0.5)).toBeGreaterThan(2);
    expect(skin.at(0.5)).toBeLessThan(40);
    expect(skin.height).toHaveLength(POINTS);
  });
});

it('the shader has room for every place, the ones a viewer pins and "More"', () => {
  expect(DROPS).toBeGreaterThanOrEqual(SIDEBAR_NAV.length + SIDEBAR_PINNABLE.length + 1);
  expect(FRAGMENT).toContain(String(DROPS));
});

describe('every display', () => {
  /** A drop sent across the window, pushed off again on the way, as a display of `rate` frames a second shows it. */
  const path = (rate: number) => {
    const d = drop();
    const at: number[] = [];
    aim(d, 300, 120, 23);
    for (let frame = 1; frame <= rate; frame++) {
      const steps = Math.max(1, Math.ceil(1 / rate / STEP - 0.01));
      for (let i = 0; i < steps; i++) spring(d, 1 / rate / steps, 95, 13);
      if (frame % (rate / 12) === 0) at.push(d.x, d.y, d.r);
      if (frame === rate / 4) aim(d, 40, 500, 30);
    }
    return at;
  };
  it.each([120, 144, 240, 360])('shows the same movement at %i frames a second as at 60', (rate) => {
    const sixty = path(60);
    path(rate).forEach((n, i) => expect(n).toBeCloseTo(sixty[i]!, 6));
  });

  it.each([1 / 60, 1 / 120, 1 / 240])(
    'finds out its own rate (%f s a frame) and misses it when it is missed',
    (gap) => {
      const beat = new Beat();
      for (let i = 0; i < 30; i++) beat.next(gap);
      expect(beat.best).toBeCloseTo(gap, 3);
      expect(beat.late(gap, true)).toBe(false);
      expect(beat.late(gap * 2, true)).toBe(true);
      // Once sharpness has been given up for it, 60 a second will do.
      expect(beat.late(1 / 60, false)).toBe(false);
      expect(beat.late(1 / 30, false)).toBe(true);
    },
  );
  it('takes no early frame after a late one for a faster display', () => {
    const beat = new Beat();
    for (let i = 0; i < 40; i++) beat.next(i % 5 === 0 ? 0.029 : i % 5 === 1 ? 0.004 : 1 / 60);
    expect(beat.best).toBeCloseTo(1 / 60, 3);
  });
});

describe('the open planet', () => {
  it('has a thread for every place, in a colour a screen can show', () => {
    expect(ARMS).toBeGreaterThanOrEqual(SIDEBAR_NAV.length);
    const glasses = [
      [1, 0.8, 0.42],
      [0.93, 0.24, 0.4],
      [0.08, 0.62, 0.62],
      [0.18, 0.3, 0.92],
    ] as const;
    const parts = THREADS.flatMap((at) => dye(at, glasses));
    expect(Math.min(...parts)).toBeGreaterThan(0);
    expect(Math.max(...parts)).toBeLessThan(1);
    // At a glass's own corner a thread is nearly that glass: another theme's glasses give other threads.
    const corner = 1 / Math.sqrt(3);
    dye([corner, corner, corner], glasses).forEach((n, i) => expect(Math.abs(n - glasses[0][i]!)).toBeLessThan(0.1));
    expect(
      dye(
        [0, 0.5, 0.8],
        [
          [0, 1, 0],
          [0, 1, 0],
          [0, 1, 0],
          [0, 1, 0],
        ],
      )[1],
    ).toBeCloseTo(1, 9);
  });
  it('winds in on its way home and spins down: whole at first, gone at the end, and never the other way', () => {
    expect(winding(0)).toBe(1);
    expect(winding(CLOSING)).toBe(0);
    expect(winding(9)).toBe(0);
    let [ring, angle, fastest, last] = [1, 0, 0, 0];
    for (let t = FRAME; t <= CLOSING; t += FRAME) {
      expect(winding(t)).toBeLessThan(ring);
      last = (whirl(t) - angle) / FRAME;
      expect(last).toBeGreaterThan(0);
      fastest = Math.max(fastest, last);
      [ring, angle] = [winding(t), whirl(t)];
    }
    // It is pushed off, not thrown: no speed at all in the first instant. By the time it is home it has run down.
    expect(whirl(0.001) / 0.001).toBeLessThan(1);
    expect(last).toBeLessThan(fastest * 0.5);
    expect(angle).toBeGreaterThan(1.5);
  });
  it('turns a drop and its speed about the planet, as far from it as before', () => {
    const d = { ...drop(), x: 10, y: 0, vx: 0, vy: 5 };
    swing(d, { x: 4, y: 0 }, Math.cos(Math.PI / 2), Math.sin(Math.PI / 2));
    expect([d.x, d.y, d.vx, d.vy].map((n) => Math.round(n * 1e6) / 1e6 + 0)).toEqual([4, 6, -5, 0]);
  });
  it('draws every cell its balls and their light reach, and leaves the empty rest', () => {
    const size = { width: 1440, height: 900 };
    const balls = [
      { x: 720, y: 414, r: 243 },
      { x: 1190, y: 400, r: 27 },
    ];
    const grid = new Float32Array(200_000);
    const n = cells(grid, size, balls);
    const drawn = new Set<string>();
    for (let i = 0; i < n; i += 12) {
      const x = Math.round((((grid[i]! + 1) / 2) * size.width) / 40);
      const y = Math.round((((1 - grid[i + 1]!) / 2) * size.height) / 40);
      drawn.add(`${x} ${y}`);
    }
    for (let x = 1; x < size.width; x += 7) {
      for (let y = 1; y < size.height; y += 7) {
        if (balls.some((b) => Math.hypot(x - b.x, y - b.y) < b.r + REACH)) {
          expect(drawn.has(`${Math.floor(x / 40)} ${Math.floor(y / 40)}`)).toBe(true);
        }
      }
    }
    expect(drawn.size / (36 * 23)).toBeLessThan(0.45);
  });
  it('draws the whole canvas where there are more cells than room', () =>
    expect(cells(new Float32Array(12), { width: 9000, height: 9000 }, [])).toBe(0));
});
