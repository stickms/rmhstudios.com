/**
 * The arena: a round floor with a low-poly fly built from primitives (no model files), a sugar drop, the looming
 * shadow, and a camera that follows the fly or shows the whole arena. three.js is imported only when the reader starts
 * the simulator; where WebGL is missing or the device is weak (`isLowEndCapability`), the same scene is drawn top-down
 * on a 2D canvas.
 *
 * Body poses arrive with each brain frame (about 15 a second, in brain time); the loop draws every display frame by
 * interpolating between the last two poses, so the legs move smoothly whatever the brain's speed. Cost: one draw of
 * ~40 meshes per frame at a device pixel ratio held to `gameSurfaceDpr()` (2 at most, 1.5 on a weak device), nothing
 * allocated per frame. The loop runs only while the simulation runs and the arena is on screen; paused, a new pose
 * draws one frame. Under Still the camera never drifts.
 */
import { lerp } from '@/lib/core/math';
import { gameSurfaceDpr } from '@/lib/display-scale';
import { isLowEndCapability } from '@/lib/low-end';
import { CONTROLLER, LEG_HIPS, footTarget, knee, loomProgress } from '@/lib/adaptive-intelligence/fly/body';
import type { FlyState, Vec3, World } from '@/lib/adaptive-intelligence/fly/body';
import type { BufferGeometry, Material } from 'three';

export type ArenaView = 'follow' | 'arena';

/** What one pose carries from the world. */
export interface Pose {
  fly: FlyState;
  drop: { x: number; y: number; amount: number } | null;
  loom: number;
  loomX: number;
  loomY: number;
}

export function poseOf(w: World, loomAt: { x: number; y: number }): Pose {
  return {
    fly: { ...w.fly },
    drop: w.drop ? { ...w.drop } : null,
    loom: w.loomStart === null ? 0 : loomProgress(w),
    loomX: loomAt.x,
    loomY: loomAt.y,
  };
}

const lerpAngle = (a: number, b: number, t: number) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * t;

function blend(out: Pose, a: Pose, b: Pose, t: number): void {
  const f = out.fly;
  f.x = lerp(a.fly.x, b.fly.x, t);
  f.y = lerp(a.fly.y, b.fly.y, t);
  f.z = lerp(a.fly.z, b.fly.z, t);
  f.heading = lerpAngle(a.fly.heading, b.fly.heading, t);
  f.speed = lerp(a.fly.speed, b.fly.speed, t);
  f.phase = lerp(a.fly.phase, b.fly.phase, t);
  f.groomPhase = lerp(a.fly.groomPhase, b.fly.groomPhase, t);
  f.proboscis = lerp(a.fly.proboscis, b.fly.proboscis, t);
  f.behaviour = b.fly.behaviour;
  f.turn = b.fly.turn;
  f.jumpT = b.fly.jumpT;
  f.jumpDir = b.fly.jumpDir;
  out.drop = b.drop;
  out.loom = lerp(a.loom, b.loom, t);
  out.loomX = b.loomX;
  out.loomY = b.loomY;
}

interface Painter {
  draw(p: Pose, view: ArenaView, time: number, still: boolean): void;
  resize(w: number, h: number, dpr: number): void;
  /** floor point under a canvas point, mm, or null */
  pick(px: number, py: number, p: Pose, view: ArenaView): { x: number; y: number } | null;
  dispose(): void;
}

/* ── three.js painter ───────────────────────────────────────────────────── */

async function threePainter(canvas: HTMLCanvasElement): Promise<Painter> {
  const THREE = await import('three');
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false, powerPreference: 'low-power' });
  renderer.setClearColor(0x000000, 1);
  const scene = new THREE.Scene();
  scene.fog = new THREE.Fog(0x000000, 40, 110);
  const camera = new THREE.PerspectiveCamera(38, 1, 0.1, 400);

  scene.add(new THREE.HemisphereLight(0xdfe6ff, 0x1a1410, 1.1));
  const sun = new THREE.DirectionalLight(0xffffff, 1.6);
  sun.position.set(-20, 40, 18);
  scene.add(sun);

  // world (x, y, z-up) -> three (x, z, -y)
  const R = CONTROLLER.arenaRadius;
  const floor = new THREE.Mesh(
    new THREE.CircleGeometry(R, 96),
    new THREE.MeshStandardMaterial({ color: 0x1c1c1e, roughness: 0.95 }),
  );
  floor.rotation.x = -Math.PI / 2;
  scene.add(floor);
  const ringMat = new THREE.LineBasicMaterial({ color: 0x3a3a3c });
  for (let r = 4; r < R; r += 4) {
    const pts: InstanceType<typeof THREE.Vector3>[] = [];
    for (let k = 0; k <= 96; k++) {
      const a = (k / 96) * Math.PI * 2;
      pts.push(new THREE.Vector3(Math.cos(a) * r, 0.01, Math.sin(a) * r));
    }
    scene.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), ringMat));
  }
  const rim = new THREE.Mesh(
    new THREE.TorusGeometry(R, 0.18, 8, 128),
    new THREE.MeshStandardMaterial({ color: 0x2997ff, emissive: 0x0a3a6a, roughness: 0.4 }),
  );
  rim.rotation.x = Math.PI / 2;
  rim.position.y = 0.18;
  scene.add(rim);

  // the fly
  const fly = new THREE.Group();
  scene.add(fly);
  const flat = (color: number, extra: Record<string, unknown> = {}) =>
    new THREE.MeshStandardMaterial({ color, flatShading: true, roughness: 0.7, ...extra });
  const body = (geo: BufferGeometry, mat: Material, p: Vec3, s: Vec3) => {
    const m = new THREE.Mesh(geo, mat);
    m.position.set(p[0], p[2], -p[1]);
    m.scale.set(s[0], s[2], s[1]);
    fly.add(m);
    return m;
  };
  const tan = flat(0xa47b48);
  const dark = flat(0x5a4027);
  body(new THREE.IcosahedronGeometry(0.42, 1), tan, [0.05, 0, 0.62], [1.1, 0.95, 1]);
  body(new THREE.IcosahedronGeometry(0.45, 1), dark, [-0.68, 0, 0.6], [1.5, 0.9, 0.85]);
  for (let b = 0; b < 3; b++) {
    body(new THREE.TorusGeometry(0.36, 0.05, 4, 16), flat(0x2e2015), [-0.45 - b * 0.28, 0, 0.6], [0.35, 1.05, 1.05]).rotation.y =
      Math.PI / 2;
  }
  body(new THREE.IcosahedronGeometry(0.3, 1), tan, [0.55, 0, 0.74], [0.9, 1.1, 0.95]);
  const eye = flat(0xb3261e, { roughness: 0.35 });
  body(new THREE.IcosahedronGeometry(0.17, 1), eye, [0.6, 0.2, 0.77], [0.9, 0.8, 1.2]);
  body(new THREE.IcosahedronGeometry(0.17, 1), eye, [0.6, -0.2, 0.77], [0.9, 0.8, 1.2]);
  const antGeo = new THREE.ConeGeometry(0.04, 0.22, 5);
  for (const s of [1, -1]) {
    const a = body(antGeo, dark, [0.78, 0.07 * s, 0.86], [1, 1, 1]);
    a.rotation.set(0, 0, -0.9);
  }
  // proboscis: a unit cylinder from the head downward, scaled by extension
  const probGeo = new THREE.CylinderGeometry(0.05, 0.07, 1, 6);
  probGeo.translate(0, -0.5, 0);
  const proboscis = new THREE.Mesh(probGeo, dark);
  proboscis.position.set(0.66, 0.55, 0);
  proboscis.rotation.z = 0.5;
  fly.add(proboscis);
  // wings
  const wingShape = new THREE.Shape();
  wingShape.absellipse(0, 0, 0.95, 0.3, 0, Math.PI * 2, false, 0);
  const wingGeo = new THREE.ShapeGeometry(wingShape, 16);
  wingGeo.rotateX(-Math.PI / 2);
  wingGeo.translate(-0.95, 0, 0);
  const wingMat = new THREE.MeshStandardMaterial({
    color: 0xc8d2e0,
    transparent: true,
    opacity: 0.38,
    side: THREE.DoubleSide,
    depthWrite: false,
    roughness: 0.2,
  });
  const wings = [1, -1].map((s) => {
    const w = new THREE.Mesh(wingGeo, wingMat);
    w.position.set(0.1, 0.98, -0.15 * s);
    fly.add(w);
    return w;
  });
  // legs: a femur and a tibia per leg, placed between joint points each frame
  const segGeo = new THREE.CylinderGeometry(0.035, 0.03, 1, 5);
  segGeo.translate(0, 0.5, 0);
  const legMat = flat(0x6b4b2c);
  const segs = Array.from({ length: 12 }, () => {
    const m = new THREE.Mesh(segGeo, legMat);
    fly.add(m);
    return m;
  });
  const shadow = new THREE.Mesh(
    new THREE.CircleGeometry(1.4, 24),
    new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.45, depthWrite: false }),
  );
  shadow.rotation.x = -Math.PI / 2;
  shadow.scale.set(1.3, 0.8, 1);
  scene.add(shadow);

  const drop = new THREE.Mesh(
    new THREE.SphereGeometry(1, 24, 16, 0, Math.PI * 2, 0, Math.PI / 2),
    new THREE.MeshStandardMaterial({ color: 0xffcf7a, roughness: 0.15, metalness: 0, transparent: true, opacity: 0.82 }),
  );
  scene.add(drop);
  const loom = new THREE.Mesh(
    new THREE.CircleGeometry(1, 48),
    new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0, depthWrite: false }),
  );
  loom.rotation.x = -Math.PI / 2;
  loom.position.y = 0.02;
  scene.add(loom);

  const up = new THREE.Vector3(0, 1, 0);
  const va = new THREE.Vector3();
  const vb = new THREE.Vector3();
  const dir = new THREE.Vector3();
  const camTarget = new THREE.Vector3();
  const raycaster = new THREE.Raycaster();
  const ndc = new THREE.Vector2();
  const plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  const hit = new THREE.Vector3();
  let camInit = false;

  const place = (m: InstanceType<typeof THREE.Mesh>, a: Vec3, b: Vec3) => {
    va.set(a[0], a[2], -a[1]);
    vb.set(b[0], b[2], -b[1]);
    dir.subVectors(vb, va);
    const len = dir.length();
    m.position.copy(va);
    m.scale.set(1, Math.max(1e-4, len), 1);
    m.quaternion.setFromUnitVectors(up, dir.divideScalar(Math.max(1e-6, len)));
  };

  const setCamera = (p: Pose, view: ArenaView, time: number, still: boolean) => {
    const f = p.fly;
    if (view === 'arena') {
      camTarget.set(0, 0, 0);
      const az = still ? 0.7 : 0.7 + time * 0.00004;
      camera.position.set(Math.cos(az) * 46, 44, Math.sin(az) * 46);
    } else {
      const tx = f.x;
      const tz = -f.y;
      if (!camInit) camTarget.set(tx, 0.5, tz);
      camTarget.x += (tx - camTarget.x) * 0.12;
      camTarget.z += (tz - camTarget.z) * 0.12;
      camTarget.y = 0.5;
      const az = still ? 2.4 : 2.4 + time * 0.00005;
      camera.position.set(camTarget.x + Math.cos(az) * 11, 8.5, camTarget.z + Math.sin(az) * 11);
    }
    camInit = true;
    camera.lookAt(camTarget);
  };

  return {
    draw(p, view, time, still) {
      const f = p.fly;
      fly.position.set(f.x, f.z, -f.y);
      fly.rotation.y = f.heading;
      shadow.position.set(f.x - 0.2 * Math.cos(f.heading), 0.015, -(f.y - 0.2 * Math.sin(f.heading)));
      (shadow.material as InstanceType<typeof THREE.MeshBasicMaterial>).opacity = 0.45 / (1 + f.z * 0.6);
      for (let leg = 0; leg < 6; leg++) {
        const hip = LEG_HIPS[leg]!;
        const foot = footTarget(f, leg, f.phase, f.groomPhase);
        // standing feet sit on the floor: lift the body-frame foot by the body's own height above the floor
        const k = knee(hip, foot, leg % 2 === 0 ? 1 : -1);
        place(segs[leg * 2]!, hip, k);
        place(segs[leg * 2 + 1]!, k, foot);
      }
      proboscis.scale.y = 0.12 + f.proboscis * 0.45;
      const open = f.behaviour === 'jump' ? 1 : 0;
      wings.forEach((w, i) => {
        const s = i === 0 ? 1 : -1;
        // a wing points back from its hinge: turning it outward is a negative turn for the left (s = 1) wing
        w.rotation.y = -s * (0.18 + open * 1.1);
        w.rotation.z = -open * 0.5;
      });
      if (p.drop) {
        const r = CONTROLLER.dropRadius * Math.sqrt(p.drop.amount);
        drop.visible = true;
        drop.position.set(p.drop.x, 0, -p.drop.y);
        drop.scale.set(r, r * 0.55, r);
      } else drop.visible = false;
      if (p.loom > 0) {
        loom.visible = true;
        const r = 1.5 + 22 * p.loom * p.loom;
        loom.position.x = p.loomX;
        loom.position.z = -p.loomY;
        loom.scale.set(r, r, 1);
        (loom.material as InstanceType<typeof THREE.MeshBasicMaterial>).opacity = 0.25 + 0.5 * p.loom;
      } else loom.visible = false;
      setCamera(p, view, time, still);
      renderer.render(scene, camera);
    },
    resize(w, h, dpr) {
      renderer.setPixelRatio(dpr);
      renderer.setSize(w, h, false);
      camera.aspect = w / Math.max(1, h);
      camera.updateProjectionMatrix();
    },
    pick(px, py) {
      const rect = canvas.getBoundingClientRect();
      ndc.set(((px - rect.left) / rect.width) * 2 - 1, -((py - rect.top) / rect.height) * 2 + 1);
      raycaster.setFromCamera(ndc, camera);
      if (!raycaster.ray.intersectPlane(plane, hit)) return null;
      return { x: hit.x, y: -hit.z };
    },
    dispose() {
      scene.traverse((o) => {
        const m = o as InstanceType<typeof THREE.Mesh>;
        m.geometry?.dispose();
        const mat = m.material as InstanceType<typeof THREE.Material> | InstanceType<typeof THREE.Material>[] | undefined;
        if (Array.isArray(mat)) mat.forEach((x) => x.dispose());
        else mat?.dispose();
      });
      renderer.dispose();
    },
  };
}

/* ── 2D painter: the same scene from above ──────────────────────────────── */

function flatPainter(canvas: HTMLCanvasElement): Painter {
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('no 2d context');
  let W = 1;
  let H = 1;
  let scale = 1;
  let cx = 0;
  let cy = 0;
  const toPx = (x: number, y: number): [number, number] => [W / 2 + (x - cx) * scale, H / 2 - (y - cy) * scale];
  return {
    draw(p, view) {
      const f = p.fly;
      const R = CONTROLLER.arenaRadius;
      if (view === 'arena') {
        cx = 0;
        cy = 0;
        scale = (Math.min(W, H) / (2 * R)) * 0.92;
      } else {
        cx += (f.x - cx) * 0.15;
        cy += (f.y - cy) * 0.15;
        scale = Math.min(W, H) / 14;
      }
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.fillStyle = '#000';
      ctx.fillRect(0, 0, W, H);
      const [ox, oy] = toPx(0, 0);
      ctx.fillStyle = '#1c1c1e';
      ctx.beginPath();
      ctx.arc(ox, oy, R * scale, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = '#3a3a3c';
      ctx.lineWidth = 1;
      for (let r = 4; r < R; r += 4) {
        ctx.beginPath();
        ctx.arc(ox, oy, r * scale, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.strokeStyle = '#2997ff';
      ctx.lineWidth = Math.max(1.5, 0.3 * scale);
      ctx.beginPath();
      ctx.arc(ox, oy, R * scale, 0, Math.PI * 2);
      ctx.stroke();
      if (p.loom > 0) {
        const [lx, ly] = toPx(p.loomX, p.loomY);
        ctx.fillStyle = `rgba(0,0,0,${0.25 + 0.5 * p.loom})`;
        ctx.beginPath();
        ctx.arc(lx, ly, (1.5 + 22 * p.loom * p.loom) * scale, 0, Math.PI * 2);
        ctx.fill();
      }
      if (p.drop) {
        const [dx, dy] = toPx(p.drop.x, p.drop.y);
        ctx.fillStyle = '#ffcf7a';
        ctx.beginPath();
        ctx.arc(dx, dy, CONTROLLER.dropRadius * Math.sqrt(p.drop.amount) * scale, 0, Math.PI * 2);
        ctx.fill();
      }
      const c = Math.cos(f.heading);
      const s = Math.sin(f.heading);
      const lift = 1 + f.z * 0.08;
      const at = (b: Vec3): [number, number] => toPx(f.x + (b[0] * c - b[1] * s) * lift, f.y + (b[0] * s + b[1] * c) * lift);
      ctx.strokeStyle = '#8a6a44';
      ctx.lineWidth = Math.max(1, 0.07 * scale);
      ctx.lineCap = 'round';
      for (let leg = 0; leg < 6; leg++) {
        const hip = LEG_HIPS[leg]!;
        const foot = footTarget(f, leg, f.phase, f.groomPhase);
        const k = knee(hip, foot, leg % 2 === 0 ? 1 : -1);
        const a = at(hip);
        const b = at(k);
        const e = at(foot);
        ctx.beginPath();
        ctx.moveTo(a[0], a[1]);
        ctx.lineTo(b[0], b[1]);
        ctx.lineTo(e[0], e[1]);
        ctx.stroke();
      }
      const ell = (b: Vec3, rx: number, ry: number, color: string) => {
        const [x, y] = at(b);
        ctx.fillStyle = color;
        ctx.beginPath();
        ctx.ellipse(x, y, rx * scale * lift, ry * scale * lift, -f.heading, 0, Math.PI * 2);
        ctx.fill();
      };
      if (f.proboscis > 0.02) {
        const [a0, a1] = at([0.7, 0, 0]);
        const [b0, b1] = at([0.7 + 0.45 * f.proboscis, 0, 0]);
        ctx.strokeStyle = '#5a4027';
        ctx.lineWidth = Math.max(1.5, 0.1 * scale);
        ctx.beginPath();
        ctx.moveTo(a0, a1);
        ctx.lineTo(b0, b1);
        ctx.stroke();
      }
      ell([-0.68, 0, 0], 0.68, 0.4, '#5a4027');
      if (f.behaviour === 'jump') {
        ell([-0.4, 0.7, 0], 0.9, 0.28, 'rgba(200,210,224,0.45)');
        ell([-0.4, -0.7, 0], 0.9, 0.28, 'rgba(200,210,224,0.45)');
      } else {
        ell([-0.7, 0.18, 0], 0.9, 0.24, 'rgba(200,210,224,0.4)');
        ell([-0.7, -0.18, 0], 0.9, 0.24, 'rgba(200,210,224,0.4)');
      }
      ell([0.05, 0, 0], 0.46, 0.4, '#a47b48');
      ell([0.55, 0, 0], 0.27, 0.33, '#a47b48');
      ell([0.6, 0.2, 0], 0.15, 0.13, '#b3261e');
      ell([0.6, -0.2, 0], 0.15, 0.13, '#b3261e');
    },
    resize(w, h, dpr) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      W = canvas.width;
      H = canvas.height;
    },
    pick(px, py) {
      const rect = canvas.getBoundingClientRect();
      const x = ((px - rect.left) / rect.width) * W;
      const y = ((py - rect.top) / rect.height) * H;
      return { x: cx + (x - W / 2) / scale, y: cy - (y - H / 2) / scale };
    },
    dispose() {},
  };
}

/* ── the loop ───────────────────────────────────────────────────────────── */

export class Arena {
  private painter: Painter | null = null;
  private prev: Pose | null = null;
  private cur: Pose | null = null;
  private readonly shown: Pose;
  private prevAt = 0;
  private curAt = 0;
  private raf = 0;
  private looping = false;
  private running = false;
  private visible = true;
  private view: ArenaView = 'follow';
  private still = false;
  private ro: ResizeObserver | null = null;
  readonly flat: boolean;

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    flat: boolean,
  ) {
    this.flat = flat;
    this.shown = poseOf(
      {
        t: 0,
        fly: {
          x: 0,
          y: 0,
          heading: 0,
          z: 0,
          speed: 0,
          turn: 0,
          behaviour: 'stand',
          phase: 0,
          groomPhase: 0,
          proboscis: 0,
          jumpT: 0,
          jumpDir: 0,
        },
        drop: null,
        touchUntil: 0,
        loomStart: null,
        walking: true,
      },
      { x: 0, y: 0 },
    );
  }

  /** Make the arena's canvas inside `host` (an element React leaves empty) and pick the painter. */
  static async create(host: HTMLElement, opts: { still: boolean }): Promise<Arena> {
    const weak = isLowEndCapability();
    const make = () => {
      const c = document.createElement('canvas');
      c.className = 'fly-canvas';
      c.setAttribute('aria-hidden', 'true');
      host.appendChild(c);
      return c;
    };
    let canvas = make();
    let painter: Painter | null = null;
    if (!weak) {
      try {
        painter = await threePainter(canvas);
      } catch {
        painter = null;
        // a canvas that tried for WebGL may refuse a 2D context: start from a fresh one
        canvas.remove();
        canvas = make();
      }
    }
    const flat = !painter;
    const a = new Arena(canvas, flat);
    a.painter = painter ?? flatPainter(canvas);
    a.still = opts.still;
    a.observe(weak);
    return a;
  }

  get element(): HTMLCanvasElement {
    return this.canvas;
  }

  private observe(weak: boolean): void {
    const fit = () => {
      const rect = this.canvas.getBoundingClientRect();
      const dpr = Math.min(gameSurfaceDpr(window), weak ? 1.5 : 2);
      this.painter?.resize(Math.max(1, rect.width), Math.max(1, rect.height), dpr);
      this.requestDraw();
    };
    this.ro = new ResizeObserver(fit);
    this.ro.observe(this.canvas);
    fit();
  }

  /** A new pose at wall time `now`. */
  push(pose: Pose, now: number): void {
    this.prev = this.cur ?? pose;
    this.prevAt = this.curAt || now - 66;
    this.cur = pose;
    this.curAt = now;
    if (!this.looping) this.requestDraw();
  }

  setRunning(on: boolean): void {
    this.running = on;
    this.sync();
  }

  setVisible(on: boolean): void {
    this.visible = on;
    this.sync();
  }

  setView(view: ArenaView): void {
    this.view = view;
    this.requestDraw();
  }

  setStill(still: boolean): void {
    this.still = still;
  }

  pick(px: number, py: number): { x: number; y: number } | null {
    return this.painter ? this.painter.pick(px, py, this.shown, this.view) : null;
  }

  private sync(): void {
    const want = this.running && this.visible && !document.hidden;
    if (want && !this.looping) {
      this.looping = true;
      this.raf = requestAnimationFrame(this.frame);
    } else if (!want && this.looping) {
      this.looping = false;
      cancelAnimationFrame(this.raf);
      this.raf = 0;
      this.requestDraw();
    }
  }

  private pendingDraw = 0;
  private requestDraw(): void {
    if (this.looping || this.pendingDraw || !this.visible) return;
    this.pendingDraw = requestAnimationFrame((t) => {
      this.pendingDraw = 0;
      this.paint(t, true);
    });
  }

  private readonly frame = (t: number): void => {
    if (!this.looping) return;
    this.paint(t, false);
    this.raf = requestAnimationFrame(this.frame);
  };

  private paint(t: number, settle: boolean): void {
    if (!this.painter || !this.cur || !this.prev) return;
    const span = Math.max(16, this.curAt - this.prevAt);
    const alpha = settle ? 1 : Math.min(1, Math.max(0, (performance.now() - this.curAt) / span));
    blend(this.shown, this.prev, this.cur, alpha);
    this.painter.draw(this.shown, this.view, t, this.still || settle);
  }

  dispose(): void {
    this.looping = false;
    cancelAnimationFrame(this.raf);
    if (this.pendingDraw) cancelAnimationFrame(this.pendingDraw);
    this.ro?.disconnect();
    this.painter?.dispose();
    this.painter = null;
    this.canvas.remove();
  }
}
