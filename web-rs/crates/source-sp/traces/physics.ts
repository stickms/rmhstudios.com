/** Rigid bodies: rooms, props of every kind, pushes, joints, movers and the game's traces against them. */
import { emptyTrace } from "../../../../lib/tf2-game/core/types";
import type { Vec3 } from "../../../../lib/tf2-game/core/vec";
import { boxPoints } from "../../../../lib/tf2-game/world/convex";
import {
  loadRapier,
  PhysicsWorld,
  PHYS_GROUP,
  type PhysBody,
} from "../../../../lib/sp-game/physics/physics-world";
import { SurfacePropsTable } from "../../../../lib/sp-game/physics/surface-props";
import {
  hashNumbers,
  hashString,
  rng,
  writeFixture,
} from "../../source-sim/traces/record";
import { box, buildBsp, ramp, room, SURFACES, type MapSpec } from "./map";

const RUNS = Number(process.env.RUNS ?? 3);
const TICKS = Number(process.env.TICKS ?? 400);
const f = Math.fround;
const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });
const R = await loadRapier();
const surfaces = new SurfacePropsTable();
surfaces.addFile(SURFACES);
const NAMES = [
  "default",
  "metal",
  "metal_box",
  "rubber",
  "ice",
  "wood_crate",
  "unknown",
];

const runs = [];
const detail: number[][][] = [];
for (let run = 0; run < RUNS; run++) {
  const rnd = rng(1000 + run);
  // The traces' own numbers, which the test makes too.
  const look = rng(5000 + run);
  const lookAt = (lo: number, hi: number) => lo + look() * (hi - lo);
  const range = (lo: number, hi: number) => lo + rnd() * (hi - lo);
  const pick = <T>(l: T[]): T => l[Math.floor(rnd() * l.length)];
  const map: MapSpec = {
    materials: [
      ["a/wall", 0],
      ["a/ice", 0],
      ["a/metal", 0],
    ],
    models: [
      [
        ...room(384, 384),
        box([-200, -200, 0], [-80, -80, 48], 2),
        ramp([60, -160, 0], [260, 100, 90], 1),
        box([-60, 200, 0], [60, 300, 24], 0),
      ],
    ],
    entities: [],
  };
  const bsp = buildBsp(map);
  const w = new PhysicsWorld(R, surfaces, {
    gravity: 600,
    substeps: 1 + (run % 3),
  });
  const count = w.addWorldBrushes(bsp, bsp.leafBrushes, 0x4009, (m) =>
    m.slice(2),
  );
  // A bumpy displacement in every other run, a static prop, and a turned fixed box.
  const terrain: {
    positions: number[];
    indices: number[];
    mins: number[];
    maxs: number[];
  } = { positions: [], indices: [], mins: [-384, -384, 0], maxs: [0, 0, 40] };
  if (run % 2) {
    for (let i = 0; i <= 8; i++)
      for (let j = 0; j <= 8; j++)
        terrain.positions.push(
          f(-384 + i * 48),
          f(-384 + j * 48),
          f(range(1, 40)),
        );
    for (let i = 0; i < 8; i++)
      for (let j = 0; j < 8; j++) {
        const a = i * 9 + j;
        terrain.indices.push(a, a + 9, a + 1, a + 1, a + 9, a + 10);
      }
    w.addDisplacements(
      [
        null,
        {
          ...terrain,
          positions: new Float32Array(terrain.positions),
          indices: new Uint16Array(terrain.indices),
          flags: 0,
          texInfo: 1,
        } as never,
      ],
      (ti) => (ti === 1 ? "ice" : ""),
    );
  }
  const statue = {
    hull: Array.from(boxPoints(v(-20, -30, 0), v(20, 30, 60))),
    origin: v(range(-200, 200), range(-200, 200), 0),
    angles: v(range(-20, 20), range(-90, 90), 0),
  };
  w.addStaticHulls(
    [new Float32Array(statue.hull)],
    statue.origin,
    statue.angles,
    "metal",
  );
  const slab = {
    centre: v(range(-200, 200), range(-200, 200), 60),
    half: v(40, 20, 10),
    rotation: { x: 0.5, y: 0.5, z: 0.5, w: 0.5 },
  };
  let takeSlab: (() => void) | null = w.addStaticOrientedBox(
    slab.centre,
    slab.half,
    slab.rotation,
    PHYS_GROUP.PORTAL_FRAME_0,
    PHYS_GROUP.PROP,
  );
  let moved: ReturnType<typeof w.regroupStatic> = [];
  const hulls = (kind: number): number[][] => {
    const s = range(6, 22);
    if (kind === 0)
      return [boxPoints(v(-s, -s * 0.7, -s * 0.5), v(s, s * 0.7, s * 0.5))];
    if (kind === 1) {
      const pts: number[] = [];
      for (let i = 0; i < 14; i++)
        pts.push(f(range(-s, s)), f(range(-s, s)), f(range(-s, s)));
      return [pts];
    }
    // Two boxes, as a table's top and leg.
    return [
      boxPoints(v(-s, -s, s * 0.6), v(s, s, s)),
      boxPoints(v(-3, -3, -s), v(3, 3, s * 0.6)),
    ];
  };
  const inits = [];
  const bodies: PhysBody[] = [];
  for (let i = 0; i < 14; i++) {
    const kinematic = i === 12 || i === 13;
    const init = {
      entity: 10 + i,
      kind: (kinematic ? "kinematic" : "dynamic") as "kinematic" | "dynamic",
      hulls: hulls(i % 3),
      origin: v(range(-250, 250), range(-250, 250), range(40, 330)),
      angles: v(range(-90, 90), range(-180, 180), range(-180, 180)),
      mass: range(2, 90),
      damping: rnd() < 0.5 ? 0 : range(0, 0.5),
      rotDamping: rnd() < 0.5 ? 0 : range(0, 0.6),
      inertia: rnd() < 0.5 ? 1 : range(1, 3),
      surface: pick(NAMES),
      startAsleep: rnd() < 0.2,
      noTrace: rnd() < 0.1,
    };
    init.hulls = init.hulls.map((h) => Array.from(h, f));
    inits.push(init);
    const b = w.createBody({
      ...init,
      hulls: init.hulls.map((h) => new Float32Array(h)),
    });
    if (!b) throw new Error("no body");
    bodies.push(b);
  }
  const rope = range(20, 200);
  w.addBallJoint(bodies[0], bodies[1], v(0, 0, 200));
  w.addHingeJoint(bodies[2], null, v(100, 50, 200), v(0, 0.6, 0.8));
  w.addLengthJoint(
    bodies[3],
    bodies[4],
    bodies[3].getOrigin(v(0, 0, 0)),
    bodies[4].getOrigin(v(0, 0, 0)),
    rope,
  );
  const ops: unknown[] = [];
  const hashes: number[] = [];
  const places: number[][] = [];
  for (let t = 0; t < TICKS; t++) {
    const did: unknown[] = [];
    if (t % 97 === 60)
      moved = w.regroupStatic(
        (lo, hi) => lo.z < 1 && hi.x > 0,
        PHYS_GROUP.PORTAL_WALL_1,
      );
    if (t % 97 === 80) w.restoreStatic(moved);
    if (t === 150) {
      takeSlab?.();
      takeSlab = null;
    }
    if (rnd() < 0.1) {
      const i = Math.floor(rnd() * 14);
      const kind = Math.floor(rnd() * 9);
      const a = [range(-1, 1), range(-1, 1), range(-1, 1)];
      did.push(i, kind, a);
      const b = bodies[i];
      const s = (k: number) => v(a[0] * k, a[1] * k, a[2] * k);
      if (!b.removed)
        switch (kind) {
          case 0:
            b.applyImpulse(s(6000));
            break;
          case 1:
            b.applyImpulseAt(s(5000), v(a[0] * 200, a[1] * 200, 60));
            break;
          case 2:
            b.applyAngularImpulse(s(900000));
            break;
          case 3:
            b.setVelocity(s(400));
            break;
          case 4:
            b.setAngularVelocity(s(360));
            break;
          case 5:
            b.setMotionEnabled(a[0] > -0.4);
            break;
          case 6:
            b.setGravityEnabled(a[0] > -0.4);
            break;
          case 7:
            b.setPose(
              v(a[0] * 250, a[1] * 250, 200 + a[2] * 100),
              a[2] > 0 ? s(90) : null,
            );
            break;
          case 8:
            if (i > 4 && a[0] > 0.7) w.removeBody(b);
            else
              b.setGroups(
                b.membership,
                a[0] > -0.6
                  ? 0xffff
                  : a[0] > -0.8
                    ? 0xffff & ~PHYS_GROUP.PORTAL_WALL_1
                    : PHYS_GROUP.WORLD,
              );
        }
    }
    ops.push(did);
    for (const [i, b] of [bodies[12], bodies[13]].entries()) {
      if (b.removed) continue;
      const p = b.getOrigin(v(0, 0, 0));
      b.setKinematicTarget(
        v(p.x + Math.sin(t / 40 + i) * 2.5, p.y, p.z + Math.cos(t / 30) * 1.5),
        v(0, t * (i + 1), 0),
      );
    }
    w.step();
    const out: number[] = [];
    for (const b of w.bodies.values()) {
      const o = b.getOrigin(v(0, 0, 0));
      const q = b.getQuat({ x: 0, y: 0, z: 0, w: 1 });
      const l = b.getVelocity(v(0, 0, 0));
      const a = b.getAngularVelocity(v(0, 0, 0));
      out.push(
        o.x,
        o.y,
        o.z,
        q.x,
        q.y,
        q.z,
        q.w,
        l.x,
        l.y,
        l.z,
        a.x,
        a.y,
        a.z,
        b.isSleeping() ? 1 : 0,
      );
    }
    for (const i of w.drainImpacts())
      out.push(
        i.entity,
        i.speed,
        hashString(i.sound),
        i.pos.x,
        i.pos.y,
        i.pos.z,
      );
    const tr = emptyTrace();
    for (let k = 0; k < 4; k++) {
      const h = k & 1 ? v(0, 0, 0) : v(16, 16, 36);
      const from = v(lookAt(-300, 300), lookAt(-300, 300), lookAt(10, 300));
      const to = v(lookAt(-300, 300), lookAt(-300, 300), lookAt(10, 300));
      Object.assign(tr, emptyTrace());
      w.traceBodies(from, to, v(-h.x, -h.y, -h.z), h, (id) => id === 11, tr);
      out.push(
        tr.fraction,
        tr.endPos.x,
        tr.endPos.y,
        tr.endPos.z,
        tr.plane.normal.x,
        tr.plane.normal.y,
        tr.plane.normal.z,
        tr.plane.dist,
        tr.entity,
        tr.startSolid ? 1 : 0,
        tr.allSolid ? 1 : 0,
      );
    }
    if (process.env.DETAIL && t < 30) (detail[run] ??= []).push(out);
    hashes.push(hashNumbers(out));
    if (t % 100 === 99)
      places.push(
        bodies
          .filter((b) => !b.removed)
          .flatMap((b) => Object.values(b.getOrigin(v(0, 0, 0)))),
      );
  }
  runs.push({
    map,
    substeps: 1 + (run % 3),
    count,
    terrain,
    statue,
    slab,
    inits,
    ops,
    rope,
    hashes,
    places,
    seed: 5000 + run,
  });
  w.free();
}
writeFixture(process.argv[2], {
  surfaces: SURFACES,
  runs,
  ...(process.env.DETAIL ? { detail } : {}),
});
