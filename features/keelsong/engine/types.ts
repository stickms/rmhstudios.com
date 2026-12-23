import type { UpgradeId } from './config';

/** What a client says about itself, POSE_HZ times a second. */
export interface PoseInput {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  roll: number;
  /** Holding the cutter down. */
  cut: boolean;
}

export type Action =
  | { a: 'use' }
  | { a: 'hook' }
  | { a: 'buoy' }
  | { a: 'buy'; id: UpgradeId }
  | { a: 'buyBuoy' };

export type DiverState = 'foot' | 'pilot' | 'rider' | 'down';

export interface DiverSnap {
  id: string;
  name: string;
  /** Sail colour index, stable for the length of a stay. */
  c: number;
  st: DiverState;
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  roll: number;
  hp: number;
  water: number;
  salt: number;
  buoys: number;
  cut: boolean;
  /** Moth index while flying, or -1. */
  moth: number;
  /** Seconds until respawn while down. */
  wait: number;
  /** Raised each time the server moves a diver (respawn, landing, correction). The client then takes the pose. */
  warp: number;
}

export interface MothSnap {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  roll: number;
  charge: number;
  /** Diver id of the pilot, or empty. */
  pilot: string;
  rider: string;
  hook: boolean;
}

export interface RakeSnap {
  x: number;
  y: number;
  z: number;
  yaw: number;
  salt: number;
  st: 'idle' | 'slung' | 'raking' | 'lost';
  wait: number;
}

export type KeelbackState = 'patrol' | 'hunt' | 'warn' | 'breach' | 'rest';
export interface KeelbackSnap {
  x: number;
  z: number;
  yaw: number;
  st: KeelbackState;
  /** Seconds in this state. */
  t: number;
  /** 0 to 1: how sure it is of where the noise is. */
  anger: number;
}

export interface BloomSnap {
  id: number;
  x: number;
  z: number;
  salt: number;
  max: number;
}
export interface BuoySnap {
  id: number;
  x: number;
  z: number;
  left: number;
}
export interface SquallSnap {
  /** Unit heading of the front and its signed distance along it. */
  dx: number;
  dz: number;
  at: number;
  live: boolean;
  /** Seconds until the next one while quiet. */
  next: number;
}

export type WorldEvent =
  | { e: 'join' | 'leave'; name: string }
  | { e: 'swallowed' | 'thirst' | 'squall' | 'crash'; who: string; name: string; lost: number }
  | { e: 'bank'; who: string; name: string; salt: number }
  | { e: 'dew'; who: string }
  | { e: 'rakeLost' | 'rakeBack' | 'lantern' | 'squallSoon' | 'warn' | 'breach' }
  | { e: 'built'; id: UpgradeId; name: string }
  | { e: 'denied'; who: string; why: 'salt' | 'charge' | 'full' };

export interface Snapshot {
  t: number;
  divers: DiverSnap[];
  moths: MothSnap[];
  rake: RakeSnap;
  keel: KeelbackSnap;
  blooms: BloomSnap[];
  buoys: BuoySnap[];
  dew: number[];
  squall: SquallSnap;
  bank: number;
  /** Everything ever banked, which is what lights the lantern. Spending does not lower it. */
  total: number;
  built: UpgradeId[];
  events: WorldEvent[];
}
