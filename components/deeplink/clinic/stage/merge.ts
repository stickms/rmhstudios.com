/**
 * Draw-call merging for the products. Each product is modelled as a tree of small meshes (a hundred and more for the forearm) and
 * a few of them move (the iris blades, a gantry, a ring). `mergeStatic` finds the meshes that never move, by calling the
 * product's own `update` at three times and comparing every mesh's matrix, and folds them into one mesh per material, in the
 * root's frame. A small instanced mesh (screw heads, rivets) is a draw call of its own, so its instances are baked in too. The moving parts stay as they were, so the product looks and behaves the same with a tenth of the draw calls.
 */
import { BufferGeometry, Float32BufferAttribute, type InstancedMesh, Matrix4, Mesh, type Material, type Object3D } from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

const EPS = 1e-6;
/** Instanced meshes with no more instances than this are baked into the merge. */
const SMALL_INSTANCES = 64;

function same(a: Matrix4, b: Matrix4) {
  for (let i = 0; i < 16; i++) if (Math.abs(a.elements[i]! - b.elements[i]!) > EPS) return false;
  return true;
}

export function mergeStatic(root: Object3D, probe?: (seconds: number) => void): { before: number; after: number } {
  const meshes: Mesh[] = [];
  root.traverse((o) => {
    const m = o as Mesh;
    if (!m.isMesh || Array.isArray(m.material)) return;
    const inst = (o as InstancedMesh).isInstancedMesh ? (o as InstancedMesh) : null;
    if (!inst || inst.count <= SMALL_INSTANCES) meshes.push(m);
  });
  const sample = (t: number) => {
    probe?.(t);
    root.updateMatrixWorld(true);
    const inv = new Matrix4().copy(root.matrixWorld).invert();
    return meshes.map((m) => ({ rel: new Matrix4().multiplyMatrices(inv, m.matrixWorld), local: m.matrix.clone(), visible: m.visible }));
  };
  const a = sample(0);
  const b = sample(1.37);
  const c = sample(2.91);
  type Entry = { m: Mesh; matrix: Matrix4 };
  const fold = (groups: Map<string, { material: Material; order: number; parent: Object3D; list: Entry[] }>) => {
    for (const { material, order, parent, list } of groups.values()) {
      if (list.length < 2) continue;
      const colours = (material as { vertexColors?: boolean }).vertexColors === true;
      const indexed = list.every(({ m }) => m.geometry.index);
      const parts: BufferGeometry[] = list.map(({ m, matrix }) => {
        let g = m.geometry.clone();
        if (!indexed && g.index) g = g.toNonIndexed();
        for (const name of Object.keys(g.attributes)) if (!['position', 'normal', 'uv', 'color'].includes(name)) g.deleteAttribute(name);
        if (!g.attributes.normal) g.computeVertexNormals();
        const n = g.attributes.position!.count;
        if (!g.attributes.uv) g.setAttribute('uv', new Float32BufferAttribute(new Float32Array(n * 2), 2));
        if (colours && !g.attributes.color) g.setAttribute('color', new Float32BufferAttribute(new Float32Array(n * 3).fill(1), 3));
        if (!colours && g.attributes.color) g.deleteAttribute('color');
        g.applyMatrix4(matrix);
        return g;
      });
      const merged = mergeGeometries(parts, false);
      parts.forEach((g) => g.dispose());
      if (!merged) continue;
      for (const { m } of list) {
        m.parent?.remove(m);
        m.geometry.dispose();
        gone.add(m);
      }
      const mesh = new Mesh(merged, material);
      mesh.renderOrder = order;
      parent.add(mesh);
    }
  };
  const gone = new Set<Mesh>();
  const instanced = (m: Mesh) => ((m as InstancedMesh).isInstancedMesh ? (m as InstancedMesh) : null);
  const add = (groups: Map<string, { material: Material; order: number; parent: Object3D; list: Entry[] }>, m: Mesh, parent: Object3D, matrix: Matrix4) => {
    const key = `${(m.material as Material).uuid}|${m.renderOrder}|${parent.uuid}`;
    const g = groups.get(key) ?? { material: m.material as Material, order: m.renderOrder, parent, list: [] };
    const inst = instanced(m);
    if (inst) {
      for (let k = 0; k < inst.count; k++) g.list.push({ m, matrix: new Matrix4().fromArray(inst.instanceMatrix.array, k * 16).premultiply(matrix) });
    } else g.list.push({ m, matrix });
    groups.set(key, g);
  };
  const flat = (i: number) => a[i]!.visible && b[i]!.visible && c[i]!.visible && a[i]!.rel.determinant() >= 0;
  // Pass one: meshes that never move at all, folded into the root.
  const whole = new Map<string, { material: Material; order: number; parent: Object3D; list: Entry[] }>();
  meshes.forEach((m, i) => {
    if (flat(i) && same(a[i]!.rel, b[i]!.rel) && same(a[i]!.rel, c[i]!.rel)) add(whole, m, root, a[i]!.rel);
  });
  const parents = new Map(meshes.map((m) => [m, m.parent!]));
  fold(whole);
  // Pass two: meshes that sit still within a part that moves (a finger joint's pin, plate and pad), folded into that part.
  const parts2 = new Map<string, { material: Material; order: number; parent: Object3D; list: Entry[] }>();
  meshes.forEach((m, i) => {
    if (gone.has(m) || !flat(i) || instanced(m)) return;
    if (same(a[i]!.local, b[i]!.local) && same(a[i]!.local, c[i]!.local)) add(parts2, m, parents.get(m)!, a[i]!.local);
  });
  fold(parts2);
  probe?.(0);
  root.updateMatrixWorld(true);
  let after = 0;
  root.traverse((o) => {
    if ((o as Mesh).isMesh) after++;
  });
  return { before: meshes.length, after };
}
