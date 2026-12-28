/**
 * The coin wheel's geometry and its spin, with no DOM. The wheel has a hundred spokes, one for each chance in a hundred,
 * so a prize takes the share of the wheel it really has. The server picks the prize; the spin only has to come to rest
 * on it, from whatever speed the hand gave it.
 */

export const SPOKES = 100;
const STEP = 360 / SPOKES;

/** A prize: its coins, its chance in a hundred, and the first of its spokes clockwise from the top. */
export interface Prize {
  coins: number;
  chance: number;
  first: number;
}

export function prizesOf(segments: readonly number[], weights: readonly number[]): Prize[] {
  let first = 0;
  return segments.map((coins, i) => {
    const prize = { coins, chance: weights[i] ?? 0, first };
    first += prize.chance;
    return prize;
  });
}

/** The prize under the pointer when the wheel is turned `angle` degrees clockwise. */
export function prizeAt(prizes: readonly Prize[], angle: number): number {
  const back = (((-angle % 360) + 360) % 360) / STEP;
  const spoke = Math.min(SPOKES - 1, Math.floor(back));
  const i = prizes.findIndex((p) => spoke >= p.first && spoke < p.first + p.chance);
  return i < 0 ? prizes.length - 1 : i;
}

/** The turn, 0 to 360, that puts one of the prize's spokes under the pointer. `seed` picks which, the same each time. */
export function restAngle(prize: Prize, seed: string): number {
  let h = 7;
  for (let i = 0; i < seed.length; i++) h = (h * 31 + seed.charCodeAt(i)) >>> 0;
  const spoke = prize.first + (prize.chance > 0 ? h % prize.chance : 0);
  return (360 - (spoke + 0.5) * STEP) % 360;
}

/** How hard the wheel brakes: the distance left falls as (1 - t)^BRAKE. */
const BRAKE = 3;
/** How long it takes to stop, before the last turn is fitted to the prize. */
const STOP_S = 4.6;

export interface Stop {
  from: number;
  /** Signed degrees still to go. */
  by: number;
  seconds: number;
}

/**
 * Bring a wheel at `angle` turning at `speed` degrees a second to rest at `rest` (mod 360). It starts at exactly that
 * speed, so nothing jumps when the server's answer arrives, and goes on the way it was going.
 */
export function stopAt(angle: number, speed: number, rest: number): Stop {
  const way = speed < 0 ? -1 : 1;
  const pace = Math.max(240, Math.abs(speed));
  const natural = (pace * STOP_S) / BRAKE;
  const lead = ((((rest - angle) * way) % 360) + 360) % 360;
  const by = lead + 360 * Math.max(1, Math.round((natural - lead) / 360));
  return { from: angle, by: by * way, seconds: (BRAKE * by) / pace };
}

export function stopAngle(stop: Stop, t: number): number {
  const k = Math.min(1, t / stop.seconds);
  return stop.from + stop.by * (1 - (1 - k) ** BRAKE);
}

export function stopSpeed(stop: Stop, t: number): number {
  const k = Math.min(1, t / stop.seconds);
  return ((stop.by * BRAKE) / stop.seconds) * (1 - k) ** (BRAKE - 1);
}

/** The wheel's drawing, in units of a 360 box about its middle. */
export const RIM = 168;
const SHORTEST = 14;
const LONGEST = 106;

/** A spoke reaches in from the rim by its prize: the least a notch, the most almost to the hub. */
export function spokeLength(coins: number, most: number): number {
  return SHORTEST + (LONGEST - SHORTEST) * Math.min(1, coins / most) ** 0.62;
}

/** One prize's spokes as a path. */
export function spokePath(prize: Prize, most: number): string {
  const inner = RIM - spokeLength(prize.coins, most);
  let d = '';
  for (let k = prize.first; k < prize.first + prize.chance; k++) {
    const a = ((k + 0.5) * STEP * Math.PI) / 180;
    const sin = Math.sin(a);
    const cos = -Math.cos(a);
    d += `M${(sin * RIM).toFixed(2)} ${(cos * RIM).toFixed(2)}L${(sin * inner).toFixed(2)} ${(cos * inner).toFixed(2)}`;
  }
  return d;
}

export interface SmearRing {
  from: number;
  to: number;
  /** How dark, 0 to 1. */
  share: number;
}

/**
 * What the spokes smear into at speed: a ring whose darkness at each radius is the share of the turn a spoke covers
 * there. Turning blurs the wheel only around its middle, so this is its true motion blur, and it never has to move.
 */
export function smearRings(prizes: readonly Prize[], spokeWidth: number): SmearRing[] {
  const most = Math.max(...prizes.map((p) => p.coins));
  const steps = [...prizes].sort((a, b) => b.coins - a.coins);
  const starts = steps.map((p) => RIM - spokeLength(p.coins, most));
  let spokes = 0;
  return steps.map((p, i) => {
    spokes += p.chance;
    const from = starts[i]!;
    return { from, to: starts[i + 1] ?? RIM, share: Math.min(1, (spokes * spokeWidth) / (2 * Math.PI * from)) };
  });
}
