/** Owns the renderer and turns snapshots into a picture: interpolation, models, camera, light, particles, sound. */
import * as THREE from 'three';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { BUOY, DIVER, KEELBACK, LANTERN_GOAL, RAKE, SQUALL } from '../../engine/config';
import { DEW, PILLARS, heightAt, onReef, rng } from '../../engine/terrain';
import type { DiverSnap, KeelbackSnap, MothSnap, Snapshot, WorldEvent } from '../../engine/types';
import { BREACH_SPAN, PADS, wrap } from '../../engine/world';
import { lerp } from '@/lib/core/math';
import type { Driver } from '../../net/driver';
import type { Mix, Sound } from '../audio';
import type { Input } from '../input';
import { fly, walk, type Body } from '../motion';
import { SOLID } from './build';
import { Particles } from './fx';
import { Keelback } from './keelback';
import {
  DiverModel,
  MothModel,
  RakeModel,
  bloomModel,
  buoyModel,
  dewModel,
  outpostModel,
  pillarGeometry,
  saltGlow,
  wreckModel,
  type OutpostModel,
} from './models';
import { C, SAILS } from './palette';
import { Sky } from './sky';
import { Terrain, bakeHeights } from './terrain';

export type Quality = 'high' | 'low';
export const EXHIBITS = ['keelback', 'moth', 'rake', 'diver', 'bloom', 'buoy'] as const;
export type Exhibit = (typeof EXHIBITS)[number];

const DELAY = 0.14;

/** What the HUD needs, refreshed a few times a second. */
export interface View {
  snap: Snapshot;
  me: DiverSnap;
  body: Body;
  yaw: number;
  noise: number;
  inSquall: number;
}

export class Stage {
  readonly renderer: THREE.WebGLRenderer;
  readonly camera = new THREE.PerspectiveCamera(62, 1, 0.1, 4200);
  readonly body: Body = { x: 6, y: 0, z: 10, yaw: 0.9, pitch: 0, roll: 0, speed: 0, vy: 0, ground: true };
  driver: Driver | null = null;
  /** Drawn while no expedition is running: a slow flight round the outpost, or one model on a stand. */
  exhibit: Exhibit | null = null;
  onEvent: (e: WorldEvent) => void = () => {};
  still = false;
  /** Ground height, for the film script. */
  readonly floor = heightAt;
  /** Film camera: replaces the player's view while set (scripts/keelsong/film.mjs). */
  shot: { eye: [number, number, number]; aim: [number, number, number]; fov: number; roll?: number } | null = null;

  private readonly scene = new THREE.Scene();
  private readonly gallery = new THREE.Scene();
  private composer!: EffectComposer;
  private pass!: RenderPass;
  private readonly sky: Sky;
  private terrain!: Terrain;
  private outpost!: OutpostModel;
  private readonly keel = new Keelback();
  private readonly moths: MothModel[] = [];
  private readonly rake = new RakeModel();
  private readonly cable: THREE.Mesh;
  private readonly divers = new Map<string, { m: DiverModel; x: number; z: number; speed: number }>();
  private readonly blooms = new Map<number, THREE.Group>();
  private readonly buoys = new Map<number, { g: THREE.Group; ring: number }>();
  private readonly dew: THREE.Group[] = [];
  private readonly fx = new Particles();
  private readonly shows = new Map<Exhibit, { root: THREE.Object3D; far: number; up: number; tick(dt: number, t: number): void }>();

  private buffer: Snapshot[] = [];
  private clock = 0;
  private warp = -1;
  private sinceSend = 0;
  private shake = 0;
  private inside = 0;
  private lamp = 0;
  private emit = 0;
  private time = 0;
  private readonly eye = new THREE.Vector3(60, 30, 60);
  private readonly aim = new THREE.Vector3();
  private squallNow = { dx: 1, dz: 0, at: -9999, live: false };
  private breachDust = 0;
  private lastKeel: KeelbackSnap['st'] = 'patrol';

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly input: Input,
    private readonly sound: Sound,
    readonly quality: Quality,
  ) {
    const high = quality === 'high';
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: !high, powerPreference: 'high-performance' });
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 0.92;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.sky = new Sky(high ? 2048 : 1024);
    this.cable = new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.05, 1, 5), SOLID);
    const paint = new Float32Array(this.cable.geometry.attributes.position!.count * 3).fill(0.12);
    this.cable.geometry.setAttribute('color', new THREE.BufferAttribute(paint, 3));
    this.cable.visible = false;
  }

  async load(progress: (k: number) => void): Promise<void> {
    const linear = this.renderer.extensions.has('OES_texture_float_linear');
    const heights = await bakeHeights(progress, linear);
    this.terrain = new Terrain(heights, this.quality === 'high');
    const { scene } = this;
    scene.fog = this.sky.fog;
    scene.add(this.sky.group, this.terrain.mesh, this.keel.root, this.rake.root, this.cable, this.fx.points);

    const pillars = new THREE.InstancedMesh(pillarGeometry(), SOLID, PILLARS.length);
    const m = new THREE.Matrix4();
    PILLARS.forEach((p, i) => {
      m.compose(
        new THREE.Vector3(p.x, heightAt(p.x, p.z) - 1.2, p.z),
        new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), p.spin),
        new THREE.Vector3(p.r, p.h + 1.2, p.r),
      );
      pillars.setMatrixAt(i, m);
    });
    pillars.castShadow = pillars.receiveShadow = true;
    pillars.frustumCulled = false;
    scene.add(pillars);

    this.outpost = outpostModel(heightAt, PADS);
    scene.add(this.outpost.root);
    PADS.forEach((_, i) => {
      const moth = new MothModel(i);
      this.moths.push(moth);
      scene.add(moth.root);
    });
    for (const p of DEW) {
      const g = dewModel();
      g.position.set(p.x, heightAt(p.x, p.z), p.z);
      this.dew.push(g);
      scene.add(g);
    }
    const rand = rng(23);
    for (let i = 0; i < 13; i++) {
      const a = (i / 13) * 6.28 + rand();
      const d = 125 + rand() * 640;
      const x = Math.cos(a) * d;
      const z = Math.sin(a) * d;
      if (onReef(x, z)) continue;
      const w = wreckModel(i + 5, 22 + rand() * 40);
      w.position.set(x, heightAt(x, z) - 1.5 - rand() * 2, z);
      w.rotation.set((rand() - 0.5) * 0.25, rand() * 6.28, (rand() - 0.5) * 0.7);
      scene.add(w);
    }
    this.buildGallery();

    // Post: bloom for salt, lamps and the sun. The low setting draws straight to the canvas.
    const target = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, samples: 4 });
    this.composer = new EffectComposer(this.renderer, target);
    this.pass = new RenderPass(scene, this.camera);
    this.composer.addPass(this.pass);
    this.composer.addPass(new UnrealBloomPass(new THREE.Vector2(4, 4), 0.42, 0.55, 1.25));
    this.composer.addPass(new OutputPass());
    this.resize();
    progress(1);
  }

  resize(): void {
    const w = this.canvas.clientWidth || 1;
    const h = this.canvas.clientHeight || 1;
    const dpr = Math.min(window.devicePixelRatio || 1, this.quality === 'high' ? 1.5 : 1);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(w, h, false);
    this.composer?.setPixelRatio(dpr);
    this.composer?.setSize(w, h);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  // ── Field guide ─────────────────────────────────────────────────────────

  private buildGallery(): void {
    const g = this.gallery;
    g.background = new THREE.Color(0x1a4450);
    g.fog = new THREE.Fog(0x1a4450, 60, 190);
    const key = new THREE.DirectionalLight(0xffd2a6, 3.6);
    key.position.set(20, 34, 26);
    const rim = new THREE.DirectionalLight(0x7fe8d8, 2.2);
    rim.position.set(-26, 18, -30);
    const floor = new THREE.Mesh(new THREE.CircleGeometry(200, 48).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0x2b6470, roughness: 1 }));
    floor.position.y = -0.02;
    g.add(key, rim, new THREE.HemisphereLight(0x9fd8e0, 0x3a5560, 1.3), floor);
    const add = (id: Exhibit, root: THREE.Object3D, far: number, up: number, tick: (dt: number, t: number) => void = () => {}): void => {
      root.visible = false;
      g.add(root);
      this.shows.set(id, { root, far, up, tick });
    };
    const keel = new Keelback();
    add('keelback', keel.root, 66, 5, (_, t) => keel.display(t));
    const moth = new MothModel(0);
    add('moth', moth.root, 17, 2.2, (dt, t) => {
      moth.update(dt, true, 0.25);
      moth.root.position.y = 1.2 + Math.sin(t * 1.4) * 0.25;
    });
    const rake = new RakeModel();
    add('rake', rake.root, 16, 2.6, (dt) => rake.update(dt, true, 0.7));
    const diver = new DiverModel(0);
    add('diver', diver.root, 4.2, 1.05, (dt, t) => diver.update(dt, 1.2, false, false, t));
    add('bloom', bloomModel(4), 13, 1.6);
    const buoy = buoyModel();
    add('buoy', buoy, 6, 1.2, (_, t) => buoy.getObjectByName('bell')!.rotation.set(Math.sin(t * 6) * 0.35, 0, 0));
  }

  private drawGallery(dt: number, id: Exhibit): void {
    for (const [k, s] of this.shows) s.root.visible = k === id;
    const show = this.shows.get(id)!;
    show.tick(dt, this.time);
    saltGlow(0.35, this.time);
    const a = this.still ? 0.7 : 0.7 + this.time * 0.28;
    const wide = Math.max(1, 1.25 / this.camera.aspect);
    this.camera.fov = 42;
    this.camera.updateProjectionMatrix();
    this.camera.position.set(Math.sin(a) * show.far * wide, show.up + show.far * 0.3, Math.cos(a) * show.far * wide);
    // Leave room for the caption: aim below the model so it sits in the upper part of the screen.
    this.camera.lookAt(0, show.up - show.far * 0.07, 0);
    this.pass.scene = this.gallery;
    this.render(this.gallery);
  }

  // ── Snapshots ───────────────────────────────────────────────────────────

  receive(s: Snapshot): void {
    this.buffer.push(s);
    if (this.buffer.length > 12) this.buffer.shift();
    if (this.buffer.length === 1 || Math.abs(this.clock - (s.t - DELAY)) > 1) this.clock = s.t - DELAY;
    for (const e of s.events) {
      this.eventFx(e, s);
      this.onEvent(e);
    }
  }

  reset(): void {
    this.buffer = [];
    this.warp = -1;
    this.inside = 0;
    this.lamp = 0;
    for (const d of this.divers.values()) this.scene.remove(d.m.root);
    this.divers.clear();
    for (const g of this.blooms.values()) this.scene.remove(g);
    this.blooms.clear();
    for (const b of this.buoys.values()) this.scene.remove(b.g);
    this.buoys.clear();
  }

  private me(): DiverSnap | undefined {
    const s = this.buffer[this.buffer.length - 1];
    return s?.divers.find((d) => d.id === this.driver?.id);
  }

  view(): View | null {
    const snap = this.buffer[this.buffer.length - 1];
    const me = this.me();
    if (!snap || !me) return null;
    const steps = this.body.speed < 0.3 ? 0 : this.body.speed < DIVER.sneak * 1.15 ? 0.04 : this.body.speed < DIVER.walk * 1.15 ? 0.25 : 0.6;
    const low = me.st === 'pilot' && this.body.y - heightAt(this.body.x, this.body.z) < 9;
    const cut = me.cut ? (snap.built.includes('cutter') ? 0.5 : 0.85) : 0;
    const quiet = me.st === 'foot' && onReef(this.body.x, this.body.z);
    const noise = me.st === 'foot' ? (quiet ? 0 : Math.max(steps, cut)) : low ? 0.6 : 0;
    return { snap, me, body: this.body, yaw: this.input.c.yaw, noise, inSquall: this.inside };
  }

  // ── Frame ───────────────────────────────────────────────────────────────

  frame(dt: number): void {
    this.time += dt;
    if (this.exhibit) return this.drawGallery(dt, this.exhibit);
    this.driver?.update(dt);
    const newest = this.buffer[this.buffer.length - 1];
    if (!newest) return;
    // The picture runs a fixed delay behind the newest snapshot, easing toward it so jitter never shows.
    this.clock += dt;
    this.clock += (newest.t - DELAY - this.clock) * Math.min(1, dt * 1.5);
    let i = this.buffer.length - 1;
    while (i > 0 && this.buffer[i - 1]!.t >= this.clock) i--;
    const b = this.buffer[i]!;
    const a = this.buffer[Math.max(0, i - 1)]!;
    const k = b.t > a.t ? Math.max(0, Math.min(1.25, (this.clock - a.t) / (b.t - a.t))) : 1;

    const me = this.me();
    if (me) this.control(me, newest, dt);
    this.drawWorld(a, b, k, me, dt);
  }

  private control(me: DiverSnap, snap: Snapshot, dt: number): void {
    const c = this.input.read(dt);
    const { body } = this;
    if (me.warp !== this.warp) {
      const first = this.warp < 0;
      this.warp = me.warp;
      Object.assign(body, { x: me.x, y: me.y, z: me.z, yaw: me.yaw, pitch: me.pitch, roll: me.roll, speed: 0, vy: 0, ground: true });
      if (first || me.st === 'pilot') this.input.c.yaw = me.yaw;
    }
    const cut = c.cut;
    if (me.st === 'foot') {
      const site = snap.blooms.some((s) => Math.hypot(s.x - body.x, s.z - body.z) < DIVER.reach);
      c.cut = cut && site && me.salt < DIVER.satchel;
      walk(body, c, dt);
    } else if (me.st === 'pilot') {
      const m = snap.moths[me.moth]!;
      fly(body, c, dt, {
        charge: m.charge,
        wings: snap.built.includes('wings'),
        storm: snap.built.includes('wings') ? 0 : this.inside,
        loaded: m.hook,
      });
    } else {
      body.speed = 0;
      return;
    }
    this.sinceSend += dt;
    if (this.sinceSend < 1 / 15) return;
    this.sinceSend %= 1 / 15;
    this.driver?.pose({ x: body.x, y: body.y, z: body.z, yaw: body.yaw, pitch: body.pitch, roll: body.roll, cut: c.cut && me.st === 'foot' });
  }

  private drawWorld(a: Snapshot, b: Snapshot, k: number, me: DiverSnap | undefined, dt: number): void {
    const t = lerp(a.t, b.t, k);
    const { body } = this;
    const mix = (x: number, y: number): number => (Math.abs(y - x) > 30 ? y : lerp(x, y, k));
    const turn = (x: number, y: number): number => x + wrap(y - x) * Math.min(1, k);

    // Moths. The one this player flies takes the local pose, so the stick feels immediate.
    b.moths.forEach((m, i) => {
      const from: MothSnap = a.moths[i] ?? m;
      const model = this.moths[i]!;
      const mine = me?.st === 'pilot' && me.moth === i;
      const p = mine
        ? body
        : { x: mix(from.x, m.x), y: mix(from.y, m.y), z: mix(from.z, m.z), yaw: turn(from.yaw, m.yaw), pitch: lerp(from.pitch, m.pitch, k), roll: lerp(from.roll, m.roll, k) };
      const ground = heightAt(p.x, p.z);
      model.root.position.set(p.x, p.y + 0.12, p.z);
      model.root.rotation.set(-p.pitch, p.yaw, p.roll, 'YXZ');
      const flying = !!m.pilot && p.y > ground + 0.5;
      const speed = mine ? body.speed : Math.hypot(m.x - from.x, m.z - from.z) * 15;
      const climb = mine ? body.vy : (m.y - from.y) * 15;
      const effort = flying ? Math.min(1, 0.25 + speed / 90 + Math.max(0, climb) / 22) : 0;
      model.update(this.still ? dt * 0.4 : dt, flying || (!!m.pilot && !flying), m.charge > 0 ? effort : 0);
      if (flying && p.y < ground + 13 && Math.random() < dt * 40) {
        const an = Math.random() * 6.28;
        this.fx.spawn(p.x + Math.cos(an) * 4, ground + 0.4, p.z + Math.sin(an) * 4, Math.cos(an) * 8, 1.4, Math.sin(an) * 8, C.sand, 1.6, 1.3, 0.35);
      }
    });

    // Rake and its cable.
    const ra = a.rake;
    const rb = b.rake;
    const slung = rb.st === 'slung';
    const hookMoth = slung ? this.moths[b.moths.findIndex((m) => m.hook)] : undefined;
    this.rake.root.visible = rb.st !== 'lost';
    if (hookMoth) {
      const h = hookMoth.root.position;
      this.rake.root.position.set(h.x, Math.max(heightAt(h.x, h.z), h.y - 9.4), h.z);
      this.rake.root.rotation.set(Math.sin(t * 1.7) * 0.05, hookMoth.root.rotation.y, Math.sin(t * 1.3) * 0.06);
      const len = Math.max(0.5, h.y + 0.6 - (this.rake.root.position.y + 6.8));
      this.cable.scale.y = len;
      this.cable.position.set(h.x, h.y + 0.8 - len / 2, h.z);
    } else {
      this.rake.root.position.set(mix(ra.x, rb.x), heightAt(rb.x, rb.z), mix(ra.z, rb.z));
      this.rake.root.rotation.set(0, rb.yaw, 0);
    }
    this.cable.visible = !!hookMoth;
    const raking = rb.st === 'raking';
    this.rake.update(dt, raking, rb.salt / RAKE.hopper);
    if (raking && Math.random() < dt * 34) {
      const r = this.rake.root.position;
      const fx = Math.sin(rb.yaw);
      const fz = Math.cos(rb.yaw);
      const s = (Math.random() - 0.5) * 4;
      this.fx.spawn(r.x + fx * 5.6 + fz * s, r.y + 1, r.z + fz * 5.6 - fx * s, (Math.random() - 0.5) * 3 + fx * 2, 3 + Math.random() * 3, (Math.random() - 0.5) * 3 + fz * 2, C.sand, 1.8, 1.8, 0.5);
      this.fx.spawn(r.x - 1 + fz * 1.3, r.y + 6.6, r.z - fz * 2.7, 0.8, 2.6, 0.4, 0x8a7f86, 1.0, 2.6, 0.3);
    }

    this.syncDivers(a, b, k, me, dt, t);
    this.syncStatics(b, dt, t);

    // Keelback, wake and sinkhole.
    const ka = a.keel;
    const kb = b.keel;
    const same = ka.st === kb.st;
    const keel: KeelbackSnap = same
      ? { ...kb, x: mix(ka.x, kb.x), z: mix(ka.z, kb.z), yaw: turn(ka.yaw, kb.yaw), t: lerp(ka.t, kb.t, k) }
      : { ...kb };
    this.keel.update(keel, heightAt, t);
    const u = this.terrain.uniforms;
    const near = Math.hypot(keel.x - body.x, keel.z - body.z);
    const power = keel.st === 'hunt' ? 1 : keel.st === 'patrol' ? 0.35 + keel.anger * 0.6 : keel.st === 'rest' ? 0.25 : 0;
    const wake = u.uKeel!.value as THREE.Vector4;
    wake.set(keel.x, keel.z, keel.yaw, lerp(wake.w, power, Math.min(1, dt * 2)));
    (u.uFoot!.value as THREE.Vector2).set(body.x, body.z);
    const pit = u.uPit!.value as THREE.Vector4;
    if (keel.st === 'warn') pit.set(keel.x, keel.z, KEELBACK.bite * (0.6 + 0.4 * (keel.t / KEELBACK.warn)), 1 + keel.t * 2);
    else if (keel.st === 'breach') pit.set(keel.x, keel.z, KEELBACK.bite, 6 * (1 - keel.t / KEELBACK.breach));
    else pit.w = Math.max(0, pit.w - dt * 2);
    if (keel.st === 'hunt' && near < 260 && Math.random() < dt * 42) {
      const s = Math.random() < 0.5 ? -1 : 1;
      const q = Math.random() * 14;
      const x = keel.x - Math.sin(keel.yaw) * q + Math.cos(keel.yaw) * s * (3 + q * 0.2);
      const z = keel.z - Math.cos(keel.yaw) * q - Math.sin(keel.yaw) * s * (3 + q * 0.2);
      this.fx.spawn(x, heightAt(x, z) + 2, z, Math.cos(keel.yaw) * s * 5, 3.4, -Math.sin(keel.yaw) * s * 5, C.sand, 2.6, 1.5, 0.5);
    }
    if (keel.st === 'breach') this.breachSpray(keel, dt);
    if (keel.st !== this.lastKeel) {
      if (keel.st === 'breach') this.breachDust = 0;
      this.lastKeel = keel.st;
    }
    const tremor = keel.st === 'warn' ? 0.55 : keel.st === 'breach' ? 0.9 * Math.max(0, 1 - keel.t / 3) : keel.st === 'hunt' ? 0.16 : 0;
    this.shake = lerp(this.shake, tremor * Math.max(0, 1 - near / 170), Math.min(1, dt * 6));

    // Squall.
    const sq = b.squall;
    this.squallNow = { ...sq, at: sq.live && a.squall.live ? lerp(a.squall.at, sq.at, k) : sq.at };
    const deep = sq.live ? 1 - Math.abs(body.x * sq.dx + body.z * sq.dz - this.squallNow.at) / SQUALL.halfWidth : 0;
    this.inside = lerp(this.inside, THREE.MathUtils.smoothstep(deep, 0, 0.35), Math.min(1, dt * 1.6));
    if (this.inside > 0.15 && !this.still) {
      this.emit += dt * 170 * this.inside;
      for (; this.emit > 1; this.emit--) {
        const s = (): number => (Math.random() - 0.5) * 34;
        const p = this.eye;
        this.fx.spawn(p.x + s() - sq.dx * 12, p.y + s() * 0.35, p.z + s() - sq.dz * 12, sq.dx * 34, -1, sq.dz * 34, 0xf0cdb4, 0.22 + Math.random() * 0.5, 0.8, 0.5);
      }
    }

    this.lamp = lerp(this.lamp, b.total >= LANTERN_GOAL ? 1 : 0, Math.min(1, dt * 0.7));
    this.outpost.light(this.lamp);
    this.outpost.fill(b.total / LANTERN_GOAL);

    this.moveCamera(me, dt);
    const focus = me ? new THREE.Vector3(body.x, body.y, body.z) : this.aim;
    this.sky.update(t, this.eye, focus, this.squallNow, this.inside);
    this.terrain.follow(this.eye.x, this.eye.z);
    u.uTime!.value = t;
    (u.uSun!.value as THREE.Vector3).copy(this.sky.sunDir);
    (u.uSunTint!.value as THREE.Color).copy(this.sky.sunTint);
    u.uSquall!.value = this.inside;
    u.uDay!.value = this.sky.day;
    saltGlow(1 - this.sky.day, t);
    const light = this.sky.sunTint.clone().multiplyScalar(0.16 + 0.72 * this.sky.day);
    this.fx.update(dt, this.renderer.domElement.height * 0.9, light);
    this.mixSound(b, me, near, dt);
    this.pass.scene = this.scene;
    this.render(this.scene);
  }

  private render(scene: THREE.Scene): void {
    if (this.quality === 'high') this.composer.render();
    else this.renderer.render(scene, this.camera);
  }

  private syncDivers(a: Snapshot, b: Snapshot, k: number, me: DiverSnap | undefined, dt: number, t: number): void {
    const seen = new Set<string>();
    for (const d of b.divers) {
      seen.add(d.id);
      let e = this.divers.get(d.id);
      if (!e) {
        e = { m: new DiverModel(d.c), x: d.x, z: d.z, speed: 0 };
        this.divers.set(d.id, e);
        this.scene.add(e.m.root);
      }
      const { root } = e.m;
      root.visible = d.st !== 'down';
      const mine = d.id === me?.id;
      if (d.st === 'pilot' || d.st === 'rider') {
        const seat = this.moths[d.moth]?.seats[d.st === 'pilot' ? 0 : 1];
        if (seat && root.parent !== seat) seat.add(root);
        root.position.set(0, 0, 0);
        root.rotation.set(0, 0, 0);
        e.m.update(dt, 0, false, true, t);
        continue;
      }
      if (root.parent !== this.scene) this.scene.add(root);
      const from = a.divers.find((x) => x.id === d.id) ?? d;
      const jump = Math.hypot(d.x - from.x, d.z - from.z) > 12;
      const x = mine ? this.body.x : jump ? d.x : lerp(from.x, d.x, k);
      const z = mine ? this.body.z : jump ? d.z : lerp(from.z, d.z, k);
      const y = mine ? this.body.y : Math.max(heightAt(x, z), jump ? d.y : lerp(from.y, d.y, k));
      const speed = mine ? this.body.speed : Math.hypot(x - e.x, z - e.z) / Math.max(dt, 1e-3);
      e.speed = lerp(e.speed, Math.min(speed, 12), Math.min(1, dt * 8));
      e.x = x;
      e.z = z;
      root.position.set(x, y, z);
      root.rotation.set(0, mine ? this.body.yaw : from.yaw + wrap(d.yaw - from.yaw) * k, 0);
      const cut = mine ? this.input.c.cut : d.cut;
      e.m.update(dt, e.speed, cut, false, t);
      if (e.speed > 3 && Math.random() < dt * e.speed * 1.6 && y < heightAt(x, z) + 0.2)
        this.fx.spawn(x, y + 0.12, z, (Math.random() - 0.5) * 1.4, 0.8, (Math.random() - 0.5) * 1.4, C.sand, 0.55, 0.9, 0.4);
      if (cut && Math.random() < dt * 60) {
        const yaw = root.rotation.y;
        const fx = x + Math.sin(yaw) * 1.5;
        const fz = z + Math.cos(yaw) * 1.5;
        this.fx.spawn(fx, y + 1, fz, (Math.random() - 0.5) * 3, 1.5 + Math.random() * 2.5, (Math.random() - 0.5) * 3, C.salt, 0.13, 0.7, 1, 2.6, 6);
      }
    }
    for (const [id, e] of this.divers) {
      if (seen.has(id)) continue;
      e.m.root.removeFromParent();
      this.divers.delete(id);
    }
  }

  private syncStatics(b: Snapshot, dt: number, t: number): void {
    const live = new Set<number>();
    for (const s of b.blooms) {
      live.add(s.id);
      let g = this.blooms.get(s.id);
      if (!g) {
        g = bloomModel(s.id);
        g.position.set(s.x, heightAt(s.x, s.z), s.z);
        g.rotation.y = s.id;
        this.blooms.set(s.id, g);
        this.scene.add(g);
      }
      const size = 0.75 + s.max / 260;
      g.children[0]!.scale.set(size, size * Math.max(0.12, s.salt / s.max), size);
      const close = Math.hypot(s.x - this.eye.x, s.z - this.eye.z) < 130;
      if (close && Math.random() < dt * 5) {
        const an = Math.random() * 6.28;
        const r = Math.random() * 4;
        this.fx.spawn(s.x + Math.cos(an) * r, g.position.y + 1, s.z + Math.sin(an) * r, 0, 1.1, 0, C.salt, 0.11, 3, 0.9, 2.2);
      }
    }
    for (const [id, g] of this.blooms) {
      if (live.has(id)) continue;
      this.scene.remove(g);
      this.blooms.delete(id);
    }
    for (const s of b.buoys) {
      let e = this.buoys.get(s.id);
      if (!e) {
        e = { g: buoyModel(), ring: 0 };
        e.g.position.set(s.x, heightAt(s.x, s.z), s.z);
        this.buoys.set(s.id, e);
        this.scene.add(e.g);
      }
      const on = Math.min(1, s.left / 3, (BUOY.rings - s.left) * 2);
      e.g.getObjectByName('bell')!.rotation.x = Math.sin(t * 7) * 0.5 * on;
      e.g.rotation.z = Math.sin(t * 3.5) * 0.09 * on;
      e.ring -= dt;
      if (e.ring <= 0 && on > 0.2) {
        e.ring = 0.9;
        const d = Math.hypot(s.x - this.body.x, s.z - this.body.z);
        this.sound.bell(0.3 / (1 + (d / 45) ** 2));
      }
    }
    const ringing = new Set(b.buoys.map((s) => s.id));
    for (const [id, e] of this.buoys) {
      if (ringing.has(id)) continue;
      this.scene.remove(e.g);
      this.buoys.delete(id);
    }
    b.dew.forEach((ripe, i) => {
      const drop = this.dew[i]?.getObjectByName('drop');
      if (!drop) return;
      const s = lerp(drop.scale.x, ripe ? 1 + Math.sin(t * 2 + i) * 0.06 : 0.001, Math.min(1, dt * 3));
      drop.scale.setScalar(s);
    });
  }

  /** Sand thrown up where the body leaves the ground, then where it goes back in. */
  private breachSpray(k: KeelbackSnap, dt: number): void {
    const out = k.t < 1.9;
    const back = k.t > 1.9 && k.t < 3.9;
    if (!out && !back) return;
    this.breachDust += dt * 260;
    const x = k.x + (back ? Math.sin(k.yaw) * BREACH_SPAN : 0);
    const z = k.z + (back ? Math.cos(k.yaw) * BREACH_SPAN : 0);
    const y = heightAt(x, z);
    for (; this.breachDust > 1; this.breachDust--) {
      const a = Math.random() * 6.28;
      // Two kinds of sand: a low skirt that rolls outward, and thin jets that climb and fall away from the hide.
      const jet = Math.random() < 0.45;
      const v = jet ? 3 + Math.random() * 6 : 10 + Math.random() * 14;
      const r = 6 + Math.random() * 4;
      this.fx.spawn(x + Math.cos(a) * r, y + Math.random() * 1.5, z + Math.sin(a) * r, Math.cos(a) * v, jet ? 12 + Math.random() * 20 : 1 + Math.random() * 5, Math.sin(a) * v, C.sand, jet ? 1 + Math.random() * 1.6 : 2.5 + Math.random() * 3, 1.4 + Math.random() * 1.4, jet ? 0.6 : 0.4, 0, jet ? 20 : 5);
    }
  }

  private eventFx(e: WorldEvent, s: Snapshot): void {
    const near = Math.hypot(s.keel.x - this.body.x, s.keel.z - this.body.z);
    const vol = 1 / (1 + (near / 120) ** 2);
    if (e.e === 'warn') this.sound.warn(vol);
    else if (e.e === 'breach') this.sound.breach(vol);
    else if (e.e === 'bank' || e.e === 'built' || e.e === 'dew') this.sound.chime();
    else if (e.e === 'lantern') this.sound.lantern();
  }

  private moveCamera(me: DiverSnap | undefined, dt: number): void {
    const { camera, body, input } = this;
    if (this.shot) {
      const { eye, aim, fov, roll = 0 } = this.shot;
      this.eye.set(...eye);
      this.aim.set(...aim);
      camera.fov = fov;
      camera.position.copy(this.eye);
      camera.lookAt(this.aim);
      camera.rotateZ(roll);
      camera.updateProjectionMatrix();
      return;
    }
    if (!me) {
      // Title shot: circle the outpost at dune height.
      // The moon stands behind the masthead from here.
      const a = 0.72 + (this.still ? 0 : Math.sin(this.time * 0.05) * 0.4);
      this.eye.set(Math.sin(a) * 108, 0, Math.cos(a) * 108);
      this.eye.y = Math.max(heightAt(this.eye.x, this.eye.z) + 7, 24);
      this.aim.set(0, camera.aspect < 0.8 ? 14 : 22, 0);
      camera.fov = camera.aspect < 0.8 ? 74 : 52;
    } else {
      const flying = me.st === 'pilot' || me.st === 'rider';
      const seat = me.st === 'rider' ? this.moths[me.moth]!.root.position : body;
      if (me.st === 'rider') Object.assign(body, { x: seat.x, y: seat.y, z: seat.z });
      const fast = flying ? Math.min(1, body.speed / 60) : 0;
      const dist = flying ? 15 + fast * 4 : 5.6;
      const { yaw, pitch } = input.c;
      const lift = flying ? 3.6 : 2.0;
      const over = flying ? 0 : 0.75;
      const cp = Math.cos(pitch);
      const want = new THREE.Vector3(
        seat.x - Math.sin(yaw) * cp * dist - Math.cos(yaw) * over,
        seat.y + lift - Math.sin(pitch) * dist,
        seat.z - Math.cos(yaw) * cp * dist + Math.sin(yaw) * over,
      );
      want.y = Math.max(want.y, heightAt(want.x, want.z) + 0.6);
      const snapTo = this.eye.distanceTo(want) > 60;
      this.eye.lerp(want, snapTo ? 1 : 1 - Math.exp(-dt * (flying ? 9 : 16)));
      this.eye.y = Math.max(this.eye.y, heightAt(this.eye.x, this.eye.z) + 0.5);
      this.aim.set(seat.x + Math.sin(yaw) * cp * 14 - Math.cos(yaw) * over, seat.y + lift + Math.sin(pitch) * 14, seat.z + Math.cos(yaw) * cp * 14 + Math.sin(yaw) * over);
      const fov = (flying ? 64 + fast * 13 : 60) + (camera.aspect < 0.8 ? 14 : 0);
      camera.fov = lerp(camera.fov, fov, Math.min(1, dt * 4));
    }
    camera.position.copy(this.eye);
    camera.lookAt(this.aim);
    if (this.shake > 0.01 && !this.still) {
      const s = this.shake * 0.32;
      camera.position.y += Math.sin(this.time * 47) * s;
      camera.position.x += Math.sin(this.time * 39 + 1) * s * 0.7;
      camera.rotateZ(Math.sin(this.time * 31) * s * 0.03);
    }
    camera.updateProjectionMatrix();
  }

  private mixSound(b: Snapshot, me: DiverSnap | undefined, keelNear: number, dt: number): void {
    let song = 0;
    for (const s of b.blooms) song += 0.16 / (1 + (Math.hypot(s.x - this.body.x, s.z - this.body.z) / 16) ** 2);
    const flying = me?.st === 'pilot' || me?.st === 'rider';
    const hunting = b.keel.st === 'hunt' || b.keel.st === 'warn';
    const mix: Mix = {
      wind: 0.1 + this.inside * 0.7 + (flying ? Math.min(0.3, this.body.speed / 170) : 0),
      song: me ? Math.min(0.2, song) : 0.03,
      rumble: me && hunting ? 0.85 / (1 + (keelNear / 70) ** 2) : 0,
      wing: flying && !this.body.ground ? 0.5 : 0,
      beat: 1.6 + this.body.speed / 26,
      cut: me?.cut ? 0.12 : 0,
    };
    this.sound.mix(mix, dt);
  }

  dispose(): void {
    this.composer?.dispose();
    this.renderer.dispose();
  }
}

export { SAILS };
