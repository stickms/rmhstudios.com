/** What the light's thread works out by itself: where everything is (../globe/light.ts), its colours, and how much it draws. */
import { describe, expect, it } from 'vitest';
import { fromWheel, toWheel, together } from '../globe/colour';
import { Life } from '../globe/light';
import { Pace } from '../globe/pace';
import { COLOURS, INKS, SIZE, type Pose } from '../globe/pose';

const pose = (value: number): Pose => new Float32Array(SIZE).fill(value);
const inks = (...rgb: number[]): Float32Array<ArrayBuffer> =>
  Float32Array.from({ length: COLOURS }, (_, i) => rgb[i % 3]!);

describe('a movement', () => {
  it('reaches its end when no frame at all came while it was under way', () => {
    const life = new Life();
    life.go(pose(1), 0, 0);
    life.go(pose(2), 1000, 560);
    life.step(9000, 0.016);
    expect([...new Set(life.now)]).toEqual([2]);
  });

  it('goes on from where it is when it is sent back, and leaves alone what is on its way already', () => {
    const life = new Life();
    life.go(pose(0), 0, 0);
    life.go(pose(1), 1000, 400);
    life.step(1100, 0.016);
    const half = life.now[0]!;
    expect(half).toBeGreaterThan(0.2);
    life.go(pose(1), 1100, 400);
    life.step(1400, 0.016);
    expect(life.now[0]).toBe(1);
    life.go(pose(0), 1400, 400);
    life.step(1401, 0.016);
    expect(life.now[0]).toBeGreaterThan(0.9);
    life.step(5000, 0.016);
    expect(life.now[0]).toBe(0);
  });

  it('has set off when the ball did, once that is known', () => {
    const life = new Life();
    life.go(pose(0), 0, 0);
    life.go(pose(1), 1100, 400);
    life.step(1050, 0.016);
    expect(life.now[0]).toBe(0);
    life.go(pose(1), 1000, 400, 1100);
    life.step(1050, 0.016);
    expect(life.now[0]).toBeGreaterThan(0.05);
    life.step(1400, 0.016);
    expect(life.now[0]).toBe(1);
  });
});

describe('the colours', () => {
  it('come back from the wheel as they went on it', () => {
    const rgb = Float32Array.from([0.1, 0.5, 0.9, 1, 0, 0, 0.2, 0.2, 0.2, 1, 1, 1]);
    const back = new Float32Array(rgb.length);
    fromWheel(toWheel(rgb), back);
    back.forEach((v, i) => expect(v).toBeCloseTo(rgb[i]!, 3));
  });

  it('go from green to plum round the wheel and not through grey, all on one side', () => {
    const [green, plum] = [toWheel([0.1, 0.8, 0.4, 0.2, 0.8, 0.2]), toWheel([0.6, 0.2, 0.7, 0.7, 0.2, 0.5])];
    together(green, plum, 0);
    expect(Math.sign(plum[2]! - green[2]!)).toBe(Math.sign(plum[5]! - green[5]!));

    const life = new Life();
    life.colours(inks(0.1, 0.8, 0.4), false);
    life.colours(inks(0.6, 0.2, 0.7), true);
    const strong = () => {
      const [r, g, b] = life.ink.subarray(INKS.indexOf('light') * 3);
      return Math.max(r!, g!, b!) - Math.min(r!, g!, b!);
    };
    let least = 1;
    for (let i = 0; i < 200; i++) {
      life.step(i * 16, 0.016);
      least = Math.min(least, strong());
    }
    expect(least).toBeGreaterThan(0.35);
    // And they end where they were sent, to the last digit.
    expect([...life.ink]).toEqual([...inks(0.6, 0.2, 0.7)]);
  });
});

describe('how much is drawn', () => {
  /** A screen that comes round every `beat` ms, or as late as a drawn frame keeps it. */
  type How = { beat?: number; cost?: (pace: Pace) => number; other?: boolean };
  function run(pace: Pace, seconds: number, { beat = 16.7, cost = () => 1, other = false }: How = {}): number {
    let drawn = 0;
    let drew = false;
    let gap: number;
    for (let at = 0; at < seconds * 1000; at += gap) {
      gap = drew ? Math.ceil(cost(pace) / beat) * beat : beat;
      const skip: boolean = other && drew;
      drew = pace.next(gap, drew, false) && !skip;
      if (drew) drawn++;
    }
    return drawn / seconds;
  }

  it('is everything, for as long as frames are on time: at 60 a second, at half that by choice, and at 120', () => {
    for (const how of [{}, { other: true }, { beat: 8.3 }]) {
      const pace = new Pace();
      const rate = run(pace, 120, how);
      expect(pace).toMatchObject({ share: 1, slow: false, calm: false });
      expect(rate).toBeGreaterThan(29);
    }
  });

  it('is everything on a phone that saves its battery: 30 a second is what its screen has', () => {
    const pace = new Pace();
    expect(run(pace, 120, { beat: 33.3 })).toBeGreaterThan(28);
    expect(pace).toMatchObject({ share: 1, slow: false, calm: false });
    // And 60 again, when it is charged.
    run(pace, 30);
    expect(pace).toMatchObject({ share: 1, slow: false });
    expect(pace.beat).toBeLessThan(18);
  });

  it('is fewer pixels where they are what takes the time, and never less than it takes', () => {
    const pace = new Pace();
    const rate = run(pace, 30, { cost: (p) => 30 * p.share ** 2 });
    expect(pace.share).toBeLessThan(1);
    expect(pace).toMatchObject({ slow: false, calm: false });
    expect(rate).toBeGreaterThan(45);
  });

  it('is fewer frames where fewer pixels do not help, then only what a hand asks for, then nothing', () => {
    const slow = new Pace();
    run(slow, 60, { cost: () => 40 });
    expect(slow).toMatchObject({ share: 0.5, slow: true, calm: false });
    const poor = new Pace();
    run(poor, 60, { cost: () => 55 });
    expect(poor).toMatchObject({ calm: true, hopeless: false });
    const none = new Pace();
    run(none, 60, { cost: () => 90 });
    expect(none.hopeless).toBe(true);
  });

  it('begins an opening with fewer pixels, and has them all a moment after', () => {
    const pace = new Pace();
    pace.open();
    expect(pace.share).toBe(0.75);
    run(pace, 2);
    expect(pace.share).toBeGreaterThan(0.9);
  });
});
