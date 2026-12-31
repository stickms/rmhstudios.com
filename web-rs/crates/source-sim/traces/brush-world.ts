/**
 * A map collision for the traces: still box brushes and box-shaped brush models that the game moves (turning is
 * ignored). `tests/support` has the same in Rust.
 */
import { boxBrush, BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { emptyTrace } from '../../../../lib/tf2-game/core/types';

type V = { x: number; y: number; z: number };

export class BrushWorld {
  private readonly still: BoxWorld;
  private readonly models: { mins: V; maxs: V; origin: V; solid: boolean; contents: number | null; entity: number }[];

  constructor(
    readonly boxes: number[][],
    models: number[][],
  ) {
    this.still = new BoxWorld(
      boxes.map(([a, b, c, d, e, f]) => boxBrush({ x: a!, y: b!, z: c! }, { x: d!, y: e!, z: f! })),
    );
    this.models = [[0, 0, 0, 0, 0, 0], ...models].map(([a, b, c, d, e, f]) => ({
      mins: { x: a!, y: b!, z: c! },
      maxs: { x: d!, y: e!, z: f! },
      origin: { x: 0, y: 0, z: 0 },
      solid: true,
      contents: null,
      entity: 0,
    }));
  }

  get modelCount() {
    return this.models.length;
  }
  setModelTransform(i: number, origin: V, _angles: V) {
    this.models[i]!.origin = { x: origin.x, y: origin.y, z: origin.z };
  }
  setModelSolid(i: number, solid: boolean) {
    this.models[i]!.solid = solid;
  }
  isModelSolid(i: number) {
    return this.models[i]!.solid;
  }
  setModelContents(i: number, contents: number | null) {
    this.models[i]!.contents = contents;
  }
  setModelEntity(i: number, entity: number) {
    this.models[i]!.entity = entity;
  }
  private bounds(i: number): [V, V] {
    const m = this.models[i]!;
    return [
      { x: m.origin.x + m.mins.x, y: m.origin.y + m.mins.y, z: m.origin.z + m.mins.z },
      { x: m.origin.x + m.maxs.x, y: m.origin.y + m.maxs.y, z: m.origin.z + m.maxs.z },
    ];
  }
  modelBounds(i: number) {
    const m = this.models[i]!;
    return { mins: { ...m.mins }, maxs: { ...m.maxs } };
  }
  pointInModel(i: number, p: V) {
    const [a, b] = this.bounds(i);
    return p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y && p.z >= a.z && p.z <= b.z;
  }
  boxTouchesModel(i: number, mins: V, maxs: V) {
    const [a, b] = this.bounds(i);
    return mins.x < b.x && maxs.x > a.x && mins.y < b.y && maxs.y > a.y && mins.z < b.z && maxs.z > a.z;
  }

  traceHull(
    start: V,
    end: V,
    mins: V,
    maxs: V,
    mask: number,
    filter: ((e: number, m: number) => boolean) | null,
    out: ReturnType<typeof emptyTrace>,
  ) {
    this.still.traceHull(start, end, mins, maxs, mask, filter, out);
    for (let i = 1; i < this.models.length && !out.allSolid; i++) {
      const m = this.models[i]!;
      const contents = m.contents ?? 1;
      if (!m.solid || !(contents & mask) || (filter && !filter(m.entity, mask))) continue;
      const [a, b] = this.bounds(i);
      const one = new BoxWorld([boxBrush(a, b, { contents })]);
      const t = one.traceHull(start, end, mins, maxs, mask, null, emptyTrace());
      if (t.startSolid) out.startSolid = true;
      if (t.allSolid) out.allSolid = true;
      if (t.fraction < out.fraction || t.allSolid) {
        out.fraction = t.fraction;
        out.entity = m.entity;
        out.contents = t.contents;
        Object.assign(out.plane.normal, t.plane.normal);
        out.plane.dist = t.plane.dist;
        Object.assign(out.endPos, t.endPos);
      }
    }
    return out;
  }
  traceLine(
    start: V,
    end: V,
    mask: number,
    filter: ((e: number, m: number) => boolean) | null,
    out: ReturnType<typeof emptyTrace>,
  ) {
    return this.traceHull(start, end, { x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 0 }, mask, filter, out);
  }
  pointContents(p: V) {
    let c = this.still.pointContents(p);
    for (let i = 1; i < this.models.length; i++)
      if (this.models[i]!.solid && this.pointInModel(i, p)) c |= this.models[i]!.contents ?? 1;
    return c;
  }
}
