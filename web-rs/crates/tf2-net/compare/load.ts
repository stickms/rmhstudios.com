/** Loading and measuring: the stages and their share, the frame rate, and the traces of the camera and of a body. */
import { FpsMeter, LOAD_STAGES, ProgressTracker, ragdollTrace, wallTrace } from '@/lib/tf2-game/client/game-client';
import { roomCollision } from '@/lib/tf2-game/server/match.test-support';
import { vec3 } from '@/lib/tf2-game/core/vec';
import { dice, tiny, type Dice } from './base';

type Json = unknown;

function one(d: Dice): { ask: Json; got: Json } {
  const steps: Json[] = [];
  const got: Json[] = [];
  const skipped = LOAD_STAGES.filter(() => d.odds(0.2));
  const progress = new ProgressTracker(() => {}, skipped);
  const meter = new FpsMeter();
  const room = roomCollision();
  const [camera, body] = [wallTrace(room as never), ragdollTrace(room as never)];
  const at = () => vec3(Math.round(d.next() * 1800 - 900), Math.round(d.next() * 1800 - 900), Math.round(d.next() * 400 + 10));
  for (let n = 40; n > 0; n--) {
    const kind = d.upTo(6);
    const stage = d.pick(LOAD_STAGES);
    if (kind === 0) {
      const total = d.pick([0, 1, 4, 7.5]);
      steps.push(['begin', stage, total]);
      progress.begin(stage, total);
    } else if (kind === 1) {
      const [done, total] = [d.pick([0, 0.5, 2, 9]), d.pick([null, 0, 3, 8])];
      steps.push(['step', stage, done, total]);
      progress.step(stage, done, total ?? undefined);
    } else if (kind === 2) {
      steps.push(['finish', stage]);
      progress.finish(stage);
    } else if (kind === 3) {
      const ms = d.pick([0, -1, 16.7, 8.25, 33, 300]);
      const phase = d.ms(0, 9);
      steps.push(['frame', ms, phase]);
      for (let i = 0; i < 20; i++) meter.sample(ms);
      meter.phase('sim', phase);
    } else {
      const [start, end] = [at(), at()];
      steps.push([kind === 4 ? 'camera' : 'body', [start.x, start.y, start.z], [end.x, end.y, end.z]]);
      if (kind === 4) {
        const out = vec3();
        const { fraction } = camera(start, end, out);
        got.push([out.x, out.y, out.z, fraction]);
      } else {
        const t = body(start, end, 4);
        got.push([t.fraction, t.endPos.x, t.endPos.y, t.endPos.z, t.normal.x, t.normal.y, t.normal.z, t.startSolid]);
      }
      continue;
    }
    const p = progress.progress;
    got.push([p.fraction, LOAD_STAGES.map((s) => [p.stages[s].state, p.stages[s].done, p.stages[s].total]), meter.fps, meter.phases.sim ?? null]);
  }
  return { ask: { skipped, steps }, got: tiny(got) };
}

export const KEPT = 12;

export function* cases(count: number): Generator<{ ask: Json; got: Json }> {
  for (let at = 0; at < count; at++) yield one(dice(Number(process.env.SEED ?? 3) + at * 7919));
}
