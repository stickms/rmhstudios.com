/**
 * The tapped tile's lift (docs/world.md, "Owner amendment, 2026-12-06: posts open over the world"): a tile with a link,
 * clicked or tapped, lifts toward the camera by LIFT_BY window heights over LIFT_FOR s (ease-out). Following a link out
 * of the world, it stays up while the world fades. Opening a post over the world, it stays up while the post is open,
 * and when the post closes it settles back over the same time (ease-in-out) from wherever it had got to, so the world
 * is then exactly as it was before the tap.
 */
export const LIFT_FOR = 0.35;
export const LIFT_BY = 0.06;

const easeOutCubic = (x: number) => 1 - (1 - x) ** 3;
const easeInOutCubic = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
const unit = (x: number) => Math.min(1, Math.max(0, x));

/** One tile's lift, on the frame clock (s). `T` is the engine's tile. */
export class Lift<T> {
  /** The tile lifted, or settling back; null when none is. */
  item: T | null = null;
  private t0 = 0;
  private down = false;
  /** Its height when it started back down, as a share of LIFT_BY. */
  private from = 1;

  /** Lift `item` from `now`. */
  raise(item: T, now: number): void {
    this.item = item;
    this.t0 = now;
    this.down = false;
    this.from = 1;
  }

  /** Settle the tile back from its height at `now` (a lift cut short goes down from where it got to). */
  lower(now: number): void {
    if (!this.item || this.down) return;
    this.from = this.share(now);
    this.down = true;
    this.t0 = now;
  }

  /** Its height at `now`, as a share of LIFT_BY: 0 to 1, and exactly 0 once it has settled. */
  share(now: number): number {
    if (!this.item) return 0;
    const q = unit((now - this.t0) / LIFT_FOR);
    return this.down ? this.from * (1 - easeInOutCubic(q)) : easeOutCubic(q);
  }

  /** Rising or settling at `now`; false once it is up (and held there) or down. */
  moving(now: number): boolean {
    return this.item !== null && now - this.t0 < LIFT_FOR;
  }

  /** Settled back down by `now`: the frame lays the tile one last time at `share` 0, then lets it go (`clear`). */
  landed(now: number): boolean {
    return this.item !== null && this.down && now - this.t0 >= LIFT_FOR;
  }

  clear(): void {
    this.item = null;
    this.down = false;
    this.from = 1;
  }
}
