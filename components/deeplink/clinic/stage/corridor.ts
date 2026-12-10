/**
 * The corridor: one long hall of real geometry, built once. Satin painted wall panels with recessed seams over a graphite
 * kick plate and a brushed handrail, a poured-resin floor with saw-cut joints and teal edge lights, a white ceiling with
 * brushed-metal ribs every three metres and a recessed light panel between each pair, portals with a thin teal emissive edge
 * between the rooms, and a plinth in each room with its contact shadow. Rooms are `ROOM_SPACING` apart along -Z; the camera
 * starts 4.5 m before the first.
 *
 * Everything here is static, so the whole hall is about forty draw calls: long boxes for the planes and instanced meshes for
 * everything that repeats.
 */
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  CircleGeometry,
  Color,
  CylinderGeometry,
  DoubleSide,
  Group,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  PlaneGeometry,
  RepeatWrapping,
  TorusGeometry,
  Vector3,
  type Material,
  type Texture,
} from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { CLINIC_ROOMS, ROOM_SPACING } from '../rooms';
import type { Mats } from './kit';
import { floorMaps, shadowDisc, wallPanelMaps } from './textures';

const HALF = 2.6;
const FLOOR = -1.2;
const CEIL = 2.1;
const OPEN_X = 1.55;
const OPEN_TOP = 1.8;
const Z_FRONT = 9;
const Z_BACK = -(ROOM_SPACING * CLINIC_ROOMS.length + 9);
const LEN = Z_FRONT - Z_BACK;
const ZC = (Z_FRONT + Z_BACK) / 2;

/** Plinth top, in world Y: objects stand on it. */
export const PLINTH_TOP = -0.6;
/** Where room `k`'s plinth stands: alternately to the right and the left of the walk. */
export const plinthAt = (k: number) => new Vector3((k % 2 === 0 ? 1 : -1) * 1.25, PLINTH_TOP, -k * ROOM_SPACING);

function scaleUV(g: BufferGeometry, u: number, v: number) {
  const uv = g.attributes.uv!;
  for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * u, uv.getY(i) * v);
  uv.needsUpdate = true;
  return g;
}

const smoothstep = (a: number, b: number, x: number) => {
  const k = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return k * k * (3 - 2 * k);
};

/** Bakes a soft light falloff into vertex colours: `f(x, y)` over the plane's own coordinates, 1 for full light. */
function shade(g: BufferGeometry, f: (x: number, y: number) => number) {
  const p = g.attributes.position!;
  const c = new Float32Array(p.count * 3);
  for (let i = 0; i < p.count; i++) {
    const v = f(p.getX(i), p.getY(i));
    c[i * 3] = v;
    c[i * 3 + 1] = v;
    c[i * 3 + 2] = v;
  }
  g.setAttribute('color', new BufferAttribute(c, 3));
}

function instances(geometry: BufferGeometry, material: Material, at: Vector3[], rotY = 0, scale = 1) {
  const inst = new InstancedMesh(geometry, material, at.length);
  const m = new Matrix4();
  at.forEach((p, i) => {
    m.makeRotationY(rotY);
    m.scale(new Vector3(scale, scale, scale));
    m.setPosition(p);
    inst.setMatrixAt(i, m);
  });
  inst.instanceMatrix.needsUpdate = true;
  inst.computeBoundingSphere();
  inst.frustumCulled = false;
  return inst;
}

export interface Corridor {
  group: Group;
  dispose(): void;
}

export function buildCorridor(m: Mats, rooms: number): Corridor {
  const group = new Group();
  const owned: { dispose(): void }[] = [];
  const keep = <T extends { dispose(): void }>(x: T): T => {
    owned.push(x);
    return x;
  };
  const tex = (t: Texture, ...rest: Texture[]) => {
    t.wrapS = t.wrapT = RepeatWrapping;
    keep(t);
    rest.forEach(keep);
    return t;
  };

  // Walls: satin paint over a normal-less bump of seams.
  const wallTex = wallPanelMaps();
  tex(wallTex.map, wallTex.bump);
  const wallMat = keep(
    new MeshPhysicalMaterial({
      color: '#ffffff',
      map: wallTex.map,
      vertexColors: true,
      bumpMap: wallTex.bump,
      bumpScale: 2.2,
      roughness: 0.42,
      metalness: 0,
      clearcoat: 0.25,
      clearcoatRoughness: 0.5,
      envMapIntensity: 0.9,
    }),
  );
  for (const sx of [-1, 1]) {
    const g = scaleUV(new PlaneGeometry(LEN, CEIL - FLOOR, 1, 8), LEN / 1.5, (CEIL - FLOOR) / 1.65);
    shade(g, (_x, y) => 0.8 + 0.2 * smoothstep(0, 0.35, (y + (CEIL - FLOOR) / 2) / (CEIL - FLOOR)) - 0.07 * smoothstep(0.8, 1, (y + (CEIL - FLOOR) / 2) / (CEIL - FLOOR)));
    keep(g);
    const wall = new Mesh(g, wallMat);
    wall.rotation.y = sx * (Math.PI / 2);
    wall.position.set(-sx * HALF, (CEIL + FLOOR) / 2, ZC);
    group.add(wall);
  }

  // Ceiling.
  const ceilMat = keep(new MeshStandardMaterial({ color: '#f3f5f7', map: wallTex.map, bumpMap: wallTex.bump, bumpScale: 1.6, roughness: 0.7, envMapIntensity: 0.8 }));
  const ceilG = keep(scaleUV(new PlaneGeometry(HALF * 2, LEN), (HALF * 2) / 1.5, LEN / 1.65));
  const ceil = new Mesh(ceilG, ceilMat);
  ceil.rotation.x = Math.PI / 2;
  ceil.position.set(0, CEIL, ZC);
  group.add(ceil);

  // Floor: poured resin, a little glossy, joints every 3 m, mottled roughness.
  const fl = floorMaps();
  tex(fl.map, fl.rough);
  const floorMat = keep(
    new MeshPhysicalMaterial({
      color: '#ffffff',
      map: fl.map,
      vertexColors: true,
      roughnessMap: fl.rough,
      roughness: 1,
      metalness: 0.05,
      clearcoat: 0.8,
      clearcoatRoughness: 0.14,
      envMapIntensity: 1.25,
    }),
  );
  const floorG = scaleUV(new PlaneGeometry(HALF * 2, LEN, 8, 1), (HALF * 2) / 3, LEN / 3);
  shade(floorG, (x) => 0.84 + 0.16 * (1 - smoothstep(0.35, 1, Math.abs(x) / HALF)));
  keep(floorG);
  const floor = new Mesh(floorG, floorMat);
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(0, FLOOR, ZC);
  group.add(floor);

  // Floor edge lights and kick plates.
  for (const sx of [-1, 1]) {
    const strip = new Mesh(keep(new BoxGeometry(0.02, 0.006, LEN)), m.teal);
    strip.position.set(sx * 2.47, FLOOR + 0.003, ZC);
    group.add(strip);
    const kick = new Mesh(keep(new BoxGeometry(0.03, 0.12, LEN)), m.graphite);
    kick.position.set(sx * (HALF - 0.015), FLOOR + 0.06, ZC);
    group.add(kick);
    const rail = new Mesh(keep(new CylinderGeometry(0.022, 0.022, LEN, 20)), m.titanium);
    rail.rotation.x = Math.PI / 2;
    rail.position.set(sx * 2.47, -0.3, ZC);
    group.add(rail);
  }
  const bracketG = keep(new BoxGeometry(0.07, 0.03, 0.03));
  const brackets: Vector3[] = [];
  for (let z = Z_BACK + 0.75; z < Z_FRONT; z += 1.5) for (const sx of [-1, 1]) brackets.push(new Vector3(sx * 2.54, -0.3, z));
  group.add(instances(bracketG, m.aluminium, brackets));

  // Ribs: a U of three bars every 3 m, brushed metal.
  const ribParts = [
    new BoxGeometry(0.14, CEIL - FLOOR, 0.14).translate(-HALF + 0.07, (CEIL + FLOOR) / 2, 0),
    new BoxGeometry(0.14, CEIL - FLOOR, 0.14).translate(HALF - 0.07, (CEIL + FLOOR) / 2, 0),
    new BoxGeometry(HALF * 2, 0.14, 0.14).translate(0, CEIL - 0.07, 0),
  ];
  const ribG = keep(mergeGeometries(ribParts)!);
  ribParts.forEach((p) => p.dispose());
  const ribs: Vector3[] = [];
  for (let z = Math.ceil(Z_BACK / 3) * 3; z <= Z_FRONT; z += 3) ribs.push(new Vector3(0, 0, z));
  group.add(instances(ribG, m.titanium, ribs));

  // Ceiling light panels between the ribs, in a metal bezel; and a soft glow spill on the wall below each.
  const panelAt: Vector3[] = [];
  const bezelAt: Vector3[] = [];
  for (let z = Math.ceil(Z_BACK / 3) * 3 + 1.5; z < Z_FRONT; z += 3) {
    panelAt.push(new Vector3(0, CEIL - 0.04, z));
    bezelAt.push(new Vector3(0, CEIL - 0.02, z));
  }
  const panelMat = keep(new MeshStandardMaterial({ color: '#ffffff', emissive: new Color('#ffffff'), emissiveIntensity: 2.2, roughness: 0.6 }));
  group.add(instances(keep(new BoxGeometry(0.58, 0.012, 1.8)), panelMat, panelAt));
  group.add(instances(keep(new BoxGeometry(0.7, 0.04, 1.92)), m.aluminium, bezelAt));

  // Portals: jambs and a lintel in satin white, an emissive teal edge round the opening on both faces.
  const frameParts = [
    new BoxGeometry(HALF - OPEN_X, CEIL - FLOOR, 0.16).translate(-(HALF + OPEN_X) / 2, (CEIL + FLOOR) / 2, 0),
    new BoxGeometry(HALF - OPEN_X, CEIL - FLOOR, 0.16).translate((HALF + OPEN_X) / 2, (CEIL + FLOOR) / 2, 0),
    new BoxGeometry(OPEN_X * 2, CEIL - OPEN_TOP, 0.16).translate(0, (CEIL + OPEN_TOP) / 2, 0),
  ];
  const frameG = keep(mergeGeometries(frameParts)!);
  frameParts.forEach((p) => p.dispose());
  const edgeParts: BoxGeometry[] = [];
  const height = OPEN_TOP - FLOOR;
  for (const fz of [-0.0815, 0.0815]) {
    edgeParts.push(new BoxGeometry(0.028, height, 0.004).translate(-OPEN_X - 0.014, (OPEN_TOP + FLOOR) / 2, fz));
    edgeParts.push(new BoxGeometry(0.028, height, 0.004).translate(OPEN_X + 0.014, (OPEN_TOP + FLOOR) / 2, fz));
    edgeParts.push(new BoxGeometry(OPEN_X * 2 + 0.056, 0.028, 0.004).translate(0, OPEN_TOP + 0.014, fz));
  }
  const edgeG = keep(mergeGeometries(edgeParts)!);
  edgeParts.forEach((p) => p.dispose());
  const portals: Vector3[] = [];
  for (let k = -1; k < rooms; k++) portals.push(new Vector3(0, 0, -(k * ROOM_SPACING + ROOM_SPACING / 2)));
  const frameMat = keep(new MeshStandardMaterial({ color: '#f4f6f7', roughness: 0.45, envMapIntensity: 0.9 }));
  group.add(instances(frameG, frameMat, portals));
  group.add(instances(edgeG, m.teal, portals));

  // Plinths: graphite body, brushed top, teal band, and soft contact shadows on the floor and on the top.
  const spots = Array.from({ length: rooms }, (_, k) => plinthAt(k));
  const plinthMat = keep(
    new MeshPhysicalMaterial({ color: '#1a1f24', metalness: 0.35, roughness: 0.34, clearcoat: 0.6, clearcoatRoughness: 0.2, envMapIntensity: 1 }),
  );
  const body = new CylinderGeometry(0.46, 0.46, 0.6, 72);
  keep(body);
  group.add(instances(body, plinthMat, spots.map((p) => new Vector3(p.x, FLOOR + 0.3, p.z))));
  const top = keep(new CylinderGeometry(0.455, 0.455, 0.012, 72));
  group.add(instances(top, m.satin, spots.map((p) => new Vector3(p.x, PLINTH_TOP - 0.006, p.z))));
  const band = keep(new TorusGeometry(0.4615, 0.0045, 8, 96));
  band.rotateX(Math.PI / 2);
  group.add(instances(band, m.teal, spots.map((p) => new Vector3(p.x, PLINTH_TOP - 0.03, p.z))));
  const foot = keep(new CylinderGeometry(0.435, 0.435, 0.05, 72));
  group.add(instances(foot, m.dark, spots.map((p) => new Vector3(p.x, FLOOR + 0.025, p.z))));
  const disc = shadowDisc();
  keep(disc);
  const shadowMat = keep(new MeshBasicMaterial({ map: disc, color: '#0b1218', transparent: true, opacity: 0.5, depthWrite: false, side: DoubleSide }));
  const sg = keep(new CircleGeometry(0.95, 48));
  sg.rotateX(-Math.PI / 2);
  group.add(instances(sg, shadowMat, spots.map((p) => new Vector3(p.x, FLOOR + 0.002, p.z))));
  const topShadowMat = keep(new MeshBasicMaterial({ map: disc, color: '#0b1218', transparent: true, opacity: 0.55, depthWrite: false }));
  const tg = keep(new CircleGeometry(0.42, 40));
  tg.rotateX(-Math.PI / 2);
  group.add(instances(tg, topShadowMat, spots.map((p) => new Vector3(p.x, PLINTH_TOP + 0.002, p.z))));

  return {
    group,
    dispose() {
      for (const o of owned) o.dispose();
    },
  };
}
