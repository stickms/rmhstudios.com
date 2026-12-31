/**
 * Records tossed, flying, sliding and pushed entities in the TypeScript `GameWorld`, for
 * `tests/physics_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh physics`.
 */
import * as C from "../../../../lib/tf2-game/core/constants";
import {
  boxBrush,
  BoxWorld,
  rampBrush,
} from "../../../../lib/tf2-game/sim/__fixtures__/box-world";
import { BaseProjectile, pushMove } from "../../../../lib/tf2-game/sim/physics";
import { PointEntity, type Entity } from "../../../../lib/tf2-game/sim/entity";
import { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { hashNumbers, rng, writeFixture } from "./record";

const v = (x: number, y: number, z: number) => ({ x, y, z });

function run(seed: number) {
  const r = rng(seed * 17 + 3);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const brushes = [
    boxBrush(v(-600, -600, -64), v(600, 600, 0)),
    boxBrush(v(-632, -600, 0), v(-600, 600, 400)),
    boxBrush(v(600, -600, 0), v(632, 600, 400)),
    boxBrush(v(-600, -632, 0), v(600, -600, 400)),
    boxBrush(v(-600, 600, 0), v(600, 632, 400)),
  ];
  for (let i = 0; i < 12; i++) {
    const x = int(-400, 300),
      y = int(-400, 300);
    if (i % 3 === 0)
      brushes.push(
        rampBrush(x, x + int(64, 200), y, y + int(64, 200), 0, int(16, 160)),
      );
    else
      brushes.push(
        boxBrush(
          v(x, y, 0),
          v(x + int(32, 120), y + int(32, 120), int(16, 140)),
          i === 4
            ? { contents: C.CONTENTS_REDTEAM }
            : i === 5
              ? { contents: C.CONTENTS_BLUETEAM }
              : {},
        ),
      );
  }
  const world = new GameWorld({
    collision: new BoxWorld(brushes),
    entities: [],
    options: { seed },
  });
  const ops: number[][] = [];
  const hashes: number[] = [];
  const ids: number[] = [];
  const apply = (op: number[]) => {
    const [kind] = op;
    if (kind === 0) {
      const [
        ,
        projectile,
        x,
        y,
        z,
        vx,
        vy,
        vz,
        size,
        team,
        gravity,
        collide,
        elasticity,
        moveType,
        lifetime,
      ] = op as number[];
      let e: Entity;
      if (projectile) {
        const p = new BaseProjectile("proj");
        p.lifetime = lifetime!;
        e = p;
      } else {
        e = new PointEntity("info_target");
        e.solid = 2;
      }
      e.origin.x = x!;
      e.origin.y = y!;
      e.origin.z = z!;
      e.velocity.x = vx!;
      e.velocity.y = vy!;
      e.velocity.z = vz!;
      e.setSize(v(-size!, -size!, -size!), v(size!, size!, size!));
      e.team = team!;
      e.gravity = gravity!;
      e.elasticity = elasticity!;
      e.moveType = moveType!;
      if (!projectile) e.moveCollide = collide!;
      world.add(e);
      e.spawn();
      ids.push(e.id);
    } else {
      const e = world.entity(op[1]!);
      if (!e) return;
      if (kind === 1) {
        e.velocity.x = op[2]!;
        e.velocity.y = op[3]!;
        e.velocity.z = op[4]!;
        e.flags &= ~C.FL_ONGROUND;
      } else if (kind === 2) e.baseVelocity.x = op[2]!;
      else if (kind === 3) world.remove(e);
      else if (kind === 4) {
        const to = v(
          e.origin.x + op[2]!,
          e.origin.y + op[3]!,
          e.origin.z + op[4]!,
        );
        hashes.push(hashNumbers([+pushMove(world, e, to, e.angles, !!op[5])]));
      }
    }
  };
  for (let t = 0; t < 600; t++) {
    while (r() < 0.12) {
      const kind = [0, 0, 0, 1, 2, 3, 4][int(0, 6)]!;
      let op: number[];
      if (kind === 0) {
        const projectile = r() < 0.4 ? 1 : 0;
        op = [
          0,
          projectile,
          int(-450, 450),
          int(-450, 450),
          int(20, 250),
          int(-900, 900),
          int(-900, 900),
          int(-500, 700),
          [0, 2, 8, 16][int(0, 3)]!,
          int(0, 3),
          [0, 0.4, 1, 2][int(0, 3)]!,
          int(0, 3),
          [0, 0.45, 0.8, 1.5][int(0, 3)]!,
          r() < 0.7 ? C.MOVETYPE_FLYGRAVITY : C.MOVETYPE_FLY,
          r() < 0.3 ? 0.5 : 0,
        ];
      } else {
        if (!ids.length) continue;
        const id = ids[int(0, ids.length - 1)]!;
        op = [
          kind,
          id,
          int(-300, 300),
          int(-300, 300),
          int(-100, 500),
          r() < 0.5 ? 1 : 0,
        ];
        if (kind === 3 && r() < 0.6) continue;
        if (kind === 4)
          op = [
            4,
            id,
            int(-30, 30),
            int(-30, 30),
            int(-10, 10),
            r() < 0.5 ? 1 : 0,
          ];
      }
      ops.push([t, ...op]);
      apply(op);
    }
    world.step();
    const out: number[] = [];
    for (const e of world.entities) {
      if (!e || e.removed || e.id === 0) continue;
      out.push(
        e.id,
        e.serial,
        e.origin.x,
        e.origin.y,
        e.origin.z,
        e.velocity.x,
        e.velocity.y,
        e.velocity.z,
        e.flags,
        e.groundEntity,
      );
    }
    hashes.push(hashNumbers(out));
    world.drainEvents();
  }
  return {
    seed,
    brushes: brushes.map((b) => ({
      planes: b.planes.map((p) => [p.normal.x, p.normal.y, p.normal.z, p.dist]),
      mins: [b.mins.x, b.mins.y, b.mins.z],
      maxs: [b.maxs.x, b.maxs.y, b.maxs.z],
      contents: b.contents,
    })),
    ops,
    hashes,
  };
}

writeFixture(process.argv[2]!, {
  runs: Array.from({ length: 16 }, (_, i) => run(i + 1)),
});
