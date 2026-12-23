/**
 * The keelback: a plated burrower with a ship-prow skull and a ridge of keel fins down its spine. Under the sand only
 * the fins show. When it breaches, the whole body follows one arc out of the ground and back in.
 */
import * as THREE from 'three';
import { Builder, glow } from './build';
import { C } from './palette';
import { BREACH_SPAN } from '../../engine/world';
import type { KeelbackSnap } from '../../engine/types';

const SEGMENTS = 30;
const GAP = 3.1;
const PEAK = 36;

const radiusAt = (i: number): number => {
  const k = i / (SEGMENTS - 1);
  return 4.3 * (0.78 + 0.32 * Math.sin(Math.min(1, k * 2.6) * Math.PI * 0.72)) * (1 - 0.82 * k ** 1.7);
};

function segmentGeometry(): THREE.BufferGeometry {
  const b = new Builder();
  // Overlapping armour bell, flattened, with side ridges and a pale belly plate.
  b.add(new THREE.CylinderGeometry(0.86, 1.07, 0.98, 12, 1), C.hide, { r: [-Math.PI / 2, 0, 0], s: [1.12, 0.86, 1] }, 0x5c5269);
  b.add(new THREE.CylinderGeometry(1.0, 1.13, 0.2, 12, 1), C.hideTip, { p: [0, 0, -0.4], r: [-Math.PI / 2, 0, 0], s: [1.12, 0.86, 1] });
  b.box(0.95, 0.2, 0.86, 0xcbb7ae, { p: [0, -0.86, 0] });
  for (const s of [-1, 1]) {
    b.add(new THREE.ConeGeometry(0.2, 0.75, 5), C.hideTip, { p: [s * 1.2, 0.12, -0.28], r: [-1.1, 0, s * -0.75] }, 0xe6d8cc);
    b.add(new THREE.ConeGeometry(0.13, 0.5, 5), C.hideTip, { p: [s * 0.78, 0.66, -0.3], r: [-1.15, 0, s * -0.5] }, 0xe6d8cc);
  }
  return b.geometry();
}

function finGeometry(): THREE.BufferGeometry {
  const s = new THREE.Shape();
  s.moveTo(-0.55, 0);
  s.quadraticCurveTo(-0.25, 0.75, -0.72, 1.25);
  s.quadraticCurveTo(0.2, 1.0, 0.55, 0);
  const g = new THREE.ExtrudeGeometry(s, { depth: 0.12, bevelEnabled: false });
  g.translate(0, 0, -0.06);
  g.rotateY(-Math.PI / 2);
  return new Builder().add(g, C.hide, {}, C.bone).geometry();
}

export class Keelback {
  readonly root = new THREE.Group();
  readonly head = new THREE.Group();
  private readonly plates: THREE.InstancedMesh;
  private readonly fins: THREE.InstancedMesh;
  private readonly gills: THREE.InstancedMesh;
  private readonly jaws: THREE.Group[] = [];
  private readonly flippers: { g: THREE.Group; seg: number; side: number }[] = [];
  private readonly trail: THREE.Vector3[] = [];
  private readonly spine = Array.from({ length: SEGMENTS + 1 }, () => new THREE.Vector3());

  constructor() {
    const mat = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.62, metalness: 0.06 });
    this.plates = new THREE.InstancedMesh(segmentGeometry(), mat, SEGMENTS);
    this.fins = new THREE.InstancedMesh(finGeometry(), mat, SEGMENTS);
    const slit = new Builder().box(0.05, 0.62, 0.16, 0xffffff, { p: [1.03, -0.14, 0.1] }).box(0.05, 0.62, 0.16, 0xffffff, { p: [-1.03, -0.14, 0.1] });
    this.gills = new THREE.InstancedMesh(slit.geometry(), glow(0x54e8c4, 1.8), SEGMENTS);
    for (const m of [this.plates, this.fins, this.gills]) {
      m.frustumCulled = false;
      m.castShadow = m !== this.gills;
      this.root.add(m);
    }

    // Skull: a wedge like the bow of a ship, with a raised stem running into the first fin.
    const skull = new Builder();
    const wedge = new THREE.ConeGeometry(4.4, 11, 7, 3);
    skull
      .add(wedge, 0x5c5269, { p: [0, 1.0, 4.6], r: [Math.PI / 2, 0.45, 0], s: [1.08, 1, 0.52] }, C.hideTip)
      .add(new THREE.ConeGeometry(1.0, 10.5, 4), C.hideTip, { p: [0, 2.35, 3.6], r: [Math.PI / 2 - 0.05, 0.78, 0], s: [0.55, 1, 1.3] }, C.bone)
      .add(new THREE.CylinderGeometry(4.35, 4.5, 2.2, 10), C.hide, { p: [0, 0.2, -1.4], r: [Math.PI / 2, 0, 0], s: [1.08, 1, 0.86] });
    for (const s of [-1, 1]) {
      for (let i = 0; i < 3; i++)
        skull.add(new THREE.ConeGeometry(0.55, 3.4 - i * 0.5, 5), C.hideTip, { p: [s * (3.9 - i * 0.6), 2 - i * 0.8, -1.8 - i * 0.2], r: [-1.25, 0, s * -0.6] }, C.bone);
    }
    this.head.add(skull.mesh(mat));
    const eyes = new Builder();
    for (const s of [-1, 1]) for (let i = 0; i < 3; i++) eyes.ball(0.34 - i * 0.07, 0xffffff, { p: [s * (3.05 - i * 0.62), 1.55 + i * 0.05, 3.2 + i * 1.5] });
    this.head.add(new THREE.Mesh(eyes.geometry(), glow(0xffa63d, 4)));
    // The gullet, and a lower jaw that splits left and right behind curtains of baleen.
    const gullet = new THREE.Mesh(new THREE.SphereGeometry(3.3, 12, 8), new THREE.MeshStandardMaterial({ color: C.gut, emissive: 0x8a2430, emissiveIntensity: 0.55, roughness: 0.4 }));
    gullet.scale.set(1, 0.55, 1.1);
    gullet.position.set(0, -0.5, 0.8);
    this.head.add(gullet);
    for (const s of [-1, 1]) {
      const jaw = new THREE.Group();
      jaw.position.set(s * 2.3, -1.2, -0.6);
      const j = new Builder();
      j.add(new THREE.ConeGeometry(2.1, 10.4, 5), C.hide, { p: [s * -0.3, -0.55, 4.6], r: [Math.PI / 2, 0.3, 0], s: [0.85, 1, 0.5] }, C.hideTip);
      for (let i = 0; i < 11; i++)
        j.add(new THREE.ConeGeometry(0.17, 2.1 - i * 0.12, 4), C.bone, { p: [s * (-0.5 - i * 0.04), 0.75, 0.9 + i * 0.72], r: [0.12, 0, s * 0.12] });
      jaw.add(j.mesh(mat));
      this.jaws.push(jaw);
      this.head.add(jaw);
    }
    this.root.add(this.head);

    const paddle = new THREE.Shape();
    paddle.moveTo(0, -1.4);
    paddle.quadraticCurveTo(5, -1.6, 8.6, -5.4);
    paddle.quadraticCurveTo(8, 0.2, 0, 1.6);
    for (const [seg, size] of [
      [3, 1],
      [9, 0.72],
      [15, 0.5],
    ] as const) {
      for (const side of [-1, 1]) {
        const geo = new THREE.ExtrudeGeometry(paddle, { depth: 0.5, bevelEnabled: false });
        geo.translate(0, 0, -0.25);
        geo.rotateX(Math.PI / 2);
        geo.scale(size, size, size);
        const m = new Builder().add(geo, C.hide).mesh(mat);
        if (side < 0) m.rotation.z = Math.PI;
        const g = new THREE.Group();
        g.add(m);
        this.flippers.push({ g, seg, side });
        this.root.add(g);
      }
    }
  }

  /** Lay the body along a list of points, head first. `open` spreads the jaws. */
  private pose(points: THREE.Vector3[], open: number, t: number, buried = false): void {
    this.head.visible = !buried;
    const m = new THREE.Matrix4();
    const q = new THREE.Quaternion();
    const x = new THREE.Vector3();
    const y = new THREE.Vector3();
    const z = new THREE.Vector3();
    const s = new THREE.Vector3();
    const basis = new THREE.Matrix4();
    const flat = new THREE.Vector3();
    for (let i = 0; i < SEGMENTS; i++) {
      z.subVectors(points[i]!, points[i + 1]!).normalize();
      // Keep the back up: build the side axis from the heading, which never flips through a leap.
      flat.subVectors(points[0]!, points[SEGMENTS]!).setY(0);
      if (Math.abs(z.y) < 0.8) flat.set(z.x, 0, z.z);
      if (flat.lengthSq() < 1e-4) flat.set(0, 0, 1);
      x.set(flat.z, 0, -flat.x).normalize();
      y.crossVectors(z, x).normalize();
      x.crossVectors(y, z).normalize();
      q.setFromRotationMatrix(basis.makeBasis(x, y, z));
      const r = radiusAt(i);
      const p = points[i]!;
      this.plates.setMatrixAt(i, m.compose(p, q, s.set(r, r, GAP * 1.12)));
      this.gills.setMatrixAt(i, m.compose(p, q, s.set(r, i < 16 ? r : 0.001, GAP)));
      const f = r * (0.62 + 0.24 * Math.sin(i * 1.3) ** 2) * (buried ? 1.55 : 1);
      this.fins.setMatrixAt(i, m.compose(flat.copy(p).addScaledVector(y, r * 0.76), q, s.set(f, f, f)));
      if (i === 0) {
        this.head.position.copy(p).addScaledVector(z, GAP * 0.55);
        this.head.quaternion.copy(q);
      }
      for (const w of this.flippers) {
        if (w.seg !== i) continue;
        w.g.position.copy(p).addScaledVector(x, w.side * r * 0.95).addScaledVector(y, -r * 0.2);
        w.g.quaternion.copy(q).multiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), w.side * (Math.sin(t * 4 - i) * 0.3 + 0.12)));
      }
    }
    for (const mesh of [this.plates, this.fins, this.gills]) mesh.instanceMatrix.needsUpdate = true;
    this.jaws.forEach((j, i) => {
      const side = i ? 1 : -1;
      j.rotation.set(open * 0.62, side * open * 0.42, 0);
    });
  }

  /** Point on the leap: u 0 leaves the sand, u 1 re-enters it. Outside that the path runs straight down. */
  private arc(k: KeelbackSnap, u: number, ground: (x: number, z: number) => number, out: THREE.Vector3): THREE.Vector3 {
    const c = Math.min(1, Math.max(0, u));
    const d = c * BREACH_SPAN;
    out.set(k.x + Math.sin(k.yaw) * d, 0, k.z + Math.cos(k.yaw) * d);
    const under = u < 0 ? -u : u > 1 ? u - 1 : 0;
    out.y = ground(out.x, out.z) - 5 + 4 * PEAK * c * (1 - c) - under * 118;
    return out;
  }

  update(k: KeelbackSnap, ground: (x: number, z: number) => number, t: number): void {
    if (k.st === 'breach') {
      const lead = (k.t - 0.22) / 2.05;
      this.spine.forEach((p, i) => this.arc(k, lead - i * (GAP / 108), ground, p));
      const open = lead < 0.62 ? 1 : Math.max(0.15, 1 - (lead - 0.62) * 4);
      this.pose(this.spine, open, t);
      this.root.visible = lead < 2;
      this.trail.length = 0;
      return;
    }
    // Under the sand: follow the path the head has taken, deep on patrol, fins out on the hunt.
    const last = this.trail[0];
    if (last && Math.hypot(last.x - k.x, last.z - k.z) > 80) this.trail.length = 0;
    if (!this.trail.length)
      for (let i = 0; i < 70; i++) this.trail.push(new THREE.Vector3(k.x - Math.sin(k.yaw) * i * 1.5, 0, k.z - Math.cos(k.yaw) * i * 1.5));
    if (Math.hypot(this.trail[0]!.x - k.x, this.trail[0]!.z - k.z) > 1.5) {
      this.trail.unshift(new THREE.Vector3(k.x, 0, k.z));
      if (this.trail.length > 90) this.trail.pop();
    }
    const hunting = k.st === 'hunt';
    this.root.visible = hunting || (k.st === 'patrol' && k.anger > 0.1);
    if (!this.root.visible) return;
    const sink = hunting ? 0.62 : 1.5 - k.anger;
    this.spine[0]!.set(k.x, 0, k.z);
    let seg = 0;
    const cursor = this.spine[0]!.clone();
    for (let i = 1; i <= SEGMENTS; i++) {
      let need = GAP;
      while (seg < this.trail.length) {
        const to = this.trail[seg]!;
        const d = Math.hypot(to.x - cursor.x, to.z - cursor.z);
        if (d >= need) {
          cursor.lerp(to, need / d);
          break;
        }
        cursor.copy(to);
        need -= d;
        seg++;
      }
      this.spine[i]!.copy(cursor);
    }
    this.spine.forEach((p, i) => {
      const r = radiusAt(Math.min(i, SEGMENTS - 1));
      p.y = ground(p.x, p.z) - r * (0.62 + sink) + Math.sin(t * 3 - i * 0.7) * 0.4 + (hunting ? 2.5 : 0);
      if (i < 2) p.y -= 1.6;
    });
    this.pose(this.spine, 0, t, true);
  }

  /** The museum pose used by the field guide. */
  display(t: number): void {
    this.root.visible = true;
    this.spine.forEach((p, i) => {
      const a = i * 0.115;
      p.set(Math.sin(a * 1.7 + t * 0.4) * 5 * Math.min(1, i / 6), 3 + Math.sin(i * 0.3 - t) * 1.6 + 5 * Math.exp(-i * 0.35), 18 - i * GAP * 0.92);
    });
    this.pose(this.spine, 0.45 + Math.sin(t * 0.9) * 0.35, t);
  }
}
