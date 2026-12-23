/** Everything that stands, walks or flies on the sea floor, modelled in code. Models face +Z with their feet at y 0. */
import * as THREE from 'three';
import { BRASS, Builder, SOLID, glow } from './build';
import { C, SAILS } from './palette';
import { rng } from '../../engine/terrain';

// ── The salt diver ──────────────────────────────────────────────────────────

export class DiverModel {
  readonly root = new THREE.Group();
  private readonly body = new THREE.Group();
  private readonly legs: THREE.Object3D[] = [];
  private readonly arms: THREE.Object3D[] = [];
  private readonly scarf: THREE.Mesh;
  private readonly cutter = new THREE.Group();
  private readonly beam: THREE.Mesh;
  private phase = 0;

  constructor(sail: number) {
    const color = SAILS[sail % SAILS.length]!;
    // Long waxed coat, air tank and rolled sail on the back.
    this.body.add(
      new Builder()
        .tube(0.2, 0.42, 0.78, 8, C.coat, { p: [0, 0.98, 0] }, C.coatTip)
        .tube(0.27, 0.2, 0.18, 8, C.coatTip, { p: [0, 1.42, 0] })
        .tube(0.29, 0.29, 0.07, 8, 0x2b2a30, { p: [0, 1.06, 0] })
        .box(0.34, 0.4, 0.2, C.plank, { p: [0, 1.22, -0.27] })
        .tube(0.09, 0.09, 0.78, 7, color, { p: [0, 1.5, -0.3], r: [0, 0, Math.PI / 2] })
        .mesh(),
    );
    // A brass diving helmet: collar, dome, three ports.
    this.body.add(
      new Builder()
        .tube(0.22, 0.28, 0.08, 10, C.brass, { p: [0, 1.53, 0] })
        .ball(0.245, C.brass, { p: [0, 1.76, 0], s: [1, 1.06, 1] }, 2)
        .tube(0.13, 0.15, 0.07, 10, C.verdigris, { p: [0, 1.77, 0.215], r: [Math.PI / 2, 0, 0] })
        .tube(0.075, 0.09, 0.06, 8, C.verdigris, { p: [0.22, 1.79, 0.04], r: [0, 0, -Math.PI / 2] })
        .tube(0.075, 0.09, 0.06, 8, C.verdigris, { p: [-0.22, 1.79, 0.04], r: [0, 0, Math.PI / 2] })
        .tube(0.12, 0.12, 0.5, 8, C.verdigris, { p: [0.12, 1.2, -0.42] })
        .tube(0.12, 0.12, 0.5, 8, C.brass, { p: [-0.12, 1.2, -0.42] })
        .mesh(BRASS),
    );
    const port = new THREE.Mesh(new THREE.CircleGeometry(0.115, 12), glow(C.lamp, 1.7));
    port.position.set(0, 1.77, 0.254);
    this.body.add(port);

    for (const side of [-1, 1]) {
      const leg = new THREE.Group();
      leg.position.set(side * 0.13, 0.78, 0);
      leg.add(
        new Builder()
          .tube(0.1, 0.085, 0.62, 6, 0x4c4650, { p: [0, -0.32, 0] })
          .box(0.17, 0.16, 0.32, 0x2d2930, { p: [0, -0.7, 0.05] })
          .mesh(),
      );
      const arm = new THREE.Group();
      arm.position.set(side * 0.29, 1.42, 0);
      arm.add(
        new Builder()
          .tube(0.085, 0.07, 0.56, 6, C.coatTip, { p: [0, -0.26, 0] })
          .ball(0.085, C.rust, { p: [0, -0.58, 0] })
          .mesh(),
      );
      this.legs.push(leg);
      this.arms.push(arm);
      this.body.add(leg, arm);
    }

    this.scarf = new THREE.Mesh(
      new THREE.PlaneGeometry(0.3, 1.05, 2, 7).translate(0, -0.52, 0),
      new THREE.MeshStandardMaterial({ color, side: THREE.DoubleSide, roughness: 0.9 }),
    );
    this.scarf.position.set(0, 1.5, -0.2);
    this.scarf.castShadow = true;
    this.body.add(this.scarf);

    this.cutter.add(
      new Builder()
        .bar([0, 0, -0.3], [0, 0, 0.75], 0.045, C.plank)
        .tube(0.1, 0.1, 0.22, 7, C.brass, { p: [0, 0, 0.2], r: [Math.PI / 2, 0, 0] })
        .bar([0, 0, 0.7], [0, 0.17, 1.02], 0.028, C.verdigris)
        .bar([0, 0, 0.7], [0, -0.17, 1.02], 0.028, C.verdigris)
        .mesh(),
    );
    this.beam = new THREE.Mesh(new THREE.CylinderGeometry(0.012, 0.012, 0.36, 5), glow(C.salt, 4));
    this.beam.position.z = 1.02;
    this.cutter.add(this.beam);
    this.cutter.position.set(-0.16, 1.12, 0.3);
    this.body.add(this.cutter);
    this.root.add(this.body);
  }

  update(dt: number, speed: number, cut: boolean, seated: boolean, t: number): void {
    this.phase += dt * (3 + speed * 1.15);
    const k = Math.min(1, speed / 4);
    const swing = Math.sin(this.phase) * k * (speed > 6 ? 0.95 : 0.6);
    this.legs[0]!.rotation.x = seated ? -1.4 : swing;
    this.legs[1]!.rotation.x = seated ? -1.4 : -swing;
    this.arms[0]!.rotation.x = cut || seated ? -1.05 : -swing * 0.8;
    this.arms[1]!.rotation.x = cut || seated ? -1.2 : swing * 0.8;
    this.arms[0]!.rotation.z = cut ? 0.35 : -0.08;
    this.arms[1]!.rotation.z = cut ? -0.4 : 0.08;
    this.body.position.y = seated ? -0.4 : Math.abs(Math.cos(this.phase)) * 0.06 * k;
    this.body.rotation.x = speed > 6 ? 0.2 : speed * 0.018;
    this.cutter.visible = !seated;
    this.cutter.rotation.set(cut ? 0.32 : 1.0, cut ? Math.sin(t * 7) * 0.12 : 0.5, 0);
    this.beam.visible = cut;
    const pos = this.scarf.geometry.attributes.position!;
    for (let i = 0; i < pos.count; i++) {
      const y = -pos.getY(i);
      pos.setZ(i, -y * (0.25 + k * 0.75) + Math.sin(t * 7 - y * 5) * 0.12 * y);
      pos.setX(i, (i % 3 === 0 ? -0.15 : i % 3 === 1 ? 0 : 0.15) * (1 - y * 0.25) + Math.sin(t * 4 + y * 3) * 0.07 * y);
    }
    pos.needsUpdate = true;
  }
}

// ── The mothwing ────────────────────────────────────────────────────────────

function wingGeometry(len: number, chord: number, points: number, sail: number): THREE.BufferGeometry {
  // A fan of ribs from the shoulder; the cloth sags between them into scallops.
  const pos: number[] = [];
  const col: number[] = [];
  const base = new THREE.Color(0xf0dfca);
  const edge = new THREE.Color(sail);
  const dark = new THREE.Color(0x43303f);
  const rim = (k: number): [number, number, number] => {
    const a = k * 1.35 - 0.22;
    const rib = Math.abs(Math.sin(k * points * Math.PI));
    const r = len * (1 - 0.13 * rib) * (1 - 0.36 * k * k);
    return [Math.cos(a) * r, 0.16 * rib * -1, -Math.sin(a) * r * (chord / len) * 1.5];
  };
  const steps = points * 6;
  const rings = 7;
  const at = (i: number, j: number): [number, number, number] => {
    const [x, y, z] = rim(i / steps);
    const r = j / rings;
    return [x * r, y * r + Math.sin(r * Math.PI) * 0.22, z * r + (1 - r) * 0.55 * (0.5 - i / steps)];
  };
  const shade = (i: number, j: number): THREE.Color => {
    const k = i / steps;
    const r = j / rings;
    const c = base.clone().lerp(edge, THREE.MathUtils.smoothstep(r, 0.35, 0.85));
    // A pale eye spot, ringed dark, and a dark hem.
    const eye = Math.hypot((r - 0.62) * 1.25, (k - 0.42) * 1.5);
    if (eye < 0.2) c.lerp(dark, 0.85);
    if (eye < 0.115) c.set(0xf6ead2);
    if (r > 0.93) c.lerp(dark, 0.7);
    if (Math.abs(Math.sin(k * points * Math.PI)) < 0.18) c.lerp(dark, 0.35);
    return c;
  };
  for (let i = 0; i < steps; i++) {
    for (let j = 0; j < rings; j++) {
      const quad: [number, number][] = [
        [i, j],
        [i, j + 1],
        [i + 1, j],
        [i + 1, j],
        [i, j + 1],
        [i + 1, j + 1],
      ];
      for (const [a, b] of quad) {
        pos.push(...at(a, b));
        col.push(...shade(a, b).toArray());
      }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  g.computeVertexNormals();
  return g;
}

/** A two-seat glider: a boat's hull hung under four cloth wings patterned like a moth's. */
export class MothModel {
  readonly root = new THREE.Group();
  readonly seats = [new THREE.Group(), new THREE.Group()];
  private readonly wings: { g: THREE.Group; side: number; rear: boolean }[] = [];
  private readonly lamps: THREE.Mesh[] = [];
  private beat = 0;
  private open = 0;

  constructor(sail = 0) {
    const color = SAILS[sail % SAILS.length]!;
    const hull = new Builder();
    // Clinker-built boat hull: stacked strakes that narrow toward both ends.
    for (let i = 0; i < 4; i++) {
      hull.add(new THREE.SphereGeometry(1, 10, 6, 0, Math.PI * 2, Math.PI / 2, Math.PI / 2), i % 2 ? C.hull : C.hullDark, {
        p: [0, 1.0 + i * 0.13, 0],
        s: [0.62 + i * 0.09, 0.8, 2.3 + i * 0.16],
      });
    }
    hull
      .tube(0.88, 0.88, 0.1, 14, C.plank, { p: [0, 1.43, 0], s: [1, 1, 2.9] })
      .box(0.7, 0.12, 0.6, C.cloth, { p: [0, 1.5, 0.75] })
      .box(0.7, 0.5, 0.12, C.cloth, { p: [0, 1.75, 0.42], r: [-0.2, 0, 0] })
      .box(0.7, 0.12, 0.6, C.cloth, { p: [0, 1.5, -0.85] })
      .box(0.7, 0.5, 0.12, C.cloth, { p: [0, 1.75, -1.2], r: [-0.2, 0, 0] })
      // Furred thorax ruff that hides the wing shoulders.
      .ball(0.62, C.bone, { p: [0, 1.95, -0.2], s: [1.35, 0.5, 0.75] }, 1)
      .bar([0.5, 1.45, 1.3], [0.62, 0, 1.5], 0.06, C.brass)
      .bar([-0.5, 1.45, 1.3], [-0.62, 0, 1.5], 0.06, C.brass)
      .bar([0, 1.3, -1.8], [0, 0, -2.2], 0.06, C.brass)
      .box(0.24, 0.07, 0.75, C.plank, { p: [0.62, 0.04, 1.5] })
      .box(0.24, 0.07, 0.75, C.plank, { p: [-0.62, 0.04, 1.5] })
      .box(0.24, 0.07, 0.75, C.plank, { p: [0, 0.04, -2.2] })
      // Tail boom with a banded abdomen.
      .tube(0.34, 0.44, 1.0, 9, C.bone, { p: [0, 1.45, -2.9], r: [-1.45, 0, 0] })
      .tube(0.24, 0.35, 0.9, 9, color, { p: [0, 1.57, -3.75], r: [-1.45, 0, 0] })
      .tube(0.08, 0.25, 0.9, 9, C.bone, { p: [0, 1.68, -4.6], r: [-1.45, 0, 0] });
    this.root.add(hull.mesh());

    const lampMat = glow(C.lamp, 3);
    for (const side of [-1, 1]) {
      // Feathered antennae, each with a lamp at the tip.
      const ant = new Builder();
      const tip: [number, number, number] = [side * 1.05, 2.7, 3.7];
      ant.bar([side * 0.25, 1.6, 2.5], tip, 0.035, C.brass);
      for (let i = 1; i < 9; i++) {
        const k = i / 9;
        const x = side * (0.25 + 0.8 * k);
        const y = 1.6 + 1.1 * k;
        const z = 2.5 + 1.2 * k;
        const w = 0.42 * Math.sin(k * Math.PI) + 0.06;
        ant.bar([x, y, z], [x + side * w, y - 0.12, z - 0.12], 0.014, C.bone, 4);
        ant.bar([x, y, z], [x - side * w * 0.7, y + 0.22, z - 0.1], 0.014, C.bone, 4);
      }
      this.root.add(ant.mesh());
      const lamp = new THREE.Mesh(new THREE.IcosahedronGeometry(0.11, 1), lampMat);
      lamp.position.set(...tip);
      this.lamps.push(lamp);
      this.root.add(lamp);

      const cloth = new THREE.MeshStandardMaterial({
        vertexColors: true,
        side: THREE.DoubleSide,
        roughness: 0.8,
        // Thin cloth: some light comes through from behind.
        emissive: new THREE.Color(color).multiplyScalar(0.1),
      });
      for (const rear of [false, true]) {
        const g = new THREE.Group();
        g.position.set(side * 0.42, 1.98, rear ? -0.95 : 0.35);
        const geo = wingGeometry(rear ? 4.5 : 6.3, rear ? 4.4 : 4.6, rear ? 4 : 5, color);
        if (side < 0) {
          geo.scale(-1, 1, 1);
          geo.computeVertexNormals();
        }
        const wing = new THREE.Mesh(geo, cloth);
        wing.castShadow = true;
        const ribs = new Builder();
        const n = rear ? 4 : 5;
        const len = rear ? 4.5 : 6.3;
        for (let i = 0; i <= n; i++) {
          const k = i / n;
          const a = k * 1.35 - 0.22;
          const r = len * (1 - 0.36 * k * k);
          ribs.bar(
            [0, 0.03, 0],
            [side * Math.cos(a) * r, 0.05, -Math.sin(a) * r * ((rear ? 4.4 : 4.6) / len) * 1.5],
            0.055,
            C.plank,
            4,
            0.018,
          );
        }
        g.add(wing, ribs.mesh());
        this.wings.push({ g, side, rear });
        this.root.add(g);
      }
    }
    this.seats[0]!.position.set(0, 1.15, 0.7);
    this.seats[1]!.position.set(0, 1.15, -0.9);
    this.root.add(...this.seats);
  }

  /** `flying` opens the wings; `effort` from 0 to 1 sets how hard they beat. */
  update(dt: number, flying: boolean, effort: number): void {
    this.open += ((flying ? 1 : 0) - this.open) * Math.min(1, dt * 2.6);
    this.beat += dt * (4.2 + effort * 9) * (flying ? 1 : 0.15);
    const amp = (0.24 + effort * 0.34) * this.open + 0.02;
    for (const { g, side, rear } of this.wings) {
      const lag = rear ? 0.75 : 0;
      const lift = Math.sin(this.beat - lag);
      g.rotation.z = side * (lift * amp + THREE.MathUtils.lerp(-0.12, 0.14, this.open));
      // At rest the wings fold back over the tail like a roof.
      g.rotation.y = side * THREE.MathUtils.lerp(rear ? 0.62 : 0.95, rear ? 0.2 : -0.06, this.open);
      g.rotation.x = -Math.cos(this.beat - lag) * amp * 0.3;
    }
  }
}

// ── The rake ────────────────────────────────────────────────────────────────

export class RakeModel {
  readonly root = new THREE.Group();
  private readonly drums: THREE.Mesh[] = [];
  private readonly fillMesh: THREE.Mesh;

  constructor() {
    const b = new Builder();
    b.box(4.4, 1.3, 7.2, C.hull, { p: [0, 1.5, 0] }, C.verdigris)
      .box(4.7, 0.25, 7.5, C.hullDark, { p: [0, 2.2, 0] })
      .box(3.2, 1.7, 1.7, C.bone, { p: [0, 3.1, -2.4] })
      .box(3.5, 0.2, 2.1, C.cloth, { p: [0, 4.05, -2.4] })
      .tube(0.34, 0.44, 2.6, 8, C.rust, { p: [1.3, 4.9, -2.7] })
      .tube(0.5, 0.36, 0.3, 8, C.hullDark, { p: [1.3, 6.2, -2.7] })
      .bar([-1.9, 2.3, 3.2], [0, 6.1, 0.2], 0.09, C.brass)
      .bar([1.9, 2.3, 3.2], [0, 6.1, 0.2], 0.09, C.brass)
      .bar([-1.9, 2.3, -1.3], [0, 6.1, 0.2], 0.09, C.brass)
      .bar([1.9, 2.3, -1.3], [0, 6.1, 0.2], 0.09, C.brass)
      .add(new THREE.TorusGeometry(0.42, 0.11, 6, 12), C.brass, { p: [0, 6.5, 0.2] })
      .tube(1.35, 1.15, 0.2, 10, C.brass, { p: [0, 2.35, 0.9] })
      .tube(1.45, 1.45, 0.16, 10, C.brass, { p: [0, 4.0, 0.9] });
    for (const s of [-1, 1]) {
      for (let i = 0; i < 3; i++) b.tube(0.85, 0.85, 0.65, 9, C.hullDark, { p: [s * 2.55, 0.85, -2.4 + i * 2.4], r: [0, 0, Math.PI / 2] });
      b.box(0.3, 0.5, 2.4, C.rust, { p: [s * 1.9, 1.7, 4.4] });
      b.box(0.55, 0.12, 0.55, C.brass, { p: [s * 1.2, 3.3, -1.5] });
    }
    this.root.add(b.mesh());
    // Combing drums, front and low, studded with tines.
    for (const [y, z] of [
      [1.0, 5.4],
      [1.9, 4.4],
    ] as const) {
      const d = new Builder().tube(0.42, 0.42, 3.7, 8, C.hullDark, { r: [0, 0, Math.PI / 2] });
      for (let i = 0; i < 26; i++) {
        const a = i * 2.4;
        d.tube(0.02, 0.09, 0.62, 4, C.bone, {
          p: [-1.7 + i * 0.136, Math.cos(a) * 0.62, Math.sin(a) * 0.62],
          r: [a, 0, 0],
        });
      }
      const m = d.mesh();
      m.position.set(0, y, z);
      this.drums.push(m);
      this.root.add(m);
    }
    const glass = new THREE.Mesh(
      new THREE.CylinderGeometry(1.25, 1.1, 1.6, 10, 1, true),
      new THREE.MeshStandardMaterial({ color: 0xbfe8de, transparent: true, opacity: 0.25, roughness: 0.1, side: THREE.DoubleSide }),
    );
    glass.position.set(0, 3.2, 0.9);
    this.fillMesh = new THREE.Mesh(new THREE.CylinderGeometry(1.12, 1.02, 1.5, 10).translate(0, 0.75, 0), glow(C.salt, 1.15));
    this.fillMesh.position.set(0, 2.45, 0.9);
    this.root.add(this.fillMesh, glass);
  }

  update(dt: number, raking: boolean, fill: number): void {
    if (raking) this.drums.forEach((d, i) => (d.rotation.x += dt * (i ? -7 : 7)));
    this.fillMesh.visible = fill > 0.01;
    this.fillMesh.scale.y = Math.max(0.01, fill);
  }
}

// ── Salt, dew, buoys ────────────────────────────────────────────────────────

const saltMat = new THREE.MeshStandardMaterial({
  color: 0xc9fff0,
  emissive: new THREE.Color(0x2fe0b0),
  emissiveIntensity: 0.55,
  roughness: 0.12,
  flatShading: true,
});
export function saltGlow(night: number, t: number): void {
  saltMat.emissiveIntensity = 0.28 + night * 0.9 + Math.sin(t * 2.2) * 0.08;
}

/** A bloom of singing salt: hexagonal needles fanned out of a white crust. */
export function bloomModel(seed: number): THREE.Group {
  const rand = rng(seed * 977);
  const g = new THREE.Group();
  const needles: THREE.BufferGeometry[] = [];
  const b = new Builder();
  for (let i = 0; i < 26; i++) {
    const a = rand() * 6.28;
    const d = Math.sqrt(rand()) * 3.4;
    const h = (3.9 - d * 0.85) * (0.55 + rand() * 0.75);
    const r = 0.13 + rand() * 0.22;
    const lean = d * 0.17;
    const rot: [number, number, number] = [Math.sin(a) * lean, rand() * 3, -Math.cos(a) * lean];
    b.tube(r, r * 0.85, h, 6, 0xffffff, { p: [Math.cos(a) * d, h * 0.36, Math.sin(a) * d], r: rot });
    b.tube(0, r, r * 2, 6, 0xffffff, {
      p: [
        Math.cos(a) * d + Math.sin(-rot[2]) * h * 0.5,
        h * 0.36 + (h / 2 + r) * Math.cos(lean),
        Math.sin(a) * d + Math.sin(rot[0]) * (h / 2),
      ],
      r: rot,
    });
  }
  needles.push(b.geometry());
  const mesh = new THREE.Mesh(needles[0]!, saltMat);
  mesh.castShadow = true;
  const crust = new Builder();
  for (let i = 0; i < 9; i++) {
    const a = (i / 9) * 6.28;
    const d = 2.2 + rand() * 2.6;
    crust.ball(0.7 + rand() * 0.7, 0xeef4ee, { p: [Math.cos(a) * d, -0.15, Math.sin(a) * d], s: [1.5, 0.32, 1.2] });
  }
  g.add(mesh, crust.mesh());
  return g;
}

export function dewModel(): THREE.Group {
  const g = new THREE.Group();
  const b = new Builder();
  for (let i = 0; i < 7; i++) {
    const a = (i / 7) * 6.28;
    b.add(new THREE.SphereGeometry(0.5, 6, 5), 0x3f7a6e, {
      p: [Math.cos(a) * 0.55, 0.3, Math.sin(a) * 0.55],
      r: [Math.sin(a) * 0.8, 0, -Math.cos(a) * 0.8],
      s: [0.4, 1.35, 0.4],
    }, 0x9ad0a8);
  }
  g.add(b.mesh());
  const drop = new THREE.Mesh(
    new THREE.IcosahedronGeometry(0.36, 2),
    new THREE.MeshStandardMaterial({ color: 0x8fdcff, emissive: 0x2a8fc0, emissiveIntensity: 0.8, roughness: 0.05 }),
  );
  drop.position.y = 0.72;
  drop.name = 'drop';
  g.add(drop);
  return g;
}

export function buoyModel(): THREE.Group {
  const g = new THREE.Group();
  const b = new Builder()
    .tube(0.75, 0.55, 0.5, 9, C.cloth, { p: [0, 0.25, 0] })
    .tube(0.8, 0.8, 0.12, 9, C.bone, { p: [0, 0.5, 0] });
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * 6.28 + 0.78;
    b.bar([Math.cos(a) * 0.62, 0.5, Math.sin(a) * 0.62], [Math.cos(a) * 0.14, 2.3, Math.sin(a) * 0.14], 0.045, C.brass);
  }
  g.add(b.mesh());
  const bell = new Builder()
    .tube(0.1, 0.36, 0.5, 10, C.brass, { p: [0, -0.32, 0] })
    .tube(0.38, 0.38, 0.06, 10, C.brass, { p: [0, -0.57, 0] })
    .mesh(BRASS);
  bell.position.y = 2.1;
  bell.name = 'bell';
  const lamp = new THREE.Mesh(new THREE.IcosahedronGeometry(0.14, 1), glow(C.cloth, 5));
  lamp.position.y = 2.45;
  g.add(bell, lamp);
  return g;
}

// ── Places ──────────────────────────────────────────────────────────────────

/** Coral pillar: stacked, twisted slabs with pale tube coral on top. One shared geometry, instanced. */
export function pillarGeometry(): THREE.BufferGeometry {
  const rand = rng(41);
  const b = new Builder();
  let y = 0;
  let r = 1.08;
  for (let i = 0; i < 6; i++) {
    const h = 0.11 + rand() * 0.12;
    b.tube(r * (0.86 + rand() * 0.12), r, h, 7, i % 2 ? 0x7d5160 : C.coral, {
      p: [(rand() - 0.5) * 0.16, y + h / 2, (rand() - 0.5) * 0.16],
      r: [0, rand() * 3, (rand() - 0.5) * 0.12],
    }, C.coralTip);
    y += h * 0.93;
    r *= 0.93 + rand() * 0.05;
  }
  for (let i = 0; i < 9; i++) {
    const a = rand() * 6.28;
    const d = Math.sqrt(rand()) * 0.62;
    const h = 0.12 + rand() * 0.25;
    b.tube(0.1 + rand() * 0.07, 0.06, h, 6, C.coralTip, { p: [Math.cos(a) * d, y + h / 2 - 0.03, Math.sin(a) * d], r: [Math.sin(a) * 0.3, 0, -Math.cos(a) * 0.3] }, 0xf6d9c8);
  }
  const g = b.geometry();
  g.scale(1, 1 / (y + 0.2), 1);
  return g;
}

/** A ship's bare ribs, half swallowed by the sand. */
export function wreckModel(seed: number, length = 34): THREE.Mesh {
  const rand = rng(seed);
  const b = new Builder();
  b.bar([0, 0.4, -length / 2], [0, 0.4, length / 2], 0.6, C.hullDark, 5);
  const n = Math.round(length / 3);
  for (let i = 0; i <= n; i++) {
    const k = i / n;
    const z = (k - 0.5) * length;
    const w = Math.sin(Math.PI * (0.12 + k * 0.8)) * length * 0.2;
    for (const s of [-1, 1]) {
      if (rand() < 0.14) continue;
      const cut = 0.55 + rand() * 0.45;
      let prev: [number, number, number] = [0, 0.4, z];
      for (let j = 1; j <= 5; j++) {
        const a = (j / 5) * 1.75 * cut;
        const next: [number, number, number] = [s * Math.sin(a) * w, 0.4 + (1 - Math.cos(a)) * w * 1.05, z];
        b.bar(prev, next, 0.34 - j * 0.03, j > 3 ? C.plank : C.hull, 5);
        prev = next;
      }
    }
  }
  b.bar([0, 0.5, length / 2], [0, length * 0.3, length * 0.62], 0.55, C.hullDark, 5, 0.2);
  return b.mesh();
}

export interface OutpostModel {
  root: THREE.Group;
  /** Turns the great lantern on. */
  light(on: number): void;
  fill(k: number): void;
}
/** Where the hull stands, for collision: circles along its keel in world space. */
export const HULL = { x: -20, z: -22, yaw: 1.02, half: 21, r: 6.2 } as const;

export function outpostModel(ground: (x: number, z: number) => number, pads: readonly { x: number; z: number }[]): OutpostModel {
  const root = new THREE.Group();
  const y0 = ground(HULL.x, HULL.z);
  const ship = new THREE.Group();
  ship.position.set(HULL.x, y0 - 0.6, HULL.z);
  ship.rotation.y = HULL.yaw;
  const b = new Builder();
  // Lofted hull: eleven stations, four strakes a side.
  const L = HULL.half * 2;
  const station = (i: number): { z: number; w: number; h: number; keel: number } => {
    const k = i / 10;
    return { z: (k - 0.5) * L, w: 6 * Math.sin(Math.PI * (0.14 + 0.72 * k) ** 0.9), h: 8.4 + 3.4 * (k - 0.45) ** 2 * 4, keel: 0.2 + 2.6 * Math.max(0, k - 0.8) * 5 * 0.4 };
  };
  const pt = (i: number, j: number, s: number): [number, number, number] => {
    const { z, w, h, keel } = station(i);
    const k = j / 4;
    return [s * w * Math.sin(k * Math.PI * 0.5) ** 0.75, keel + (h - keel) * k ** 1.25, z];
  };
  const strakes = [C.rust, C.hull, C.hullDark, C.verdigris];
  for (const s of [-1, 1]) {
    for (let i = 0; i < 10; i++) {
      for (let j = 0; j < 4; j++) {
        // Missing plates by the workshop side let the lamplight out.
        if (s === 1 && (j === 1 || j === 2) && (i === 4 || i === 5)) continue;
        const [p, q, r, t] = [pt(i, j, s), pt(i + 1, j, s), pt(i, j + 1, s), pt(i + 1, j + 1, s)];
        const tri = s > 0 ? [p, r, q, q, r, t] : [p, q, r, r, q, t];
        const g = new THREE.BufferGeometry();
        g.setAttribute('position', new THREE.Float32BufferAttribute(tri.flat(), 3));
        g.computeVertexNormals();
        b.add(g, strakes[(j + (i === 7 ? 1 : 0)) % 4]!);
      }
      const [r, t] = [pt(i, 4, s), pt(i + 1, 4, s)];
      b.bar(r, t, 0.22, C.plank);
      if (i % 2) b.bar(r, [r[0], r[1] + 1.2, r[2]], 0.07, C.brass);
    }
  }
  b.box(9.6, 0.25, L * 0.74, C.plank, { p: [0, 8.1, 0] })
    .box(7, 3.6, 8, C.bone, { p: [0, 10, -10] }, 0xc9bba8)
    .box(8, 0.35, 9, C.cloth, { p: [0, 12, -10] })
    .box(5, 2.4, 5, C.verdigris, { p: [0, 13.3, -10.6] })
    .tube(3.2, 3.2, 0.3, 8, C.rust, { p: [0, 14.6, -10.6] })
    .tube(1.2, 1.4, 6, 9, C.cloth, { p: [0, 12, -3], r: [-0.12, 0, 0] })
    .tube(1.3, 1.3, 0.9, 9, C.hullDark, { p: [0, 15, -3.35], r: [-0.12, 0, 0] })
    .bar([0, 8, 7], [0, 31, 6], 0.5, C.plank, 7, 0.24)
    .bar([-4.4, 22, 6.4], [4.4, 22, 6.4], 0.16, C.plank)
    .bar([0, 30, 6], [0, 11, 20.5], 0.05, C.hullDark, 4)
    .bar([0, 30, 6], [0, 12, -8], 0.05, C.hullDark, 4)
    .bar([4.4, 22, 6.4], [5.4, 9, 6.4], 0.05, C.hullDark, 4)
    .bar([-4.4, 22, 6.4], [-5.4, 9, 6.4], 0.05, C.hullDark, 4);
  ship.add(b.mesh(new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.8, side: THREE.DoubleSide })));
  // The great lantern on the masthead: a cage of brass round a salt-fed flame.
  const cage = new Builder().tube(0.3, 1.5, 0.9, 8, C.brass, { p: [0, 34.4, 6] }).tube(1.5, 1.1, 0.4, 8, C.brass, { p: [0, 31, 6] });
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * 6.28;
    cage.bar([Math.cos(a) * 1.4, 31, 6 + Math.sin(a) * 1.4], [Math.cos(a) * 1.4, 34, 6 + Math.sin(a) * 1.4], 0.07, C.brass, 4);
  }
  ship.add(cage.mesh());
  const flameMat = new THREE.MeshBasicMaterial();
  const flame = new THREE.Mesh(new THREE.IcosahedronGeometry(1.05, 1), flameMat);
  flame.position.set(0, 32.5, 6);
  ship.add(flame);
  const beacon = new THREE.PointLight(C.salt, 0, 220, 1.4);
  beacon.position.copy(flame.position);
  ship.add(beacon);
  // Windows and the open workshop.
  const windows = new Builder();
  for (let i = 0; i < 3; i++) windows.box(0.06, 0.9, 1.2, 0xffffff, { p: [3.54, 10.2, -12.6 + i * 2.6] }).box(0.06, 0.9, 1.2, 0xffffff, { p: [-3.54, 10.2, -12.6 + i * 2.6] });
  ship.add(new THREE.Mesh(windows.geometry(), glow(C.lamp, 2.2)));
  const inside = new THREE.PointLight(C.lamp, 160, 34, 1.7);
  inside.position.set(3, 4.4, 0);
  ship.add(inside);
  root.add(ship);

  // The yard: landing decks, a salt vat, awnings and a line of lamps.
  const yard = new Builder();
  const lamps = new Builder();
  for (const p of [...pads, { x: 34, z: 34 }]) {
    const y = ground(p.x, p.z);
    yard.tube(5.2, 5.5, 0.5, 12, C.plank, { p: [p.x, y - 0.2, p.z] });
    yard.tube(4.2, 4.2, 0.06, 12, C.bone, { p: [p.x, y + 0.06, p.z] });
    yard.tube(3.7, 3.7, 0.07, 12, C.plank, { p: [p.x, y + 0.07, p.z] });
    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * 6.28 + 0.78;
      lamps.ball(0.12, 0xffffff, { p: [p.x + Math.cos(a) * 5, y + 0.35, p.z + Math.sin(a) * 5] });
    }
  }
  const awning = (x: number, z: number, w: number, color: number): void => {
    const y = ground(x, z);
    for (const [sx, sz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]] as const)
      yard.bar([x + sx * w, y - 0.5, z + sz * 1.7], [x + sx * w, y + (sz > 0 ? 2.5 : 3.3), z + sz * 1.7], 0.07, C.plank);
    yard.box(w * 2 + 0.6, 0.09, 4.1, color, { p: [x, y + 2.95, z], r: [0.22, 0, 0] });
    yard.box(w * 1.6, 0.9, 1.1, C.plank, { p: [x, y + 0.45, z] });
    yard.box(0.7, 0.7, 0.7, C.hull, { p: [x + w * 0.5, y + 1.25, z], r: [0, 0.4, 0] });
    yard.tube(0.24, 0.24, 0.6, 8, C.brass, { p: [x - w * 0.4, y + 1.2, z] });
    lamps.ball(0.16, 0xffffff, { p: [x, y + 2.5, z + 0.4] });
  };
  awning(-6, 4, 2.4, C.cloth);
  awning(-13, 8, 2, 0xf2b441);
  awning(18, -12, 2.6, C.verdigris);
  const vy = ground(9, -7);
  yard
    .tube(2.3, 2.5, 0.5, 12, C.brass, { p: [9, vy + 0.1, -7] })
    .tube(2.4, 2.3, 0.3, 12, C.brass, { p: [9, vy + 4.5, -7] })
    .bar([11, vy + 0.4, -8.4], [14, vy + 0.2, -11], 0.18, C.verdigris);
  for (let i = 0; i < 6; i++) {
    const a = (i / 6) * 6.28;
    yard.bar([9 + Math.cos(a) * 2.25, vy, -7 + Math.sin(a) * 2.25], [9 + Math.cos(a) * 2.25, vy + 4.5, -7 + Math.sin(a) * 2.25], 0.09, C.brass);
  }
  const salt = new THREE.Mesh(new THREE.CylinderGeometry(2.05, 2.05, 4, 14).translate(0, 2, 0), glow(C.salt, 0.85));
  salt.position.set(9, vy + 0.35, -7);
  // Lamp string from the hull to the vat and over the yard.
  const string = (a: THREE.Vector3, c: THREE.Vector3): void => {
    let prev = a.clone();
    for (let i = 1; i <= 12; i++) {
      const k = i / 12;
      const p = a.clone().lerp(c, k);
      p.y -= Math.sin(k * Math.PI) * 2.2;
      yard.bar([prev.x, prev.y, prev.z], [p.x, p.y, p.z], 0.025, C.hullDark, 3);
      if (i < 12) lamps.ball(0.13, 0xffffff, { p: [p.x, p.y - 0.14, p.z] });
      prev = p;
    }
  };
  const mast = new THREE.Vector3(-13, y0 + 9, -12);
  yard.bar([-3, ground(-3, 21) - 0.5, 21], [-3, ground(-3, 21) + 6.5, 21], 0.13, C.plank);
  string(mast, new THREE.Vector3(-3, ground(-3, 21) + 6.4, 21));
  string(mast, new THREE.Vector3(9, vy + 4.8, -7));
  root.add(yard.mesh(), new THREE.Mesh(lamps.geometry(), glow(C.lamp, 2.4)), salt);

  return {
    root,
    light(on) {
      flameMat.color.set(on > 0 ? C.salt : 0x3b4a48).multiplyScalar(on > 0 ? 1 + on * 5 : 1);
      beacon.intensity = on * 1400;
    },
    fill(k) {
      salt.scale.y = Math.max(0.01, Math.min(1, k));
    },
  };
}

export { SOLID };
