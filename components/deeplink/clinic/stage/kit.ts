/**
 * What every object in the clinic scene is built from: the shared materials, and small builders for the parts that repeat
 * (lathed bodies, bevelled boxes, screw heads, cable glands). Everything is procedural; there is no model or image file.
 * Dimensions are metres. Each object builds at its natural size and is scaled up as a whole to fill its plinth.
 */
import {
  AdditiveBlending,
  BufferGeometry,
  CapsuleGeometry,
  Color,
  CylinderGeometry,
  Group,
  InstancedMesh,
  LatheGeometry,
  Material,
  Matrix4,
  Mesh,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  Object3D,
  Quaternion,
  SphereGeometry,
  TorusGeometry,
  Vector2,
  Vector3,
} from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { bladeRough, blastFinish, brushedFinish, carbonMaps, chipDieMaps, chipEtch, scratchFinish } from './textures';

export const TEAL = '#19e6cf';

export interface Mats {
  titanium: MeshPhysicalMaterial;
  titaniumBare: MeshStandardMaterial;
  steel: MeshPhysicalMaterial;
  /** The blade's own steel: its geometry carries a tint per vertex (polished bevel, satin flats, dark fuller). */
  blade: MeshPhysicalMaterial;
  chrome: MeshStandardMaterial;
  aluminium: MeshPhysicalMaterial;
  graphite: MeshPhysicalMaterial;
  polymer: MeshPhysicalMaterial;
  carbon: MeshPhysicalMaterial;
  rubber: MeshStandardMaterial;
  /** The ocular lens: a clear dielectric drawn additively, so only its reflection of the room is painted (no transmission pass). */
  glass: MeshStandardMaterial;
  glassWindow: MeshStandardMaterial;
  teal: MeshStandardMaterial;
  tealDim: MeshStandardMaterial;
  white: MeshStandardMaterial;
  screen: MeshStandardMaterial;
  dark: MeshStandardMaterial;
  /** Dark satin metal for large flat tops, rough enough that the reflected room cannot show a seam. */
  satin: MeshStandardMaterial;
  /** Gold for contacts and traces. */
  gold: MeshStandardMaterial;
  /** Sapphire window glass: clear, faintly blue, plain alpha (no transmission pass). */
  sapphire: MeshStandardMaterial;
  /** The Co-scientist chip's die window (colour and emissive maps) and the laser-etched marks on its frame. */
  chipDie: MeshStandardMaterial;
  chipEtch: MeshStandardMaterial;
  all: Material[];
  /** Switches the hero materials' clearcoat, anisotropy and sheen on or off (each is a branch of the physical shader). */
  setFinish(on: boolean): void;
  dispose(): void;
}

/** One set of materials for the whole stage; objects share it and never own a material of their own. */
export function makeMats(): Mats {
  const brushed = brushedFinish();
  const blast = blastFinish();
  const scratch = scratchFinish();
  const bladeMap = bladeRough();
  const carbon = carbonMaps();
  carbon.map.repeat.set(3, 2);
  carbon.bump.repeat.set(3, 2);
  const titanium = new MeshPhysicalMaterial({
    color: '#c6cbd0',
    metalness: 1,
    roughness: 0.4,
    roughnessMap: brushed.rough,
    normalMap: brushed.normal,
    normalScale: new Vector2(0.35, 0.35),
    anisotropy: 0.7,
  });
  const steel = new MeshPhysicalMaterial({
    color: '#eef1f4',
    metalness: 1,
    roughness: 0.2,
    roughnessMap: brushed.rough,
    normalMap: brushed.normal,
    normalScale: new Vector2(0.25, 0.25),
    anisotropy: 0.5,
    anisotropyRotation: Math.PI / 2,
  });
  // The blade's roughness map carries its finish by position across the blade: polished bevel, satin flats, dull fuller.
  const blade = new MeshPhysicalMaterial({
    color: '#ffffff',
    vertexColors: true,
    metalness: 1,
    roughness: 1,
    roughnessMap: bladeMap,
    anisotropy: 0.5,
  });
  const titaniumBare = new MeshStandardMaterial({
    color: '#b6bcc2',
    metalness: 1,
    roughness: 0.62,
    roughnessMap: blast.rough,
    normalMap: blast.normal,
    normalScale: new Vector2(0.3, 0.3),
  });
  const chrome = new MeshStandardMaterial({ color: '#f4f6f8', metalness: 1, roughness: 0.04 });
  const aluminium = new MeshPhysicalMaterial({
    color: '#2c3238',
    metalness: 0.92,
    roughness: 0.62,
    roughnessMap: blast.rough,
    normalMap: blast.normal,
    normalScale: new Vector2(0.22, 0.22),
    clearcoat: 0.2,
    clearcoatRoughness: 0.5,
  });
  const graphite = new MeshPhysicalMaterial({ color: '#171b1f', metalness: 0.2, roughness: 0.38, clearcoat: 0.5, clearcoatRoughness: 0.25 });
  const polymer = new MeshPhysicalMaterial({
    color: '#f0f3f5',
    metalness: 0,
    roughness: 0.6,
    roughnessMap: scratch.rough,
    normalMap: scratch.normal,
    normalScale: new Vector2(0.18, 0.18),
    clearcoat: 0.4,
    clearcoatRoughness: 0.3,
    sheen: 0.2,
    sheenColor: new Color('#ffffff'),
  });
  const carbonMat = new MeshPhysicalMaterial({
    color: '#ffffff',
    map: carbon.map,
    bumpMap: carbon.bump,
    bumpScale: 1.4,
    metalness: 0.45,
    roughness: 0.34,
    anisotropy: 0.6,
    clearcoat: 1,
    clearcoatRoughness: 0.08,
  });
  const rubber = new MeshStandardMaterial({ color: '#2b2f33', metalness: 0, roughness: 0.82 });
  // Glass is faked, not refracted: a transmissive material makes three draw the whole opaque scene a second time into a
  // mip-mapped target every frame it is in view. The lens is a black dielectric added over what is behind it, so what it
  // paints is the room's reflection with a Fresnel rim for free (clear in the middle, bright at the edge), plus a faint
  // teal haze. The windows are plain alpha. None of them needs the physical shader.
  const glass = new MeshStandardMaterial({
    color: '#000000',
    metalness: 0,
    roughness: 0.03,
    envMapIntensity: 2.6,
    emissive: new Color('#19e6cf'),
    emissiveIntensity: 0.035,
    transparent: true,
    blending: AdditiveBlending,
    depthWrite: false,
  });
  const glassWindow = new MeshStandardMaterial({ color: '#0e1a1d', metalness: 0, roughness: 0.06, transparent: true, opacity: 0.55, envMapIntensity: 1.4 });
  const teal = new MeshStandardMaterial({ color: '#06322d', emissive: new Color(TEAL), emissiveIntensity: 2.4, roughness: 0.4 });
  const tealDim = new MeshStandardMaterial({ color: '#06322d', emissive: new Color(TEAL), emissiveIntensity: 0.9, roughness: 0.4 });
  const white = new MeshStandardMaterial({ color: '#ffffff', emissive: new Color('#ffffff'), emissiveIntensity: 1.6, roughness: 0.5 });
  const screen = new MeshStandardMaterial({ color: '#04100f', emissive: new Color('#0a8f82'), emissiveIntensity: 1.1, roughness: 0.25, metalness: 0 });
  const dark = new MeshStandardMaterial({ color: '#07090a', metalness: 0.1, roughness: 0.55 });
  const satin = new MeshStandardMaterial({ color: '#39424a', metalness: 0.75, roughness: 0.7, roughnessMap: blast.rough, normalMap: blast.normal, normalScale: new Vector2(0.25, 0.25) });
  const gold = new MeshStandardMaterial({ color: '#f2c866', metalness: 0.9, roughness: 0.28, emissive: new Color('#5a3d08'), emissiveIntensity: 0.5 });
  const sapphire = new MeshStandardMaterial({ color: '#cfeaf2', metalness: 0, roughness: 0.04, transparent: true, opacity: 0.1, envMapIntensity: 1.6, depthWrite: false });
  const die = chipDieMaps();
  const chipDie = new MeshStandardMaterial({ color: '#ffffff', map: die.map, emissive: new Color('#ffffff'), emissiveMap: die.glow, emissiveIntensity: 1.3, metalness: 0.3, roughness: 0.35 });
  const etch = chipEtch();
  const chipEtchMat = new MeshStandardMaterial({ color: '#ffffff', map: etch, transparent: true, roughness: 0.6, metalness: 0, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  const all: Material[] = [gold, sapphire, chipDie, chipEtchMat, blade, titanium, titaniumBare, steel, chrome, aluminium, graphite, polymer, carbonMat, rubber, glass, glassWindow, teal, tealDim, white, screen, dark, satin];
  // What the finish is worth on each hero material, so it can be taken off (medium and low tiers) and put back.
  const finish = new Map<MeshPhysicalMaterial, { clearcoat: number; anisotropy: number; sheen: number }>(
    [titanium, steel, blade, aluminium, graphite, polymer, carbonMat].map((m) => [m, { clearcoat: m.clearcoat, anisotropy: m.anisotropy, sheen: m.sheen }]),
  );
  let finishOn = true;
  return {
    titanium,
    titaniumBare,
    steel,
    blade,
    chrome,
    aluminium,
    graphite,
    polymer,
    carbon: carbonMat,
    rubber,
    glass,
    glassWindow,
    teal,
    tealDim,
    white,
    screen,
    dark,
    satin,
    gold,
    sapphire,
    chipDie,
    chipEtch: chipEtchMat,
    all,
    setFinish(on) {
      if (on === finishOn) return;
      finishOn = on;
      for (const [m, v] of finish) {
        m.clearcoat = on ? v.clearcoat : 0;
        m.anisotropy = on ? v.anisotropy : 0;
        m.sheen = on ? v.sheen : 0;
        m.needsUpdate = true;
      }
    },
    dispose() {
      for (const m of all) m.dispose();
      for (const f of [brushed, blast, scratch]) {
        f.rough.dispose();
        f.normal.dispose();
      }
      bladeMap.dispose();
      die.map.dispose();
      die.glow.dispose();
      etch.dispose();
      carbon.map.dispose();
      carbon.bump.dispose();
    },
  };
}

/** What an object hands the stage: its group, the per-frame update (given seconds) and the geometry it made. */
export interface Built {
  group: Group;
  update?: (seconds: number) => void;
  /** Turn angle at rest (and under Still), radians. */
  yaw?: number;
  /** Radians a second on the plinth. */
  spin?: number;
}

export const V = (x = 0, y = 0, z = 0) => new Vector3(x, y, z);

export function mesh(geometry: BufferGeometry, material: Material, x = 0, y = 0, z = 0): Mesh {
  const m = new Mesh(geometry, material);
  m.position.set(x, y, z);
  return m;
}

/** A body of revolution about the Y axis from `[radius, y]` points. */
export function lathe(points: [number, number][], material: Material, segments = 48, phiStart = 0, phiLength = Math.PI * 2): Mesh {
  const g = new LatheGeometry(points.map(([r, y]) => new Vector2(r, y)), segments, phiStart, phiLength);
  return new Mesh(g, material);
}

/** A solid of revolution that includes the end caps, so a profile only needs the outer wall: start and end are closed on the axis. */
export function solid(points: [number, number][], material: Material, segments = 48): Mesh {
  const first = points[0]!;
  const last = points[points.length - 1]!;
  const closed: [number, number][] = [[0, first[1]], ...points, [0, last[1]]];
  return lathe(closed, material, segments);
}

/** An annulus of rectangular section with small chamfers, axis along Y, spanning y from -h/2 to h/2. */
export function ringProfile(rIn: number, rOut: number, h: number, ch = 0.0015): [number, number][] {
  const y = h / 2;
  return [
    [rIn + ch, -y],
    [rOut - ch, -y],
    [rOut, -y + ch],
    [rOut, y - ch],
    [rOut - ch, y],
    [rIn + ch, y],
    [rIn, y - ch],
    [rIn, -y + ch],
    [rIn + ch, -y],
  ];
}

export function rbox(w: number, h: number, d: number, r: number, material: Material, x = 0, y = 0, z = 0, seg = 3): Mesh {
  return mesh(new RoundedBoxGeometry(w, h, d, seg, Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4, d / 2 - 1e-4)), material, x, y, z);
}

export function cyl(rTop: number, rBot: number, h: number, material: Material, x = 0, y = 0, z = 0, seg = 32): Mesh {
  return mesh(new CylinderGeometry(rTop, rBot, h, seg), material, x, y, z);
}

export function capsule(r: number, len: number, material: Material, x = 0, y = 0, z = 0, seg = 12): Mesh {
  return mesh(new CapsuleGeometry(r, len, 3, seg), material, x, y, z);
}

export function sphere(r: number, material: Material, x = 0, y = 0, z = 0, seg = 24): Mesh {
  return mesh(new SphereGeometry(r, seg, Math.max(8, seg / 2)), material, x, y, z);
}

export function torus(R: number, r: number, material: Material, seg = 48, tube = 12): Mesh {
  return mesh(new TorusGeometry(R, r, tube, seg), material);
}

const UP = new Vector3(0, 1, 0);
const m4 = new Matrix4();
const q = new Quaternion();
const one = new Vector3(1, 1, 1);
const spinQ = new Quaternion();

/** Instances of one geometry at given positions, each pointing +Y along its own normal. */
export function scatter(
  geometry: BufferGeometry,
  material: Material,
  spots: { p: Vector3; n?: Vector3; s?: number; spin?: number }[],
): InstancedMesh {
  const inst = new InstancedMesh(geometry, material, spots.length);
  spots.forEach((s, i) => {
    q.setFromUnitVectors(UP, (s.n ?? UP).clone().normalize());
    if (s.spin) q.multiply(spinQ.setFromAxisAngle(UP, s.spin));
    m4.compose(s.p, q, one.clone().multiplyScalar(s.s ?? 1));
    inst.setMatrixAt(i, m4);
  });
  inst.instanceMatrix.needsUpdate = true;
  inst.computeBoundingSphere();
  return inst;
}

/** Socket-head screws: a chamfered head and a dark hex recess, in two instanced meshes. */
export function screws(m: Mats, r: number, spots: { p: Vector3; n?: Vector3 }[]): Group {
  const g = new Group();
  const head = new LatheGeometry(
    [
      [0, 0],
      [r * 0.92, 0],
      [r, r * 0.12],
      [r, r * 0.55],
      [r * 0.8, r * 0.72],
      [0, r * 0.72],
    ].map(([a, b]) => new Vector2(a, b)),
    14,
  );
  const hex = new CylinderGeometry(r * 0.38, r * 0.38, r * 0.2, 6);
  hex.translate(0, r * 0.7, 0);
  g.add(scatter(head, m.titaniumBare, spots));
  g.add(scatter(hex, m.dark, spots));
  return g;
}

/** A cable gland: hex nut, threaded body and a strain-relief boot, along +Y from the origin, with the cable following it. */
export function gland(m: Mats, r = 0.012, len = 0.03): Group {
  const g = new Group();
  g.add(cyl(r * 1.45, r * 1.45, len * 0.4, m.aluminium, 0, len * 0.2, 0, 6));
  g.add(cyl(r, r * 1.1, len * 0.5, m.titaniumBare, 0, len * 0.65, 0, 20));
  const boot = new Mesh(new CylinderGeometry(r * 0.52, r * 0.85, len * 1.1, 16), m.rubber);
  boot.position.y = len * 1.25;
  g.add(boot);
  return g;
}

/** Frees every geometry under an object (materials belong to the stage and are not touched). */
export function disposeGeometry(root: Object3D): void {
  root.traverse((o) => {
    const mesh = o as Mesh;
    if (mesh.geometry) mesh.geometry.dispose();
    if ((o as InstancedMesh).isInstancedMesh) (o as InstancedMesh).dispose();
  });
}

/** Small helper: `n` points around a circle in the XZ plane. */
export function around(n: number, radius: number, y = 0, phase = 0): Vector3[] {
  return Array.from({ length: n }, (_, i) => {
    const a = phase + (i / n) * Math.PI * 2;
    return new Vector3(Math.cos(a) * radius, y, Math.sin(a) * radius);
  });
}

/** Sets an object's height and hands it back, so a part can be added and placed in one expression. */
export function lift<T extends Object3D>(o: T, y: number): T {
  o.position.y = y;
  return o;
}

/** Sets an object's whole position and hands it back. */
export function put<T extends Object3D>(o: T, x: number, y: number, z: number): T {
  o.position.set(x, y, z);
  return o;
}
