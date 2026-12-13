/**
 * Evolve's engine host: owns the World, steps it on a timer, and posts frames and generation results. Watch mode runs
 * the world in real time (100 ticks a second); fast mode runs it as fast as it goes for 40 ms of every 50 and posts a
 * snapshot every 100 ms. Nothing is scheduled while paused.
 */
import { DEFAULT_WORLD, TICK_MS, World } from '@/lib/adaptive-intelligence/lab/world';
import type { WorldConfig } from '@/lib/adaptive-intelligence/lab/world';
import type { AgentInfo, EvolveIn, EvolveMode, EvolveOut } from './protocol';

type Post = (msg: EvolveOut, transfer?: Transferable[]) => void;

export function createEvolveHost(post: Post) {
  let world = new World(DEFAULT_WORLD);
  let running = false;
  let mode: EvolveMode = 'watch';
  let timer: ReturnType<typeof setTimeout> | null = null;
  let last = 0;
  let owed = 0;
  let selected = 0;
  let lastSnap = 0;
  const gens: number[] = [];
  const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());

  function info(i: number): AgentInfo | null {
    const a = world.agents[i];
    if (!a) return null;
    return { index: i, genome: a.genome, eaten: a.eaten, energy: a.energy, alive: a.alive, cause: a.cause };
  }

  function sendBrain() {
    const i = info(selected);
    if (i) post({ type: 'brain', info: i });
  }

  function frame() {
    const n = world.agents.length;
    const agents = new Float32Array(n * 4);
    for (let i = 0; i < n; i++) {
      const a = world.agents[i]!;
      agents[i * 4] = a.x;
      agents[i * 4 + 1] = a.y;
      agents[i * 4 + 2] = a.heading;
      agents[i * 4 + 3] = a.alive ? 1 : 0;
    }
    const food = world.food.slice(0, world.nFood * 2);
    const predators = new Float32Array(world.predators.length * 3);
    world.predators.forEach((p, k) => {
      predators[k * 3] = p.x;
      predators[k * 3 + 1] = p.y;
      predators[k * 3 + 2] = p.heading;
    });
    const a = world.agents[selected];
    const fired = a ? a.brain.fired.slice() : new Uint8Array(0);
    if (a) a.brain.fired.fill(0);
    const t = now();
    while (gens.length && gens[0]! < t - 60_000) gens.shift();
    post(
      {
        type: 'frame',
        generation: world.generation,
        tick: world.tick,
        lifetime: world.cfg.lifetime,
        agents,
        food,
        predators,
        light: { ...world.light },
        selected,
        fired,
        info: info(selected),
        running,
        rate: mode === 'fast' && running ? gens.length : 0,
      },
      [agents.buffer, food.buffer, predators.buffer, fired.buffer],
    );
  }

  function endGeneration() {
    const stats = world.endGeneration();
    gens.push(now());
    post({ type: 'generation', stats });
    // The best of the last generation is copied unchanged into slot 0 of the next: follow it.
    selected = 0;
    sendBrain();
  }

  function advance(): void {
    if (world.step()) endGeneration();
  }

  function tick() {
    timer = null;
    if (!running) return;
    const t = now();
    if (mode === 'watch') {
      const want = Math.min(10, owed + (t - last) / TICK_MS);
      last = t;
      let n = Math.floor(want);
      owed = want - n;
      const t0 = now();
      while (n-- > 0 && now() - t0 < 12) advance();
      frame();
      timer = setTimeout(tick, 16);
    } else {
      const t0 = now();
      while (now() - t0 < 40) {
        for (let k = 0; k < 20; k++) advance();
      }
      if (t - lastSnap > 100) {
        lastSnap = t;
        frame();
      }
      timer = setTimeout(tick, 10);
    }
  }

  function start() {
    if (running) return;
    running = true;
    last = now();
    owed = 0;
    timer = setTimeout(tick, 0);
  }
  function stop() {
    running = false;
    if (timer) clearTimeout(timer);
    timer = null;
  }

  function reset(cfg: WorldConfig) {
    world = new World(cfg);
    selected = 0;
    gens.length = 0;
    sendBrain();
    frame();
  }

  return {
    onMessage(msg: EvolveIn) {
      switch (msg.type) {
        case 'init':
        case 'reset':
          reset(msg.cfg);
          break;
        case 'run':
          start();
          break;
        case 'pause':
          stop();
          frame();
          break;
        case 'step':
          stop();
          advance();
          frame();
          break;
        case 'mode':
          mode = msg.mode;
          last = now();
          owed = 0;
          break;
        case 'select':
          if (world.agents[msg.index]) {
            selected = msg.index;
            world.agents[selected]!.brain.fired.fill(0);
            sendBrain();
            if (!running) frame();
          }
          break;
        case 'pick': {
          let best = -1;
          let bd = 30 * 30;
          world.agents.forEach((a, i) => {
            if (!a.alive) return;
            const d = (a.x - msg.x) ** 2 + (a.y - msg.y) ** 2;
            if (d < bd) {
              bd = d;
              best = i;
            }
          });
          if (best >= 0) {
            selected = best;
            sendBrain();
            if (!running) frame();
          }
          break;
        }
        case 'config':
          world.configure(msg.cfg);
          break;
      }
    },
    dispose() {
      stop();
    },
  };
}
