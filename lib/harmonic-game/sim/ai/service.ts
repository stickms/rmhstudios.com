/**
 * The per-world enemy AI service (plan H2.2): squads, the lazily built navigation graph, the
 * hearing of the player's gunshots, and the AI event stream (tests, audio and the HUD tap it).
 * Reached with `enemyAi(world)`; created by the first NPC to spawn, so a level with no enemies
 * pays nothing and `sim/index.ts` needs no hook.
 */
import type { Vec3 } from '../../../tf2-game/core/vec';
import type { SpWorld } from '../../../sp-game/world/sp-world';
import { harmonicSim } from '../index';
import { WEAPONS } from '../weapon-table';
import {
  HEARING_GUNSHOT_RADIUS,
  HEARING_MELEE_RADIUS,
  NPC_HULL_HALF_WIDTH,
  NPC_HULL_HEIGHT,
} from './constants';
import { buildWorldNav, type HullBody, type NavGraph } from './nav';
import { Squad } from './squad';
import type { BrainState } from './brain';

export type AiEvent =
  | { type: 'state'; npc: number; from: BrainState; to: BrainState; time: number }
  | { type: 'shot'; npc: number; time: number; hitPlayer: boolean; spread: number }
  | { type: 'telegraph'; npc: number; time: number; from: Vec3; to: Vec3 }
  | { type: 'sniper'; npc: number; time: number; hitPlayer: boolean }
  | { type: 'death'; npc: number; time: number }
  /** A tuned trooper's lamp dragged these entity ids into the player's layer (H4.6). */
  | { type: 'lamp'; npc: number; time: number; pulled: number[] }
  /** Voss laid down his weapon (H4.6). */
  | { type: 'surrender'; npc: number; time: number };

export type AiListener = (ev: AiEvent) => void;

/** What the service needs from an NPC to make noise reach it. */
export interface Listener {
  readonly removed: boolean;
  readonly dead: boolean;
  readonly origin: Vec3;
  hearNoise(pos: Vec3): void;
}

const HULL: HullBody = {
  id: -1,
  mins: { x: -NPC_HULL_HALF_WIDTH, y: -NPC_HULL_HALF_WIDTH, z: 0 },
  maxs: { x: NPC_HULL_HALF_WIDTH, y: NPC_HULL_HALF_WIDTH, z: NPC_HULL_HEIGHT },
};

export class EnemyAi {
  readonly squads = new Map<string, Squad>();
  readonly npcs = new Set<Listener>();
  private navGraph: NavGraph | null = null;
  private readonly listeners = new Set<AiListener>();
  private bound = false;

  constructor(readonly world: SpWorld) {}

  squad(name: string): Squad {
    let s = this.squads.get(name);
    if (!s) this.squads.set(name, (s = new Squad(name)));
    return s;
  }

  /** The info_node graph, linked on first use (all entities exist by then). */
  nav(): NavGraph {
    return (this.navGraph ??= buildWorldNav(this.world, HULL));
  }

  on(fn: AiListener): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  emit(ev: AiEvent): void {
    for (const fn of this.listeners) fn(ev);
  }

  /** A noise the enemies can hear: everything alive within `radius` is told where it came from. */
  makeNoise(pos: Vec3, radius: number): void {
    const r2 = radius * radius;
    for (const n of this.npcs) {
      if (n.removed || n.dead) continue;
      const dx = n.origin.x - pos.x;
      const dy = n.origin.y - pos.y;
      const dz = n.origin.z - pos.z;
      if (dx * dx + dy * dy + dz * dz <= r2) n.hearNoise(pos);
    }
  }

  /** Subscribes to the player's weapon events once the Harmonic sim exists (called each NPC tick). */
  bind(): void {
    if (this.bound) return;
    const sim = harmonicSim(this.world);
    if (!sim) return;
    this.bound = true;
    sim.weapons.on((ev) => {
      if (ev.type !== 'fire') return;
      const melee = WEAPONS[ev.weapon].kind === 'melee';
      this.makeNoise(
        this.world.player.origin,
        melee ? HEARING_MELEE_RADIUS : HEARING_GUNSHOT_RADIUS,
      );
    });
  }
}

const services = new WeakMap<SpWorld, EnemyAi>();

export function enemyAi(world: SpWorld): EnemyAi {
  let s = services.get(world);
  if (!s) services.set(world, (s = new EnemyAi(world)));
  return s;
}

export function existingEnemyAi(world: SpWorld): EnemyAi | null {
  return services.get(world) ?? null;
}
