/**
 * The eight products, built one at a time off the scroll path and shown only while their room can be seen. A product is built
 * once (it used to be rebuilt every time its room was re-entered), its static meshes merged (`merge.ts`), and then only moved
 * and hidden: turning it on its plinth and its own `update` are the per-frame work, and only for the ones shown.
 */
import { Group } from 'three';
import { disposeGeometry, type Built, type Mats } from './kit';
import { mergeStatic } from './merge';
import { buildFor } from './objects';
import { plinthAt, plinthHeading, PRODUCT_SCALE } from './building';

interface Slot {
  holder: Group;
  turn: Group;
  built: Built;
  shown: boolean;
}

export class Products {
  readonly group = new Group();
  private slots: (Slot | null)[];
  /** Meshes before and after merging, for the measurements. */
  readonly merged: [number, number][] = [];

  constructor(
    private readonly mats: Mats,
    readonly count: number,
  ) {
    this.slots = Array.from({ length: count }, () => null);
  }

  isBuilt(k: number) {
    return !!this.slots[k];
  }

  /** Builds product `k` (when it is not built) and, unless `later`, merges its static meshes at once; `merge` does that part on its own. */
  ensure(k: number, later = false) {
    if (!this.slots[k]) this.build(k);
    if (!later) this.merge(k);
  }

  /** Merges the static meshes of product `k` into a few draws, once. */
  merge(k: number) {
    const s = this.slots[k];
    if (!s || this.merged[k]) return;
    const r = mergeStatic(s.built.group, s.built.update);
    this.merged[k] = [r.before, r.after];
  }

  private build(k: number) {
    const built = buildFor(k, this.mats);
    const holder = new Group();
    holder.position.copy(plinthAt(k));
    holder.rotation.y = plinthHeading(k);
    holder.scale.setScalar(PRODUCT_SCALE);
    holder.visible = false;
    const turn = new Group();
    turn.add(built.group);
    holder.add(turn);
    this.group.add(holder);
    this.slots[k] = { holder, turn, built, shown: false };
  }

  /** Shows exactly the products in `want` (building any that are not built yet). */
  show(want: ReadonlySet<number>) {
    this.slots.forEach((slot, k) => {
      if (want.has(k)) this.ensure(k);
      const s = this.slots[k];
      if (s && s.shown !== want.has(k)) {
        s.shown = want.has(k);
        s.holder.visible = s.shown;
      }
    });
  }

  /** Turns the shown products to time `t` (seconds) and runs their own motion. */
  update(t: number) {
    for (const s of this.slots) {
      if (!s?.shown) continue;
      s.turn.rotation.y = (s.built.yaw ?? 0) + t * (s.built.spin ?? 0.3);
      s.built.update?.(t);
    }
  }

  dispose() {
    for (const s of this.slots) if (s) disposeGeometry(s.built.group);
  }
}
