/**
 * Where the places' names stand on the globe (docs/design/navigation.md). Everything is in the globe's own radius, so one
 * layout serves every window. The server draws the same (web-rs/crates/ui/src/shell/lay.rs, held equal by a fixture).
 */

/** How far from the globe's middle the names reach, up and down. */
export const HALF = 0.82;
/** The font size the links have, before each is scaled. */
export const TYPE = 0.1;

export interface Item {
  /** How much room it takes: a place 1, the room between two groups 0.35, a group's own name 0.8. */
  room: number;
  /** How wide its word is, in halves of an em. None: not a place. */
  wide?: number;
}
export interface Stand {
  /** Its middle, from the globe's, down. */
  y: number;
  /** The room it has. */
  high: number;
  /** Its size, as a share of `TYPE`. */
  size: number;
}
export interface Hold {
  /** The place on screen: it and its neighbours are nearer. */
  here: number | null;
  /** Where a hand is, from the middle: what is under it comes nearer and stays under it. */
  hand?: number | null;
  /** Names down the middle (a phone) and not from the start edge. */
  middle: boolean;
}

/** A word's width in halves of an em: a letter is about one, a character of China or Japan two. */
export function wide(word: string): number {
  let sum = 0;
  for (const letter of word) sum += letter.codePointAt(0)! >= 0x2e80 ? 2 : 1;
  return sum;
}

/** A fisheye held at `hand`: the point under the hand stays, the ends stay, and between them all is drawn toward the ends. */
export function lens(y: number, hand: number, strength: number): number {
  const way = y < hand ? -1 : 1;
  const whole = HALF - way * hand;
  if (whole <= 0) return y;
  const d = Math.abs(y - hand) / whole;
  return hand + (way * whole * strength * d) / ((strength - 1) * d + 1);
}

export function lay(items: readonly Item[], { here, hand = null, middle }: Hold): Stand[] {
  const lift = middle ? 0.4 : 1.5;
  // A finger goes for a name it sees, from the other end of the globe: there it must not have moved by the time the finger
  // is there, and it has a finger's room already. A pointer is beside its name when the lens comes up.
  const strength = middle ? 1.2 : 1.9;
  let order = 0;
  const at = items.map((item) => (item.wide === undefined ? null : order++));
  const rooms = items.map((item, i) => {
    const place = at[i];
    return item.room + (here === null || place == null ? 0 : lift * Math.exp(-((place - here) ** 2) / 1.2));
  });
  const whole = rooms.reduce((sum, room) => sum + room, 0);
  let top = -HALF;
  return items.map((item, i) => {
    let from = top;
    let to = top + (rooms[i]! / whole) * 2 * HALF;
    top = to;
    if (hand !== null) {
      const held = Math.max(-HALF, Math.min(HALF, hand));
      from = lens(from, held, strength);
      to = lens(to, held, strength);
    }
    const [y, high] = [(from + to) / 2, to - from];
    const chord = Math.sqrt(1 - y * y);
    const most = hand === null ? 0.125 : 0.15;
    const free = middle ? 2 * chord - 0.2 : chord - 0.32;
    const type = item.wide === undefined ? high : Math.min(high * 0.8, most) * (0.66 + 0.34 * chord);
    return { y, high, size: Math.min(type, free / ((item.wide ?? 0) * 0.5 || 1)) / TYPE };
  });
}

/** What a row is given: its place on the globe. As short as Rust writes it, so that both send the same markup. */
export const standStyle = ({ y, size }: Stand): Record<`--${string}`, string> => ({
  '--y': y.toFixed(4),
  '--s': size.toFixed(4),
});
