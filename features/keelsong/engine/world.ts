/**
 * The expedition's rules. One `World` is one crew's sea floor.
 *
 * Whoever holds the World is the authority: the hub in multiplayer, the browser itself when playing alone. A client
 * moves its own diver or moth and reports the pose; everything worth cheating for (salt, health, water, the keelback,
 * upgrades) is decided here, and a pose that outruns the fastest legal speed is refused.
 */
import {
  BUOY,
  DAY_LENGTH,
  DAY_START,
  DIVER,
  KEELBACK,
  LANTERN_GOAL,
  MAX_CREW,
  MOTH,
  RAKE,
  SQUALL,
  UPGRADES,
  WORLD_RADIUS,
  type UpgradeId,
} from './config';
import { DEW, OUTPOST, heightAt, onReef, pickBloomSite, rng } from './terrain';
import type {
  Action,
  BloomSnap,
  BuoySnap,
  DiverSnap,
  KeelbackSnap,
  KeelbackState,
  MothSnap,
  PoseInput,
  RakeSnap,
  Snapshot,
  SquallSnap,
  WorldEvent,
} from './types';

const BLOOMS = 16;
const DEW_REGROW = 90;
/** Travel a client may bank against jitter, in seconds of top speed. */
const SLACK = 0.5;

interface Diver extends DiverSnap {
  /** Metres of movement still allowed. Refilled by time, spent by poses. */
  budget: number;
  /** Smoothed ground speed, the source of footstep noise. */
  speed: number;
  moved: number;
}

const dist = (a: { x: number; z: number }, b: { x: number; z: number }): number =>
  Math.hypot(a.x - b.x, a.z - b.z);

export const wrap = (a: number): number => Math.atan2(Math.sin(a), Math.cos(a));

/** Landing pads on the outpost deck. */
export const PADS: readonly { x: number; z: number; yaw: number }[] = [
  { x: 14, z: 27, yaw: 0.4 },
  { x: 31, z: 14, yaw: 1.1 },
  { x: -4, z: 36, yaw: -0.2 },
];
export const RAKE_PAD = { x: 34, z: 34 };
export const SPAWN = { x: 6, z: 10 };

export class World {
  time = 0;
  readonly divers = new Map<string, Diver>();
  readonly moths: MothSnap[];
  readonly rake: RakeSnap;
  readonly keel: KeelbackSnap;
  readonly blooms: BloomSnap[] = [];
  readonly buoys: BuoySnap[] = [];
  readonly squall: SquallSnap = { dx: 1, dz: 0, at: 0, live: false, next: SQUALL.first };
  /** Seconds until each dew pod is full again. Zero means ripe. */
  readonly dew: number[] = DEW.map(() => 0);
  readonly built = new Set<UpgradeId>();
  bank = 0;
  total = 0;

  private events: WorldEvent[] = [];
  private readonly rand: () => number;
  private nextId = 1;
  private goal = { x: 260, z: 120 };
  private struck = false;
  private warnedSquall = false;

  constructor(seed = 1) {
    this.rand = rng(seed);
    this.moths = PADS.slice(0, MOTH.count).map((p) => ({
      x: p.x,
      z: p.z,
      y: heightAt(p.x, p.z),
      yaw: p.yaw,
      pitch: 0,
      roll: 0,
      charge: MOTH.charge,
      pilot: '',
      rider: '',
      hook: false,
    }));
    this.rake = { ...RAKE_PAD, y: heightAt(RAKE_PAD.x, RAKE_PAD.z), yaw: 0.6, salt: 0, st: 'idle', wait: 0 };
    // Far off at first, so a new crew has time to find its feet.
    this.keel = { x: -600, z: 380, yaw: 0, st: 'patrol', t: 0, anger: 0 };
    // Two blooms close to home, so the first walk out finds one.
    this.addBloom({ x: 128, z: 62 }, 70);
    this.addBloom({ x: -96, z: 128 }, 90);
    while (this.blooms.length < BLOOMS) this.addBloom();
  }

  private addBloom(at = pickBloomSite(this.rand, this.blooms), max = 60 + Math.round(this.rand() * 120)): void {
    this.blooms.push({ id: this.nextId++, x: at.x, z: at.z, salt: max, max });
  }

  private emit(e: WorldEvent): void {
    this.events.push(e);
  }

  // ── Crew ────────────────────────────────────────────────────────────────

  join(id: string, name: string): boolean {
    if (this.divers.has(id)) return true;
    if (this.divers.size >= MAX_CREW) return false;
    const used = new Set([...this.divers.values()].map((d) => d.c));
    let c = 0;
    while (used.has(c)) c++;
    const d: Diver = {
      id,
      name,
      c,
      st: 'foot',
      x: 0,
      y: 0,
      z: 0,
      yaw: 0.9,
      pitch: 0,
      roll: 0,
      hp: DIVER.health,
      water: DIVER.water,
      salt: 0,
      buoys: BUOY.start,
      cut: false,
      moth: -1,
      wait: 0,
      warp: 0,
      budget: 0,
      speed: 0,
      moved: 0,
    };
    this.divers.set(id, d);
    this.spawn(d);
    this.emit({ e: 'join', name });
    return true;
  }

  leave(id: string): void {
    const d = this.divers.get(id);
    if (!d) return;
    this.leaveMoth(d);
    this.divers.delete(id);
    this.emit({ e: 'leave', name: d.name });
  }

  private waterMax(): number {
    return this.built.has('flask') ? DIVER.water * 1.6 : DIVER.water;
  }

  private spawn(d: Diver): void {
    d.st = 'foot';
    d.moth = -1;
    d.x = SPAWN.x + (d.c % 3) * 2.4;
    d.z = SPAWN.z + Math.floor(d.c / 3) * 2.4;
    d.y = heightAt(d.x, d.z);
    d.hp = DIVER.health;
    d.water = this.waterMax();
    d.salt = 0;
    d.wait = 0;
    d.pitch = d.roll = 0;
    d.speed = d.moved = 0;
    d.warp++;
  }

  private down(d: Diver, e: 'swallowed' | 'thirst' | 'squall' | 'crash'): void {
    if (d.st === 'down') return;
    this.leaveMoth(d);
    this.emit({ e, who: d.id, name: d.name, lost: Math.round(d.salt) });
    d.st = 'down';
    d.salt = 0;
    d.hp = 0;
    d.cut = false;
    d.wait = DIVER.respawn;
  }

  // ── Client input ────────────────────────────────────────────────────────

  private topSpeed(d: Diver): number {
    if (d.st === 'foot') return DIVER.run * 1.25;
    return this.built.has('wings') ? MOTH.stormSpeed : MOTH.boost;
  }

  /** Take a client's pose. Returns false when it was refused and the diver was put back. */
  pose(id: string, p: PoseInput): boolean {
    const d = this.divers.get(id);
    if (!d || d.st === 'down' || d.st === 'rider') return true;
    if (![p.x, p.y, p.z, p.yaw, p.pitch, p.roll].every(Number.isFinite)) return false;
    const step = Math.hypot(p.x - d.x, p.z - d.z);
    if (step > d.budget || Math.hypot(p.x, p.z) > WORLD_RADIUS + 5) {
      d.warp++;
      return false;
    }
    d.budget -= step;
    d.moved += step;
    d.x = p.x;
    d.z = p.z;
    d.yaw = wrap(p.yaw);
    const ground = heightAt(p.x, p.z);
    if (d.st === 'pilot') {
      const m = this.moths[d.moth]!;
      d.y = Math.min(ground + MOTH.ceiling, Math.max(ground, p.y));
      d.pitch = Math.min(1.2, Math.max(-1.2, p.pitch));
      d.roll = Math.min(1.4, Math.max(-1.4, p.roll));
      Object.assign(m, { x: d.x, y: d.y, z: d.z, yaw: d.yaw, pitch: d.pitch, roll: d.roll });
      d.cut = false;
    } else {
      d.y = Math.min(ground + 4, Math.max(ground, p.y));
      d.pitch = d.roll = 0;
      d.cut = p.cut === true;
    }
    return true;
  }

  act(id: string, action: Action): void {
    const d = this.divers.get(id);
    if (!d || d.st === 'down') return;
    switch (action.a) {
      case 'use':
        if (d.st === 'foot') this.use(d);
        else this.climbOut(d);
        break;
      case 'hook':
        if (d.st === 'pilot') this.hook(d);
        break;
      case 'buoy':
        if (d.st === 'rider' || d.buoys < 1) return;
        d.buoys--;
        this.buoys.push({ id: this.nextId++, x: d.x, z: d.z, left: BUOY.rings });
        break;
      case 'buyBuoy':
        if (!this.atOutpost(d) || d.buoys >= BUOY.max) return;
        if (this.spend(d, BUOY.cost)) d.buoys++;
        break;
      case 'buy':
        if (!this.atOutpost(d) || this.built.has(action.id) || !(action.id in UPGRADES)) return;
        if (!this.spend(d, UPGRADES[action.id])) return;
        this.built.add(action.id);
        this.emit({ e: 'built', id: action.id, name: d.name });
        break;
    }
  }

  private spend(d: Diver, cost: number): boolean {
    if (this.bank < cost) {
      this.emit({ e: 'denied', who: d.id, why: 'salt' });
      return false;
    }
    this.bank -= cost;
    return true;
  }

  atOutpost(p: { x: number; z: number }): boolean {
    return dist(p, OUTPOST) < OUTPOST.r;
  }

  /** The use key on foot: a moth first, then the rake's hopper, then a dew pod. */
  private use(d: Diver): void {
    const near = this.moths
      .map((m, i) => ({ m, i, r: dist(m, d) }))
      .filter(({ m, r }) => r < MOTH.reach && Math.abs(m.y - d.y) < 6 && !(m.pilot && m.rider))
      .sort((a, b) => a.r - b.r)[0];
    if (near) {
      const seat = near.m.pilot ? 'rider' : 'pilot';
      near.m[seat] = d.id;
      d.st = seat;
      d.moth = near.i;
      d.cut = false;
      Object.assign(d, { x: near.m.x, y: near.m.y, z: near.m.z, yaw: near.m.yaw });
      d.warp++;
      return;
    }
    if (this.rake.st !== 'lost' && this.rake.salt >= 1 && dist(this.rake, d) < RAKE.reach) {
      const room = DIVER.satchel - d.salt;
      if (room < 1) return this.emit({ e: 'denied', who: d.id, why: 'full' });
      const take = Math.min(room, this.rake.salt);
      this.rake.salt -= take;
      d.salt += take;
      return;
    }
    const pod = DEW.findIndex((p, i) => this.dew[i] === 0 && dist(p, d) < DIVER.reach);
    if (pod >= 0) {
      this.dew[pod] = DEW_REGROW;
      d.water = Math.min(this.waterMax(), d.water + 50);
      this.emit({ e: 'dew', who: d.id });
    }
  }

  private climbOut(d: Diver): void {
    const m = this.moths[d.moth];
    if (!m || m.y > heightAt(m.x, m.z) + 5) return;
    this.leaveMoth(d);
    d.st = 'foot';
    d.x = m.x + Math.cos(m.yaw) * 4;
    d.z = m.z - Math.sin(m.yaw) * 4;
    d.y = heightAt(d.x, d.z);
    d.warp++;
  }

  private leaveMoth(d: Diver): void {
    const m = this.moths[d.moth];
    d.moth = -1;
    if (!m) return;
    if (m.rider === d.id) m.rider = '';
    if (m.pilot === d.id) {
      m.pilot = '';
      m.pitch = m.roll = 0;
      if (m.hook) this.dropRake(m);
      // A rider left aboard takes the controls.
      const rider = this.divers.get(m.rider);
      if (rider) {
        m.pilot = rider.id;
        m.rider = '';
        rider.st = 'pilot';
        rider.warp++;
      }
    }
  }

  private hook(d: Diver): void {
    const m = this.moths[d.moth]!;
    if (m.hook) return this.dropRake(m);
    if (this.rake.st === 'lost' || this.rake.st === 'slung') return;
    if (Math.hypot(m.x - this.rake.x, m.y - this.rake.y, m.z - this.rake.z) > RAKE.hook) return;
    m.hook = true;
    this.rake.st = 'slung';
  }

  private dropRake(m: MothSnap): void {
    m.hook = false;
    const r = this.rake;
    r.x = m.x;
    r.z = m.z;
    r.y = heightAt(r.x, r.z);
    r.st = 'idle';
  }

  // ── The step ────────────────────────────────────────────────────────────

  step(dt: number): void {
    this.time += dt;
    for (const d of this.divers.values()) this.stepDiver(d, dt);
    this.stepMoths(dt);
    this.stepRake(dt);
    for (const b of this.buoys) b.left -= dt;
    this.sweep(this.buoys, (b) => b.left <= 0);
    if (this.sweep(this.blooms, (b) => b.salt < 0.5)) while (this.blooms.length < BLOOMS) this.addBloom();
    this.dew.forEach((t, i) => (this.dew[i] = Math.max(0, t - dt)));
    this.stepSquall(dt);
    this.stepKeelback(dt);
  }

  private sweep<T>(list: T[], gone: (item: T) => boolean): boolean {
    let hit = false;
    for (let i = list.length - 1; i >= 0; i--) if (gone(list[i]!)) hit = list.splice(i, 1).length > 0;
    return hit;
  }

  /** Daylight from 0 (night) to 1, from the shared clock. */
  daylight(): number {
    return daylightAt(this.time);
  }

  private stepDiver(d: Diver, dt: number): void {
    if (d.st === 'down') {
      d.wait -= dt;
      if (d.wait <= 0) this.spawn(d);
      return;
    }
    const top = this.topSpeed(d);
    d.budget = Math.min(top * SLACK + 3, d.budget + top * dt);
    d.speed += (d.moved / dt - d.speed) * Math.min(1, dt * 4);
    d.moved = 0;
    if (d.st === 'rider') {
      const m = this.moths[d.moth]!;
      Object.assign(d, { x: m.x, y: m.y, z: m.z, yaw: m.yaw, pitch: m.pitch, roll: m.roll });
    }

    const home = this.atOutpost(d);
    const reef = home || onReef(d.x, d.z);
    if (home) {
      d.water = Math.min(this.waterMax(), d.water + 30 * dt);
      d.hp = Math.min(DIVER.health, d.hp + 12 * dt);
      if (d.salt >= 1 && d.st === 'foot') {
        const salt = Math.floor(d.salt);
        d.salt = 0;
        this.deposit(salt, d);
      }
    } else {
      const work = d.speed > 6 && d.st === 'foot' ? 1.7 : 1;
      const heat = d.st === 'foot' && !reef ? 0.3 + 0.55 * this.daylight() : 0.18;
      d.water = Math.max(0, d.water - heat * work * dt);
      if (d.water <= 0) d.hp -= 4 * dt;
      else if (reef) d.hp = Math.min(DIVER.health, d.hp + 1.5 * dt);
    }
    if (d.st === 'foot' && !reef && this.inSquall(d)) d.hp -= SQUALL.damage * dt;
    if (d.hp <= 0) return this.down(d, d.water <= 0 ? 'thirst' : 'squall');

    if (d.cut && d.st === 'foot') {
      const b = this.blooms.find((s) => dist(s, d) < DIVER.reach);
      if (!b || d.salt >= DIVER.satchel) d.cut = false;
      else {
        const got = Math.min(b.salt, DIVER.cutPerSecond * dt, DIVER.satchel - d.salt);
        b.salt -= got;
        d.salt += got;
      }
    }
  }

  private deposit(salt: number, d?: Diver): void {
    const before = this.total;
    this.bank += salt;
    this.total += salt;
    this.emit({ e: 'bank', who: d?.id ?? '', name: d?.name ?? '', salt });
    if (before < LANTERN_GOAL && this.total >= LANTERN_GOAL) this.emit({ e: 'lantern' });
  }

  private stepMoths(dt: number): void {
    for (const m of this.moths) {
      const ground = heightAt(m.x, m.z);
      const flying = m.pilot !== '' && m.y > ground + 1.5;
      if (flying) {
        m.charge = Math.max(0, m.charge - (m.hook ? 0.75 : 0.45) * dt);
      } else {
        // Wings soak up sun on the ground, and the outpost charges them quickly.
        const rate = this.atOutpost(m) ? 14 : 0.6 + 2 * this.daylight();
        m.charge = Math.min(MOTH.charge, m.charge + rate * dt);
      }
      if (!m.pilot && m.y > ground) m.y = Math.max(ground, m.y - 14 * dt);
    }
  }

  private stepRake(dt: number): void {
    const r = this.rake;
    if (r.st === 'lost') {
      r.wait -= dt;
      if (r.wait <= 0) {
        Object.assign(r, { ...RAKE_PAD, y: heightAt(RAKE_PAD.x, RAKE_PAD.z), st: 'idle', salt: 0, wait: 0 });
        this.emit({ e: 'rakeBack' });
      }
      return;
    }
    if (r.st === 'slung') {
      const m = this.moths.find((x) => x.hook);
      if (!m) r.st = 'idle';
      else Object.assign(r, { x: m.x, z: m.z, y: Math.max(heightAt(m.x, m.z), m.y - 9), yaw: m.yaw });
      return;
    }
    if (this.atOutpost(r) && r.salt >= 1) {
      const salt = Math.floor(r.salt);
      r.salt = 0;
      this.deposit(salt);
    }
    const b = this.blooms.find((s) => dist(s, r) < RAKE.bloomReach);
    if (b && r.salt < RAKE.hopper) {
      const got = Math.min(b.salt, RAKE.perSecond * dt, RAKE.hopper - r.salt);
      b.salt -= got;
      r.salt += got;
      r.st = 'raking';
    } else r.st = 'idle';
  }

  private stepSquall(dt: number): void {
    const s = this.squall;
    if (!s.live) {
      s.next -= dt;
      if (s.next < 25 && !this.warnedSquall) {
        this.warnedSquall = true;
        const a = this.rand() * Math.PI * 2;
        s.dx = Math.cos(a);
        s.dz = Math.sin(a);
        this.emit({ e: 'squallSoon' });
      }
      if (s.next <= 0) {
        s.live = true;
        s.next = 0;
        s.at = -WORLD_RADIUS - SQUALL.halfWidth;
      }
      return;
    }
    s.at += SQUALL.speed * dt;
    if (s.at > WORLD_RADIUS + SQUALL.halfWidth) {
      s.live = false;
      s.next = SQUALL.period;
      this.warnedSquall = false;
    }
  }

  inSquall(p: { x: number; z: number }): boolean {
    const s = this.squall;
    return s.live && Math.abs(p.x * s.dx + p.z * s.dz - s.at) < SQUALL.halfWidth;
  }

  // ── Noise and the keelback ──────────────────────────────────────────────

  /** How loud a diver is right now, from 0 to about 1. Coral carries nothing. */
  noiseOf(d: DiverSnap & { speed?: number }): number {
    if (d.st === 'down' || d.st === 'rider') return 0;
    if (d.st === 'pilot') return d.y - heightAt(d.x, d.z) < 9 ? 0.4 : 0;
    if (onReef(d.x, d.z)) return 0;
    const v = d.speed ?? 0;
    const steps = v < DIVER.sneak * 1.15 ? 0.02 : v < DIVER.walk * 1.15 ? 0.16 : 0.42;
    const cut = d.cut ? (this.built.has('cutter') ? 0.32 : 0.6) : 0;
    return Math.max(v < 0.3 ? 0 : steps, cut);
  }

  private loudest(): { x: number; z: number; heard: number } | null {
    const k = this.keel;
    let best: { x: number; z: number; heard: number } | null = null;
    const hear = (x: number, z: number, loud: number): void => {
      if (loud <= 0) return;
      const heard = loud / (1 + (Math.hypot(x - k.x, z - k.z) / 260) ** 2);
      if (!best || heard > best.heard) best = { x, z, heard };
    };
    for (const d of this.divers.values()) hear(d.x, d.z, this.noiseOf(d));
    if (this.rake.st === 'raking') hear(this.rake.x, this.rake.z, 1);
    for (const b of this.buoys) if (!onReef(b.x, b.z)) hear(b.x, b.z, 1.5);
    return best;
  }

  private setKeel(st: KeelbackState): void {
    this.keel.st = st;
    this.keel.t = 0;
  }

  private stepKeelback(dt: number): void {
    const k = this.keel;
    k.t += dt;
    if (k.st === 'warn') {
      if (k.t >= KEELBACK.warn) {
        this.struck = false;
        this.setKeel('breach');
        this.emit({ e: 'breach' });
      }
      return;
    }
    if (k.st === 'breach') {
      if (!this.struck && k.t > 0.45) {
        this.struck = true;
        this.bite();
      }
      if (k.t >= KEELBACK.breach) {
        k.anger = 0;
        // It comes down where its leap carried it.
        k.x += Math.sin(k.yaw) * BREACH_SPAN;
        k.z += Math.cos(k.yaw) * BREACH_SPAN;
        this.setKeel('rest');
      }
      return;
    }

    const heard = this.loudest();
    if (k.st === 'rest') {
      if (k.t < KEELBACK.rest) {
        this.swim(this.goal, KEELBACK.patrol, dt);
        return;
      }
      this.setKeel('patrol');
    }
    if (heard && heard.heard > 0.03) {
      k.anger = Math.min(1, k.anger + heard.heard * 0.16 * dt);
    } else k.anger = Math.max(0, k.anger - 0.045 * dt);

    if (k.st === 'patrol' && k.anger > 0.35 && heard) this.setKeel('hunt');
    if (k.st === 'hunt') {
      if (heard) this.goal = { x: heard.x, z: heard.z };
      if (k.anger < 0.12) {
        this.goal = this.wander();
        this.setKeel('patrol');
        return;
      }
      const gap = dist(k, this.goal);
      this.swim(this.goal, k.anger > 0.75 ? KEELBACK.charge : KEELBACK.hunt, dt);
      if (heard && gap < 9) {
        this.setKeel('warn');
        this.emit({ e: 'warn' });
      } else if (!heard && gap < 12) k.anger = Math.max(0, k.anger - 0.12 * dt);
      return;
    }
    if (dist(k, this.goal) < 30) this.goal = this.wander();
    this.swim(this.goal, KEELBACK.patrol, dt);
  }

  /** Patrols drift toward the crew, so a long quiet stretch still has a wake on the horizon. */
  private wander(): { x: number; z: number } {
    const crew = [...this.divers.values()].filter((d) => d.st !== 'down');
    const near = crew[Math.floor(this.rand() * crew.length)];
    const a = this.rand() * Math.PI * 2;
    const r = 130 + this.rand() * 260;
    const x = (near?.x ?? 0) + Math.cos(a) * r;
    const z = (near?.z ?? 0) + Math.sin(a) * r;
    const k = Math.min(1, (WORLD_RADIUS - 60) / Math.hypot(x, z));
    return { x: x * k, z: z * k };
  }

  /** Move toward a point, sliding around coral. */
  private swim(to: { x: number; z: number }, speed: number, dt: number): void {
    const k = this.keel;
    let want = Math.atan2(to.x - k.x, to.z - k.z);
    const turn = speed > 15 ? 1.7 : 0.9;
    // Look ahead: if coral blocks the way, bear off to whichever side is open.
    for (const off of [0, 0.5, -0.5, 1, -1, 1.6, -1.6, 2.4]) {
      const a = want + off;
      if (!onReef(k.x + Math.sin(a) * 26, k.z + Math.cos(a) * 26)) {
        want = a;
        break;
      }
    }
    const near = dist(k, to) < 28 ? 2.5 : 1;
    k.yaw = wrap(k.yaw + Math.max(-turn * near * dt, Math.min(turn * near * dt, wrap(want - k.yaw))));
    const nx = k.x + Math.sin(k.yaw) * speed * dt;
    const nz = k.z + Math.cos(k.yaw) * speed * dt;
    if (onReef(nx, nz)) {
      k.yaw = wrap(k.yaw + 2 * dt);
      return;
    }
    k.x = nx;
    k.z = nz;
  }

  private bite(): void {
    const k = this.keel;
    const ground = heightAt(k.x, k.z);
    for (const d of [...this.divers.values()]) {
      if (d.st === 'down' || dist(d, k) > KEELBACK.bite || d.y > ground + KEELBACK.biteHeight) continue;
      if (onReef(d.x, d.z)) continue;
      const m = this.moths[d.moth];
      this.down(d, 'swallowed');
      if (m) this.resetMoth(m);
    }
    for (const m of this.moths) {
      if (dist(m, k) < KEELBACK.bite && m.y < ground + KEELBACK.biteHeight && !this.atOutpost(m)) this.resetMoth(m);
    }
    const r = this.rake;
    if (r.st !== 'lost' && dist(r, k) < KEELBACK.bite + 4 && r.y < ground + KEELBACK.biteHeight) {
      for (const m of this.moths) m.hook = false;
      r.st = 'lost';
      r.salt = 0;
      r.wait = RAKE.rebuild;
      this.emit({ e: 'rakeLost' });
    }
    this.sweep(this.buoys, (b) => dist(b, k) < KEELBACK.bite + 3);
  }

  /** A swallowed moth is replaced on its own pad. */
  private resetMoth(m: MothSnap): void {
    for (const id of [m.pilot, m.rider]) {
      const d = this.divers.get(id);
      if (d) this.down(d, 'swallowed');
    }
    const p = PADS[this.moths.indexOf(m)]!;
    if (m.hook) this.dropRake(m);
    Object.assign(m, { ...p, y: heightAt(p.x, p.z), pitch: 0, roll: 0, charge: 40, pilot: '', rider: '' });
  }

  // ── Output ──────────────────────────────────────────────────────────────

  /** The whole room for the wire, rounded. Drains the event list. */
  snapshot(): Snapshot {
    const r2 = (n: number): number => Math.round(n * 100) / 100;
    const round = <T extends object>(o: T): T =>
      Object.fromEntries(Object.entries(o).map(([k, v]) => [k, typeof v === 'number' ? r2(v) : v])) as T;
    const events = this.events;
    this.events = [];
    return {
      t: r2(this.time),
      divers: [...this.divers.values()].map(({ budget: _b, speed: _s, moved: _m, ...d }) => round(d)),
      moths: this.moths.map(round),
      rake: round(this.rake),
      keel: round(this.keel),
      blooms: this.blooms.map(round),
      buoys: this.buoys.map(round),
      dew: this.dew.map((t) => (t > 0 ? 0 : 1)),
      squall: round(this.squall),
      bank: Math.floor(this.bank),
      total: Math.floor(this.total),
      built: [...this.built],
      events,
    };
  }
}

/** Ground covered by one breach, from the hole it leaves to the hole it makes. */
export const BREACH_SPAN = 58;

/** Position in the day, 0 to 1. 0.25 is sunrise and 0.75 sunset. */
export const dayPhase = (t: number): number => (DAY_START + t / DAY_LENGTH) % 1;
export const sunHeight = (t: number): number => Math.sin((dayPhase(t) - 0.25) * Math.PI * 2);
export const daylightAt = (t: number): number => Math.min(1, Math.max(0, sunHeight(t) * 2 + 0.35));
