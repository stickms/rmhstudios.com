/**
 * The same rolls on the React lane's own solver (Rapier, the version `@react-three/rapier` brings), built as
 * `BowlLane.tsx` builds it, so `tests.rs` can say how far our solver is from it.
 *
 *   pnpm exec tsx web-rs/games/temple-of-joy/src/lane/rapier.ts > web-rs/games/temple-of-joy/src/lane/rolls.json
 */
import { readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import * as L from '../../../../../lib/temple-of-joy/lane';
import { bowlBallRadius } from '../../../../../lib/temple-of-joy/bowling';

const store = join(process.cwd(), 'node_modules/.pnpm');
const folder = readdirSync(store).find((name) => name.startsWith('@dimforge+rapier3d-compat@0.19.'))!;
const RAPIER = createRequire(import.meta.url)(join(store, folder, 'node_modules/@dimforge/rapier3d-compat'));

function roll(aim: number, power: number, spin: number, globes: number) {
  const world = new RAPIER.World({ x: 0, y: -9.81, z: 0 });
  const p = world.integrationParameters;
  world.timestep = 1 / 60;
  p.numSolverIterations = 8;
  p.maxCcdSubsteps = 2;
  p.normalizedAllowedLinearError = 0.001;
  p.normalizedPredictionDistance = 0.002;
  const fixed = world.createRigidBody(RAPIER.RigidBodyDesc.fixed());
  const half = (L.LANE_LENGTH + L.DECK_DEPTH) / 2 + 1;
  const centre = half - 1;
  const gutter = L.LANE_WIDTH / 2 + L.GUTTER_WIDTH / 2;
  const box = (size: number[], at: number[], friction?: number, restitution?: number) => {
    const desc = RAPIER.ColliderDesc.cuboid(...size).setTranslation(...at);
    if (friction !== undefined) desc.setFriction(friction).setRestitution(restitution);
    world.createCollider(desc, fixed);
  };
  box([L.LANE_WIDTH / 2, 0.05, half], [0, -0.05, centre], 0.2, 0.08);
  for (const side of [-1, 1]) {
    box([L.GUTTER_WIDTH / 2, 0.05, half], [side * gutter, -L.GUTTER_DROP - 0.05, centre], 0.42, 0.02);
    box([0.04, L.GUTTER_DROP + 0.1, half], [side * (gutter + L.GUTTER_WIDTH / 2 + 0.04), 0, centre]);
  }
  box([L.LANE_WIDTH / 2 + L.GUTTER_WIDTH + 0.1, 1, 0.1], [0, 0.9, L.LANE_LENGTH + L.DECK_DEPTH + 0.6]);

  const shot = L.release(aim, power, spin, globes);
  const ball = world.createRigidBody(
    RAPIER.RigidBodyDesc.dynamic()
      .setTranslation(...shot.position)
      .setLinearDamping(0.06)
      .setAngularDamping(0.32)
      .setCcdEnabled(true),
  );
  world.createCollider(
    RAPIER.ColliderDesc.ball(shot.radius).setMass(L.BALL_MASS).setFriction(0.22).setRestitution(0.12),
    ball,
  );
  const pins = L.PIN_SPOTS.map(([x, z]) => {
    const body = world.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(x, L.PIN_HEIGHT / 2 + 0.001, L.LANE_LENGTH + z)
        .setLinearDamping(0.12)
        .setAngularDamping(0.2),
    );
    world.createCollider(
      RAPIER.ColliderDesc.cylinder(L.PIN_HEIGHT / 2, L.PIN_RADIUS)
        .setMass(L.PIN_MASS)
        .setFriction(0.32)
        .setRestitution(0.34),
      body,
    );
    return body;
  });
  ball.setLinvel({ x: shot.velocity[0], y: shot.velocity[1], z: shot.velocity[2] }, true);
  ball.setAngvel({ x: shot.angular[0], y: shot.angular[1], z: shot.angular[2] }, true);

  const speed = (v: { x: number; y: number; z: number }) => Math.hypot(v.x, v.y, v.z);
  let elapsed = 0;
  let arrived: number | null = null;
  for (;;) {
    const t = ball.translation();
    const onLane = Math.abs(t.x) < L.LANE_WIDTH / 2 && t.y > -0.02 && t.z < L.LANE_LENGTH + 0.4;
    ball.resetForces(false);
    const force = L.hookForce(ball.angvel().y, onLane);
    if (force !== 0) ball.addForce({ x: force, y: 0, z: 0 }, true);
    world.step();
    elapsed += 1 / 60;
    if (arrived === null && ball.translation().z > L.LANE_LENGTH - 1) arrived = ball.translation().x;
    if (elapsed < 1.4) continue;
    const now = ball.translation();
    const done = now.z > L.LANE_LENGTH + L.DECK_DEPTH * 0.6 || now.y < -L.GUTTER_DROP || speed(ball.linvel()) < 0.28;
    if ((done && pins.every((pin) => speed(pin.linvel()) <= 0.28)) || elapsed > 9) break;
  }
  const down = pins.filter((pin) => !L.pinStanding(pin.rotation(), pin.translation())).length;
  world.free();
  return { aim, power, spin, radius: bowlBallRadius(globes), down, arrived };
}

void RAPIER.init().then(() => {
  const rolls = [];
  for (const globes of [1, 8])
    for (const aim of [-0.6, -0.3, -0.12, 0, 0.12, 0.3, 0.6])
      for (const spin of [-0.5, 0, 0.5])
        for (const power of [0.35, 0.62, 1]) rolls.push(roll(aim, power, spin, globes));
  process.stdout.write(JSON.stringify(rolls) + '\n');
});
