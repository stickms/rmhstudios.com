/**
 * Evolve's world: a walled square with food, a light and predators, and a population of agents whose controllers are
 * compiled genomes (brain.ts). Each agent senses food, the nearest predator and the light with a pair of eyes set 35
 * degrees either side of its heading, drives two motors (Braitenberg 1984's vehicle), eats what it touches, pays for
 * moving and for every neuron and connection it carries, and dies when its energy runs out or a predator reaches it.
 *
 * A generation lives for `lifetime` ticks of 10 ms (5 brain steps each). Food grows mostly near the light, so the light
 * is a cue worth following; the light moves every generation, so following it beats remembering where it was. At the
 * end, agents are ranked by food eaten (survival breaks ties) and the next generation is drawn by tournaments of three,
 * with the best two copied unchanged; every other child is a mutated copy of its parent (genome.ts).
 *
 * Seeded and deterministic. Pure TS, no DOM.
 */
import { clamp, clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import { BRAIN_DT, compileBrain, motorSpeeds, stepBrain } from './brain';
import type { Brain } from './brain';
import { cloneGenome, mutate, randomGenome } from './genome';
import type { Genome } from './genome';

export const WORLD = 800;
export const TICK_MS = 10;
const SUBSTEPS = Math.round(TICK_MS / BRAIN_DT);
const EYE = (35 * Math.PI) / 180;
const AGENT_R = 5;
const EAT_R = 9;
const MAX_SPEED = 90; // units per second
const TURN = 4; // rad per second at full differential
const FOOD_RANGE = 180;
const PRED_RANGE = 220;
const PRED_SPEED = 56;
const PRED_CATCH = 11;
const PRED_REST_MS = 800;
const CELL = 60;
const GRID = Math.ceil(WORLD / CELL);

export interface WorldConfig {
  population: number;
  predators: number;
  /** Food items per agent. */
  food: number;
  /** Mutation rate multiplier. */
  mutation: number;
  /** Membrane noise in the agents' neurons, threshold units per step. */
  noise: number;
  /** Ticks per generation. */
  lifetime: number;
  seed: number;
}

export const DEFAULT_WORLD: WorldConfig = {
  population: 300,
  predators: 2,
  food: 0.5,
  mutation: 1,
  noise: 0.05,
  lifetime: 1000,
  seed: 1,
};

export interface Agent {
  genome: Genome;
  brain: Brain;
  x: number;
  y: number;
  heading: number;
  energy: number;
  alive: boolean;
  eaten: number;
  lived: number;
  cause: 'alive' | 'starved' | 'caught';
  /** The food it last saw; looked up again every other tick. */
  target: number;
}

export interface Predator {
  x: number;
  y: number;
  heading: number;
  rest: number;
}

export interface GenerationStats {
  generation: number;
  best: number;
  mean: number;
  meanHidden: number;
  meanConns: number;
  maxHidden: number;
  /** Share of the generation carrying at least one module duplication in its line. */
  duplicated: number;
  caught: number;
  starved: number;
}

const GAUSS_N = 1 << 12;

export class World {
  cfg: WorldConfig;
  rand: () => number;
  gauss: Float32Array;
  generation = 0;
  tick = 0;
  agents: Agent[] = [];
  predators: Predator[] = [];
  food: Float32Array = new Float32Array(0);
  nFood = 0;
  light = { x: WORLD / 2, y: WORLD / 2 };
  history: GenerationStats[] = [];
  private grid: Int32Array[] = [];
  private senses = new Float32Array(6);

  constructor(cfg: WorldConfig = DEFAULT_WORLD, genomes?: Genome[]) {
    this.cfg = { ...cfg };
    this.rand = mulberry32(cfg.seed);
    this.gauss = new Float32Array(GAUSS_N);
    for (let i = 0; i < GAUSS_N; i += 2) {
      const r = Math.sqrt(-2 * Math.log(Math.max(this.rand(), 1e-12)));
      const a = 2 * Math.PI * this.rand();
      this.gauss[i] = r * Math.cos(a);
      this.gauss[i + 1] = r * Math.sin(a);
    }
    const gs = genomes ?? Array.from({ length: cfg.population }, () => randomGenome(this.rand));
    this.startGeneration(gs);
  }

  /** Places the agents, the predators, the light and the food for a new generation. */
  startGeneration(genomes: Genome[]) {
    const r = this.rand;
    this.tick = 0;
    this.light = { x: 120 + r() * (WORLD - 240), y: 120 + r() * (WORLD - 240) };
    this.agents = genomes.map((genome) => ({
      genome,
      brain: compileBrain(genome),
      x: 20 + r() * (WORLD - 40),
      y: 20 + r() * (WORLD - 40),
      heading: r() * Math.PI * 2,
      energy: 1,
      alive: true,
      eaten: 0,
      lived: 0,
      cause: 'alive',
      target: -1,
    }));
    this.predators = Array.from({ length: this.cfg.predators }, () => ({
      x: r() * WORLD,
      y: r() * WORLD,
      heading: r() * Math.PI * 2,
      rest: 0,
    }));
    this.nFood = Math.max(10, Math.round(genomes.length * this.cfg.food));
    this.food = new Float32Array(this.nFood * 2);
    for (let i = 0; i < this.nFood; i++) this.placeFood(i);
    this.rebuildGrid();
  }

  private placeFood(i: number) {
    const r = this.rand;
    let x: number;
    let y: number;
    if (r() < 0.7) {
      // near the light: a Gaussian of 110 units around it
      const rad = Math.sqrt(-2 * Math.log(Math.max(r(), 1e-9))) * 110;
      const a = r() * Math.PI * 2;
      x = this.light.x + Math.cos(a) * rad;
      y = this.light.y + Math.sin(a) * rad;
    } else {
      x = r() * WORLD;
      y = r() * WORLD;
    }
    this.food[i * 2] = clamp(x, 4, WORLD - 4);
    this.food[i * 2 + 1] = clamp(y, 4, WORLD - 4);
  }

  private rebuildGrid() {
    const lists: number[][] = Array.from({ length: GRID * GRID }, () => []);
    for (let i = 0; i < this.nFood; i++) lists[this.cellOf(this.food[i * 2]!, this.food[i * 2 + 1]!)]!.push(i);
    this.grid = lists.map((l) => Int32Array.from(l));
  }
  private cellOf(x: number, y: number) {
    return clamp(Math.floor(y / CELL), 0, GRID - 1) * GRID + clamp(Math.floor(x / CELL), 0, GRID - 1);
  }

  /** Nearest food within `FOOD_RANGE`, as an index, or -1. */
  private nearestFood(x: number, y: number): number {
    const reach = Math.ceil(FOOD_RANGE / CELL);
    const cx = Math.floor(x / CELL);
    const cy = Math.floor(y / CELL);
    let best = -1;
    let bd = FOOD_RANGE * FOOD_RANGE;
    for (let gy = Math.max(0, cy - reach); gy <= Math.min(GRID - 1, cy + reach); gy++) {
      for (let gx = Math.max(0, cx - reach); gx <= Math.min(GRID - 1, cx + reach); gx++) {
        const cell = this.grid[gy * GRID + gx]!;
        for (let k = 0; k < cell.length; k++) {
          const i = cell[k]!;
          const dx = this.food[i * 2]! - x;
          const dy = this.food[i * 2 + 1]! - y;
          const d = dx * dx + dy * dy;
          if (d < bd) {
            bd = d;
            best = i;
          }
        }
      }
    }
    return best;
  }

  /** Eyes: each sees a target in proportion to closeness and to how directly the eye faces it. */
  private see(a: Agent, tx: number, ty: number, range: number, out: number) {
    const dx = tx - a.x;
    const dy = ty - a.y;
    const d = Math.sqrt(dx * dx + dy * dy);
    if (d > range) {
      this.senses[out] = 0;
      this.senses[out + 1] = 0;
      return;
    }
    const near = range === Infinity ? Math.exp(-d / 400) : 1 - d / range;
    const ang = Math.atan2(dy, dx) - a.heading;
    this.senses[out] = near * (0.5 + 0.5 * Math.cos(ang + EYE));
    this.senses[out + 1] = near * (0.5 + 0.5 * Math.cos(ang - EYE));
  }

  /** One 10 ms tick of the whole world. Returns true when the generation has ended. */
  step(): boolean {
    const dt = TICK_MS / 1000;
    const { cfg } = this;
    const cost = 0.06;
    for (let ai = 0; ai < this.agents.length; ai++) {
      const a = this.agents[ai]!;
      if (!a.alive) continue;
      if (((ai ^ this.tick) & 1) === 0 || a.target < 0) a.target = this.nearestFood(a.x, a.y);
      const f = a.target;
      if (f >= 0) this.see(a, this.food[f * 2]!, this.food[f * 2 + 1]!, FOOD_RANGE, 0);
      else this.senses[0] = this.senses[1] = 0;
      let pd = Infinity;
      let pi = -1;
      for (let k = 0; k < this.predators.length; k++) {
        const p = this.predators[k]!;
        const ex = p.x - a.x;
        const ey = p.y - a.y;
        const d = ex * ex + ey * ey;
        if (d < pd) {
          pd = d;
          pi = k;
        }
      }
      if (pi >= 0) this.see(a, this.predators[pi]!.x, this.predators[pi]!.y, PRED_RANGE, 2);
      else this.senses[2] = this.senses[3] = 0;
      this.see(a, this.light.x, this.light.y, Infinity, 4);
      for (let s = 0; s < SUBSTEPS; s++) stepBrain(a.brain, this.senses, cfg.noise, this.rand, this.gauss);
      const [ml, mr] = motorSpeeds(a.brain);
      // Turning follows the difference between the motors, speed their mean, held to full speed.
      a.heading += clamp(ml - mr, -1.5, 1.5) * TURN * dt;
      const drive = clamp01((ml + mr) / 2);
      const sp = drive * MAX_SPEED;
      a.x += Math.cos(a.heading) * sp * dt;
      a.y += Math.sin(a.heading) * sp * dt;
      if (a.x < AGENT_R || a.x > WORLD - AGENT_R) {
        a.x = clamp(a.x, AGENT_R, WORLD - AGENT_R);
        a.heading = Math.PI - a.heading;
      }
      if (a.y < AGENT_R || a.y > WORLD - AGENT_R) {
        a.y = clamp(a.y, AGENT_R, WORLD - AGENT_R);
        a.heading = -a.heading;
      }
      // Metabolism: a resting cost, the cost of moving, and the cost of the brain itself.
      a.energy -= dt * (cost + 0.05 * drive + 0.004 * a.genome.hidden.length + 0.0004 * a.genome.conns.length);
      a.lived++;
      if (f >= 0) {
        const dx = this.food[f * 2]! - a.x;
        const dy = this.food[f * 2 + 1]! - a.y;
        if (dx * dx + dy * dy < EAT_R * EAT_R) {
          a.eaten++;
          a.energy = Math.min(2, a.energy + 0.35);
          this.moveFood(f);
        }
      }
      if (a.energy <= 0) {
        a.alive = false;
        a.cause = 'starved';
      }
    }
    this.stepPredators(dt);
    this.tick++;
    return this.tick >= cfg.lifetime || !this.agents.some((a) => a.alive);
  }

  private moveFood(i: number) {
    const before = this.cellOf(this.food[i * 2]!, this.food[i * 2 + 1]!);
    this.placeFood(i);
    const after = this.cellOf(this.food[i * 2]!, this.food[i * 2 + 1]!);
    if (before === after) return;
    this.grid[before] = this.grid[before]!.filter((k) => k !== i);
    const g = new Int32Array(this.grid[after]!.length + 1);
    g.set(this.grid[after]!);
    g[g.length - 1] = i;
    this.grid[after] = g;
  }

  private stepPredators(dt: number) {
    for (const p of this.predators) {
      if (p.rest > 0) {
        p.rest -= dt * 1000;
        continue;
      }
      let target: Agent | null = null;
      let bd = PRED_RANGE;
      for (const a of this.agents) {
        if (!a.alive) continue;
        const ex = a.x - p.x;
        const ey = a.y - p.y;
        const d = Math.sqrt(ex * ex + ey * ey);
        if (d < bd) {
          bd = d;
          target = a;
        }
      }
      if (target) {
        const want = Math.atan2(target.y - p.y, target.x - p.x);
        let turn = want - p.heading;
        turn = Math.atan2(Math.sin(turn), Math.cos(turn));
        p.heading += clamp(turn, -3 * dt, 3 * dt);
      } else p.heading += (this.rand() - 0.5) * 2 * dt;
      p.x = clamp(p.x + Math.cos(p.heading) * PRED_SPEED * dt, 0, WORLD);
      p.y = clamp(p.y + Math.sin(p.heading) * PRED_SPEED * dt, 0, WORLD);
      if (p.x <= 0 || p.x >= WORLD || p.y <= 0 || p.y >= WORLD) p.heading += Math.PI / 2;
      if (target && bd < PRED_CATCH) {
        target.alive = false;
        target.cause = 'caught';
        p.rest = PRED_REST_MS;
      }
    }
  }

  fitness(a: Agent): number {
    return a.eaten + (0.5 * a.lived) / this.cfg.lifetime;
  }

  /** Ends the generation: records its statistics and breeds the next. */
  endGeneration(): GenerationStats {
    const r = this.rand;
    const fit = this.agents.map((a) => this.fitness(a));
    const order = fit.map((_, i) => i).sort((a, b) => fit[b]! - fit[a]! || a - b);
    const n = this.agents.length;
    const stats: GenerationStats = {
      generation: this.generation,
      best: fit[order[0]!]!,
      mean: fit.reduce((s, f) => s + f, 0) / n,
      meanHidden: this.agents.reduce((s, a) => s + a.genome.hidden.length, 0) / n,
      meanConns: this.agents.reduce((s, a) => s + a.genome.conns.length, 0) / n,
      maxHidden: Math.max(...this.agents.map((a) => a.genome.hidden.length)),
      duplicated: this.agents.filter((a) => a.genome.duplications > 0).length / n,
      caught: this.agents.filter((a) => a.cause === 'caught').length,
      starved: this.agents.filter((a) => a.cause === 'starved').length,
    };
    this.history.push(stats);
    const size = this.cfg.population;
    const next: Genome[] = [];
    for (let e = 0; e < Math.min(2, n); e++) next.push(cloneGenome(this.agents[order[e]!]!.genome));
    while (next.length < size) {
      let best = Math.floor(r() * n);
      for (let k = 0; k < 2; k++) {
        const c = Math.floor(r() * n);
        if (fit[c]! > fit[best]!) best = c;
      }
      next.push(mutate(cloneGenome(this.agents[best]!.genome), r, { rate: this.cfg.mutation }));
    }
    this.generation++;
    this.startGeneration(next);
    return stats;
  }

  /** Applies a new configuration; the population size and the predators change at the next generation. */
  configure(cfg: Partial<WorldConfig>) {
    this.cfg = { ...this.cfg, ...cfg };
  }

  /** Runs whole generations without drawing; for the worker's fast mode and for tests. */
  runGeneration(): GenerationStats {
    while (!this.step()) {
      /* the tick is the work */
    }
    return this.endGeneration();
  }
}
