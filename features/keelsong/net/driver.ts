/** The game screen talks to a Driver and never knows whether the World is in this tab or on the hub. */
import { TICK_HZ } from '../engine/config';
import type { Action, PoseInput, Snapshot } from '../engine/types';
import { World } from '../engine/world';

export type LinkState = 'live' | 'lost' | 'outdated' | 'gone';

export interface Driver {
  readonly id: string;
  /** Crew code, or empty when playing alone. */
  readonly code: string;
  pose(p: PoseInput): void;
  act(a: Action): void;
  /** Solo only: advances the local World. The hub keeps its own clock. */
  update(dt: number): void;
  close(): void;
}

export interface DriverSink {
  snapshot(s: Snapshot): void;
  link(state: LinkState): void;
}

export class SoloDriver implements Driver {
  readonly id = 'solo';
  readonly code = '';
  readonly world: World;
  private debt = 0;

  constructor(
    name: string,
    private readonly sink: DriverSink,
    seed = Math.floor(Math.random() * 1e9),
  ) {
    this.world = new World(seed);
    this.world.join(this.id, name);
    sink.snapshot(this.world.snapshot());
  }

  pose(p: PoseInput): void {
    this.world.pose(this.id, p);
  }
  act(a: Action): void {
    this.world.act(this.id, a);
  }
  update(dt: number): void {
    const step = 1 / TICK_HZ;
    this.debt = Math.min(0.5, this.debt + dt);
    let stepped = false;
    while (this.debt >= step) {
      this.debt -= step;
      this.world.step(step);
      stepped = true;
    }
    if (stepped) this.sink.snapshot(this.world.snapshot());
  }
  close(): void {}
}
