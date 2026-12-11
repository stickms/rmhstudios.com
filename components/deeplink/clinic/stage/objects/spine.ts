/**
 * Neural room: the spine, kept as the owner approved it. Seven slabs of chrome, each a rounded rectangle, narrowing
 * towards the ends, strung on a thin column that sways. Same proportions as the first version (half the units of its
 * shader), the same slow turn and the same bob; only now it is real chrome in a real room.
 */
import { Group, Mesh, Quaternion, Vector3 } from 'three';
import { cyl, rbox, type Built, type Mats } from '../kit';

const SPACING = 0.18;
const IDS = [-3, -2, -1, 0, 1, 2, 3];
const UP = new Vector3(0, 1, 0);

export function buildSpine(m: Mats): Built {
  const group = new Group();
  const body = new Group();
  group.add(body);
  const slabs = IDS.map((id) => {
    const w = (0.5 - 0.06 * Math.abs(id) + 0.08) * 2 * 0.5;
    const s = rbox(w, 0.14, 0.28, 0.04, m.chrome, 0, id * SPACING, 0, 5);
    body.add(s);
    return s;
  });
  // The column: one short link between every pair of slabs, and a stub past each end.
  const links: Mesh[] = [];
  for (let i = 0; i < IDS.length + 1; i++) {
    const link = cyl(0.05, 0.05, 1, m.chrome, 0, 0, 0, 24);
    body.add(link);
    links.push(link);
  }
  const from = new Vector3();
  const to = new Vector3();
  const dir = new Vector3();
  const place = (link: Mesh, a: Vector3, b: Vector3) => {
    dir.subVectors(b, a);
    const len = dir.length();
    link.position.copy(a).add(b).multiplyScalar(0.5);
    link.scale.set(1, len, 1);
    link.quaternion.copy(new Quaternion().setFromUnitVectors(UP, dir.normalize()));
  };
  const update = (t: number) => {
    const sway = (y: number) => -0.05 * Math.sin(y * 4 + t);
    IDS.forEach((id, i) => {
      slabs[i]!.position.x = sway(id * SPACING);
    });
    // The ends: a stub that carries on past the top and bottom slab.
    const pts = IDS.map((id) => new Vector3(sway(id * SPACING), id * SPACING, 0));
    const bottom = new Vector3(sway(-0.65), -0.65, 0);
    const top = new Vector3(sway(0.65), 0.65, 0);
    place(links[0]!, bottom, pts[0]!);
    for (let i = 0; i < pts.length - 1; i++) {
      from.copy(pts[i]!);
      to.copy(pts[i + 1]!);
      place(links[i + 1]!, from, to);
    }
    place(links[IDS.length]!, pts[pts.length - 1]!, top);
    group.position.y = 1.02 + 0.04 * Math.sin(t * 1.2 + 4);
  };
  update(0);
  return { group, update };
}
