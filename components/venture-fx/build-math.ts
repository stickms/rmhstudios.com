/**
 * The agentic build's choreography, kept pure so it can be tested without a DOM: which agent builds which part, when,
 * and where each cursor enters and leaves.
 */

export interface BuildAgentRef {
  name: string;
}

/**
 * The agent index for each part. A part whose `data-fx-build` value names an agent (case-insensitive) goes to that
 * agent; the rest are dealt to whoever has the fewest parts so far (ties to the lowest index), so the swarm shares
 * the work evenly.
 */
export function assignParts(partAgents: readonly (string | null | undefined)[], agents: readonly BuildAgentRef[]): number[] {
  if (agents.length === 0) return partAgents.map(() => -1);
  const byName = new Map(agents.map((a, i) => [a.name.trim().toLowerCase(), i]));
  const load = new Array<number>(agents.length).fill(0);
  const out = new Array<number>(partAgents.length).fill(-1);
  partAgents.forEach((name, p) => {
    const i = name ? byName.get(name.trim().toLowerCase()) : undefined;
    if (i !== undefined) {
      out[p] = i;
      load[i]!++;
    }
  });
  partAgents.forEach((_, p) => {
    if (out[p] !== -1) return;
    let best = 0;
    for (let i = 1; i < load.length; i++) if (load[i]! < load[best]!) best = i;
    out[p] = best;
    load[best]!++;
  });
  return out;
}

export interface BuildStep {
  agent: number;
  part: number;
  /** Seconds from the start: when the cursor sets off for the part, when it reaches it and when the part is built. */
  depart: number;
  arrive: number;
  done: number;
}

export interface ScheduleOptions {
  /** Seconds a cursor flies between parts. */
  travel?: number;
  /** Seconds it spends building a part. */
  work?: number;
  /** Seconds between one agent setting off and the next. */
  stagger?: number;
  /** Cap on the whole build, seconds: steps are scaled down to fit. */
  maxTotal?: number;
}

/** Each agent builds its parts in document order, one after another; agents start `stagger` apart. */
export function buildSchedule(assignment: readonly number[], agentCount: number, o: ScheduleOptions = {}): BuildStep[] {
  const travel0 = o.travel ?? 0.7;
  const work0 = o.work ?? 0.6;
  const stagger0 = o.stagger ?? 0.18;
  const maxTotal = o.maxTotal ?? 5;
  const perAgent = new Array<number>(Math.max(agentCount, 0)).fill(0);
  assignment.forEach((a) => {
    if (a >= 0 && a < agentCount) perAgent[a]!++;
  });
  const longest = Math.max(0, ...perAgent);
  const natural = (agentCount - 1) * stagger0 + longest * (travel0 + work0);
  const k = natural > maxTotal && natural > 0 ? maxTotal / natural : 1;
  const travel = travel0 * k;
  const work = work0 * k;
  const stagger = stagger0 * k;
  const clock = perAgent.map((_, i) => i * stagger);
  const steps: BuildStep[] = [];
  assignment.forEach((a, part) => {
    if (a < 0 || a >= agentCount) return;
    const depart = clock[a]!;
    const arrive = depart + travel;
    const done = arrive + work;
    clock[a] = done;
    steps.push({ agent: a, part, depart, arrive, done });
  });
  return steps;
}

/** The total length of a schedule, seconds. */
export function scheduleLength(steps: readonly BuildStep[]): number {
  return steps.reduce((m, s) => Math.max(m, s.done), 0);
}

/**
 * Where agent `i` of `count` enters (and later leaves) a `w` x `h` box: just outside it, spread round the four sides
 * (left, right, bottom, top, then again further along), so the swarm converges from every direction.
 */
export function entryPoint(i: number, count: number, w: number, h: number, margin = 48): { x: number; y: number } {
  const side = i % 4;
  const lap = Math.floor(i / 4);
  const laps = Math.max(1, Math.ceil(count / 4));
  const f = (lap + 0.5) / laps;
  const along = 0.15 + 0.7 * ((f + side * 0.37) % 1);
  switch (side) {
    case 0:
      return { x: -margin, y: along * h };
    case 1:
      return { x: w + margin, y: along * h };
    case 2:
      return { x: along * w, y: h + margin };
    default:
      return { x: along * w, y: -margin };
  }
}
