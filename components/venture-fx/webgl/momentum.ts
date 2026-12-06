/**
 * The momentum field: a lazily imported three.js effect (see mount.ts). Objects float in a shallow box the size of
 * the section; the visitor can click them (an impulse at the point struck, so they spin), drag them (a critically
 * damped spring to the hand) and throw them (the hand's velocity on release); they collide with each other, the walls
 * and, with a fine pointer, the cursor itself, which shoves what it passes. Physics is `momentum-math.ts`.
 *
 * On touch a drag that starts on an object holds the page still (a non-passive touchstart is cancelled only when the
 * finger lands on an object); anywhere else the page scrolls as usual. The loop rests once everything is still and
 * nothing is in hand (unless `float` keeps them bobbing), and wakes on the next pointer event.
 */
import {
  ACESFilmicToneMapping,
  BoxGeometry,
  CapsuleGeometry,
  Color,
  ConeGeometry,
  CylinderGeometry,
  DirectionalLight,
  DodecahedronGeometry,
  HemisphereLight,
  IcosahedronGeometry,
  Mesh,
  MeshPhysicalMaterial,
  OctahedronGeometry,
  PerspectiveCamera,
  PMREMGenerator,
  Raycaster,
  Scene,
  SphereGeometry,
  SRGBColorSpace,
  TetrahedronGeometry,
  Texture,
  TorusGeometry,
  TorusKnotGeometry,
  Vector2,
  WebGLRenderer,
} from 'three';
import type { BufferGeometry } from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { mulberry32 } from '@/lib/core/rng';
import { loadImage } from './load-image';
import type { EffectContext, WebglEffect } from './mount';
import { applyImpulse, DEFAULT_WORLD, makeBody, scatter, step, throwVelocity, wakeAll } from './momentum-math';
import type { Body, Drag, Pointer, WorldOptions } from './momentum-math';

export type MomentumShape =
  | 'sphere'
  | 'box'
  | 'torus'
  | 'torusKnot'
  | 'icosahedron'
  | 'octahedron'
  | 'dodecahedron'
  | 'tetrahedron'
  | 'cylinder'
  | 'cone'
  | 'capsule';

export interface MomentumBodySpec {
  shape: MomentumShape;
  /** Display-space rgb. */
  color: [number, number, number];
  /** Same-origin picture wrapped round the object. */
  texture?: string | undefined;
  /** Radius as a fraction of the field's smaller half-extent. */
  size: number;
  metalness: number;
  roughness: number;
  clearcoat: number;
}

export interface MomentumParams {
  bodies: MomentumBodySpec[];
  /** 0 floats, 1 falls like a dropped object. */
  gravity: number;
  /** Pull back toward each body's home, 1/s^2. */
  tether: number;
  restitution: number;
  drag: number;
  /** Bob amplitude as a fraction of the field's height (0 = still at rest, and the loop rests). */
  float: number;
  /** The cursor shoves objects it passes (fine pointers only). */
  pointerForce: boolean;
  lights: { sky: [number, number, number]; ground: [number, number, number]; key: [number, number, number]; intensity: number };
  /** Reflections from a neutral studio environment (makes metals read as metal). */
  environment: boolean;
  seed: number;
  finePointer: boolean;
  /** Called when a body is tapped or clicked without being dragged. */
  onTap: (index: number) => void;
}

/** World height visible at z = 0, in units. */
const FIELD_H = 6;
const FOV = 35;
const DEPTH = 1.6;
/** Camera distance that shows FIELD_H at z = 0. */
const CAM_Z = FIELD_H / 2 / Math.tan((FOV * Math.PI) / 360);
/**
 * The walls stand where the front of the box still meets the frame edge, so an object pushed to a wall near the
 * camera stays in view instead of being cut by the section edge.
 */
const WALL = (CAM_Z - DEPTH) / CAM_Z;

function geometryFor(shape: MomentumShape): BufferGeometry {
  // Each shape fits (about) inside a unit sphere, the collision radius.
  switch (shape) {
    case 'box':
      return new BoxGeometry(1.2, 1.2, 1.2, 2, 2, 2);
    case 'torus':
      return new TorusGeometry(0.68, 0.3, 24, 64);
    case 'torusKnot':
      return new TorusKnotGeometry(0.58, 0.2, 128, 20);
    case 'icosahedron':
      return new IcosahedronGeometry(1, 0);
    case 'octahedron':
      return new OctahedronGeometry(1, 0);
    case 'dodecahedron':
      return new DodecahedronGeometry(1, 0);
    case 'tetrahedron':
      return new TetrahedronGeometry(1.1, 0);
    case 'cylinder':
      return new CylinderGeometry(0.7, 0.7, 1.3, 40, 1);
    case 'cone':
      return new ConeGeometry(0.8, 1.5, 40, 1);
    case 'capsule':
      return new CapsuleGeometry(0.5, 0.9, 8, 24);
    case 'sphere':
    default:
      return new SphereGeometry(1, 48, 32);
  }
}

export async function create(ctx: EffectContext<MomentumParams>): Promise<WebglEffect> {
  const { canvas, host, params, wake } = ctx;
  const textures = await Promise.all(
    params.bodies.map(async (b) => {
      if (!b.texture) return null;
      const t = new Texture(await loadImage(b.texture));
      t.colorSpace = SRGBColorSpace;
      t.needsUpdate = true;
      return t;
    }),
  );

  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
  renderer.setClearColor(0x000000, 0);
  renderer.toneMapping = ACESFilmicToneMapping;
  renderer.outputColorSpace = SRGBColorSpace;

  const scene = new Scene();
  let envTex: Texture | null = null;
  if (params.environment) {
    const pmrem = new PMREMGenerator(renderer);
    const room = new RoomEnvironment();
    envTex = pmrem.fromScene(room, 0.04).texture;
    scene.environment = envTex;
    room.dispose();
    pmrem.dispose();
  }
  const rgb = (c: [number, number, number]) => new Color().setRGB(c[0], c[1], c[2], SRGBColorSpace);
  const hemi = new HemisphereLight(rgb(params.lights.sky), rgb(params.lights.ground), 0.9 * params.lights.intensity);
  const key = new DirectionalLight(rgb(params.lights.key), 2.2 * params.lights.intensity);
  key.position.set(-3, 5, 6);
  const rim = new DirectionalLight(rgb(params.lights.sky), 1.1 * params.lights.intensity);
  rim.position.set(4, -2, -3);
  scene.add(hemi, key, rim);

  const camera = new PerspectiveCamera(FOV, 1, 0.1, 100);
  camera.position.set(0, 0, CAM_Z);

  const geometries = new Map<MomentumShape, BufferGeometry>();
  const materials: MeshPhysicalMaterial[] = [];
  const meshes: Mesh[] = [];
  for (let i = 0; i < params.bodies.length; i++) {
    const spec = params.bodies[i]!;
    let g = geometries.get(spec.shape);
    if (!g) {
      g = geometryFor(spec.shape);
      geometries.set(spec.shape, g);
    }
    const mat = new MeshPhysicalMaterial({
      color: rgb(spec.color),
      metalness: spec.metalness,
      roughness: spec.roughness,
      clearcoat: spec.clearcoat,
      clearcoatRoughness: 0.2,
      map: textures[i] ?? null,
    });
    materials.push(mat);
    const mesh = new Mesh(g, mat);
    mesh.userData.index = i;
    meshes.push(mesh);
    scene.add(mesh);
  }

  const world: WorldOptions = {
    ...DEFAULT_WORLD,
    gravity: { x: 0, y: -params.gravity * 19.6, z: 0 },
    tether: params.tether,
    drag: params.drag,
    restitution: params.restitution,
    bounds: { x: (FIELD_H / 2) * WALL, y: (FIELD_H / 2) * WALL, z: DEPTH },
  };
  const bodies: Body[] = params.bodies.map(() => makeBody(0, 0, 0, 0.5));
  /** Homes as fractions of each axis's free travel, so a resize keeps the composition. */
  let fractions: Array<{ x: number; y: number; z: number }> = [];

  const layout = (first: boolean) => {
    const half = Math.min(world.bounds.x, world.bounds.y);
    bodies.forEach((b, i) => {
      const r = Math.max(0.08, params.bodies[i]!.size * half);
      b.m = (r * r * r) / (half * half * half) + 0.05;
      b.r = r;
      meshes[i]!.scale.setScalar(r);
    });
    if (first) {
      const spots = scatter(
        bodies.map((b) => b.r),
        world.bounds,
        mulberry32(params.seed),
      );
      fractions = spots.map((s, i) => {
        const b = bodies[i]!;
        const fx = s.x / Math.max(1e-6, world.bounds.x - b.r);
        const fy = s.y / Math.max(1e-6, world.bounds.y - b.r);
        const fz = s.z / Math.max(1e-6, world.bounds.z - b.r);
        return { x: fx, y: fy, z: fz };
      });
    }
    bodies.forEach((b, i) => {
      const f = fractions[i]!;
      const hx = f.x * Math.max(0, world.bounds.x - b.r);
      const hy = f.y * Math.max(0, world.bounds.y - b.r);
      const hz = f.z * Math.max(0, world.bounds.z - b.r);
      if (first) {
        b.x = hx;
        // Start a little above home with a lazy spin, so the field settles into place on arrival.
        b.y = hy + (params.gravity > 0 ? 0 : 0.6);
        b.z = hz;
        b.wx = (i % 3) - 1;
        b.wy = ((i + 1) % 3) - 1;
      } else {
        b.x = Math.max(-world.bounds.x + b.r, Math.min(world.bounds.x - b.r, b.x));
        b.y = Math.max(-world.bounds.y + b.r, Math.min(world.bounds.y - b.r, b.y));
      }
      b.hx = hx;
      b.hy = hy;
      b.hz = hz;
    });
  };

  // Input.
  const raycaster = new Raycaster();
  const ndc = new Vector2();
  const drag: Drag = { index: -1, tx: 0, ty: 0, tz: 0 };
  const pointer: Pointer = { active: false, x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, r: 0.35 };
  const samples: Array<{ t: number; x: number; y: number; z: number }> = [];
  let pointerSeen = -10;
  let press: { id: number; t: number; x: number; y: number; index: number; px: number; py: number; pz: number } | null = null;
  let offX = 0;
  let offY = 0;

  const toNdc = (clientX: number, clientY: number) => {
    const r = host.getBoundingClientRect();
    ndc.set(((clientX - r.left) / r.width) * 2 - 1, -((clientY - r.top) / r.height) * 2 + 1);
    raycaster.setFromCamera(ndc, camera);
  };
  const pick = (clientX: number, clientY: number) => {
    toNdc(clientX, clientY);
    const hit = raycaster.intersectObjects(meshes, false)[0];
    return hit ? { index: hit.object.userData.index as number, point: hit.point } : null;
  };
  /** Where the current ray meets the plane z = `z`. */
  const onPlane = (z: number) => {
    const o = raycaster.ray.origin;
    const d = raycaster.ray.direction;
    const t = Math.abs(d.z) < 1e-6 ? 0 : (z - o.z) / d.z;
    return { x: o.x + d.x * t, y: o.y + d.y * t };
  };
  const now = () => performance.now() / 1000;

  const onTouchStart = (e: TouchEvent) => {
    const t = e.touches[0];
    if (e.touches.length === 1 && t && pick(t.clientX, t.clientY)) e.preventDefault();
  };
  const onDown = (e: PointerEvent) => {
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    const hit = pick(e.clientX, e.clientY);
    if (!hit) {
      press = { id: e.pointerId, t: now(), x: e.clientX, y: e.clientY, index: -1, px: 0, py: 0, pz: 0 };
      return;
    }
    const b = bodies[hit.index]!;
    press = { id: e.pointerId, t: now(), x: e.clientX, y: e.clientY, index: hit.index, px: hit.point.x, py: hit.point.y, pz: hit.point.z };
    drag.index = hit.index;
    const p = onPlane(b.z);
    offX = b.x - p.x;
    offY = b.y - p.y;
    drag.tx = b.x;
    drag.ty = b.y;
    drag.tz = b.z;
    samples.length = 0;
    samples.push({ t: now(), x: b.x, y: b.y, z: b.z });
    host.setPointerCapture(e.pointerId);
    host.classList.add('vfx-is-dragging');
    wakeAll(bodies);
    wake();
  };
  const onMove = (e: PointerEvent) => {
    if (drag.index >= 0 && press && e.pointerId === press.id) {
      toNdc(e.clientX, e.clientY);
      const b = bodies[drag.index]!;
      const p = onPlane(b.z);
      drag.tx = Math.max(-world.bounds.x + b.r, Math.min(world.bounds.x - b.r, p.x + offX));
      drag.ty = Math.max(-world.bounds.y + b.r, Math.min(world.bounds.y - b.r, p.y + offY));
      samples.push({ t: now(), x: drag.tx, y: drag.ty, z: drag.tz });
      if (samples.length > 12) samples.shift();
      wake();
      return;
    }
    if (e.pointerType !== 'mouse' || !params.finePointer) return;
    const hit = pick(e.clientX, e.clientY);
    host.style.cursor = hit ? 'grab' : '';
    if (!params.pointerForce) return;
    const p = onPlane(0);
    const t = now();
    const dt = Math.max(1 / 240, t - pointerSeen);
    if (t - pointerSeen < 0.2) {
      pointer.vx = (p.x - pointer.x) / dt;
      pointer.vy = (p.y - pointer.y) / dt;
    } else {
      pointer.vx = 0;
      pointer.vy = 0;
    }
    pointer.x = p.x;
    pointer.y = p.y;
    pointer.active = true;
    pointerSeen = t;
    wakeAll(bodies);
    wake();
  };
  const onUp = (e: PointerEvent) => {
    if (!press || e.pointerId !== press.id) return;
    const t = now();
    const moved = Math.hypot(e.clientX - press.x, e.clientY - press.y);
    const tap = e.type !== 'pointercancel' && moved < 6 && t - press.t < 0.3;
    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
    host.classList.remove('vfx-is-dragging');
    if (press.index >= 0) {
      const b = bodies[press.index]!;
      if (tap) {
        // A strike: push along the line of sight from the point struck, with a lift, so it spins away.
        const d = raycaster.ray.direction;
        const j = b.m * 6;
        applyImpulse(b, d.x * j, d.y * j + b.m * 2.5, d.z * j * 0.4, press.px, press.py, press.pz);
        params.onTap(press.index);
      } else {
        const v = throwVelocity(samples, t);
        b.vx = v.x;
        b.vy = v.y;
        b.vz = v.z;
        // A throw from off-centre spins it a little, the way a hand would.
        b.wz += -v.x * 0.6 / Math.max(0.2, b.r);
        b.wx += v.y * 0.6 / Math.max(0.2, b.r);
      }
    } else if (tap) {
      // A tap on empty space: a ripple that pushes nearby objects away.
      toNdc(e.clientX, e.clientY);
      const p = onPlane(0);
      for (const b of bodies) {
        const dx = b.x - p.x;
        const dy = b.y - p.y;
        const d = Math.hypot(dx, dy);
        if (d > 2.2 || d < 1e-6) continue;
        const k = (1 - d / 2.2) * b.m * 5;
        applyImpulse(b, (dx / d) * k, (dy / d) * k, 0);
      }
    }
    drag.index = -1;
    press = null;
    wakeAll(bodies);
    wake();
  };
  const onLeave = () => {
    pointer.active = false;
    host.style.cursor = '';
  };

  host.addEventListener('touchstart', onTouchStart, { passive: false });
  host.addEventListener('pointerdown', onDown);
  host.addEventListener('pointermove', onMove);
  host.addEventListener('pointerup', onUp);
  host.addEventListener('pointercancel', onUp);
  host.addEventListener('pointerleave', onLeave);

  let quiet = 0;
  let laidOut = false;

  return {
    renderer,
    resize(width, height, pixelRatio) {
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      const aspect = width / height;
      camera.aspect = aspect;
      camera.updateProjectionMatrix();
      world.bounds.x = (FIELD_H / 2) * aspect * WALL;
      world.bounds.y = (FIELD_H / 2) * WALL;
      layout(!laidOut);
      laidOut = true;
    },
    frame(time, dt) {
      if (pointer.active && now() - pointerSeen > 0.12) pointer.active = false;
      if (params.float > 0) {
        const amp = params.float * FIELD_H * 0.5;
        bodies.forEach((b, i) => {
          const f = fractions[i]!;
          b.hy = f.y * Math.max(0, world.bounds.y - b.r) + Math.sin(time * 0.7 + i * 1.7) * amp;
        });
      }
      const energy = step(bodies, dt, world, drag.index >= 0 ? drag : null, pointer.active ? pointer : null);
      for (let i = 0; i < bodies.length; i++) {
        const b = bodies[i]!;
        const m = meshes[i]!;
        m.position.set(b.x, b.y, b.z);
        m.quaternion.set(b.qx, b.qy, b.qz, b.qw);
      }
      renderer.render(scene, camera);
      const still = energy < 2e-4 && drag.index < 0 && !pointer.active && params.float === 0;
      quiet = still ? quiet + dt : 0;
      return quiet < 0.6;
    },
    dispose() {
      host.removeEventListener('touchstart', onTouchStart);
      host.removeEventListener('pointerdown', onDown);
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerup', onUp);
      host.removeEventListener('pointercancel', onUp);
      host.removeEventListener('pointerleave', onLeave);
      host.classList.remove('vfx-is-dragging');
      host.style.cursor = '';
      geometries.forEach((g) => g.dispose());
      materials.forEach((m) => m.dispose());
      textures.forEach((t) => t?.dispose());
      envTex?.dispose();
    },
  };
}
