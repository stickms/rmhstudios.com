/**
 * Records the TypeScript's navigation meshes, their files, paths over them and players that walk those, for
 * `tests/nav_traces.rs`: `web-rs/crates/source-bots/traces/run.sh nav`. `RUNS=20` makes more maps than are kept.
 */
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { loadMap } from "../../../../lib/tf2-game/sim/map-loader";
import { NavGenerator, NAV_HULL_CS, NAV_HULL_TF, type NavGenStats } from "../../../../lib/tf2-game/bots/nav/generate";
import { NavMesh } from "../../../../lib/tf2-game/bots/nav/nav-mesh";
import { decodeNavMesh, encodeNavMesh } from "../../../../lib/tf2-game/bots/nav/serialize";
import { NavBlockState, NavPath, NavPathfinder } from "../../../../lib/tf2-game/bots/path";
import type { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { hashNumbers, hashString, rng, writeFixture } from "../../source-sim/traces/record";
import { makeMap, type Mode } from "./maps";

const MODES: Mode[] = ["ctf", "cp", "pl", "koth"];
const stats = (s: NavGenStats) => [
  s.seeds,
  s.seedsFailed,
  s.nodes,
  s.areas,
  s.connections,
  s.sectors,
  s.visPairs,
  s.traces,
];
const out = process.argv[2]!;

function meshHash(m: NavMesh): number {
  const all: number[] = [m.cellSize, m.areaCount, m.sectorCount];
  for (const list of [
    m.gx0,
    m.gy0,
    m.gx1,
    m.gy1,
    m.cz,
    m.dzdx,
    m.dzdy,
    m.attrs,
    m.blocker,
    m.sector,
    m.connStart,
    m.connTo,
    m.connType,
    m.portal,
    m.vis,
    m.minX,
    m.minY,
    m.maxX,
    m.maxY,
    m.cx,
    m.cy,
  ])
    for (const v of list) all.push(v);
  for (const p of m.pois) all.push(p.kind, p.team, hashString(p.name), p.index, p.pos.x, p.pos.y, p.pos.z, p.area);
  for (const b of m.blockers) all.push(b.model, b.kind, +b.triggerControlled, b.ownerTeam);
  return hashNumbers(all);
}

function run(seed: number) {
  const r = rng(seed * 101 + 7);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const mode = MODES[seed % 4]!;
  const file = makeMap(mode, seed);
  const name = `map${seed}.bsp`;
  writeFileSync(join(dirname(out), name), file);
  const map = loadMap(file, { name });
  const cs = seed % 5 === 4;
  const maxNodes = seed % 7 === 6 ? 2500 : 400000;
  const g = new NavGenerator(map.bsp, map.collision, { hull: cs ? NAV_HULL_CS : NAV_HULL_TF, maxNodes });
  // In steps, as a match does it: each must stop at the same trace.
  const budget = int(300, 4000);
  const steps: number[] = [];
  while (!g.step(budget)) steps.push(g.stats.traces);
  const mesh = g.result();
  const bin = encodeNavMesh(mesh);
  const from = rng(seed);
  const spot = () => ({ x: (from() - 0.5) * 3200, y: (from() - 0.5) * 1900, z: from() * 300 - 100 });
  const lookups: number[] = [];
  for (let i = 0; i < 2000; i++) {
    const p = spot();
    const a = mesh.areaAt(p.x, p.y, p.z);
    const near = mesh.nearestArea(p.x, p.y, p.z, 50 + from() * 400);
    lookups.push(a, near, mesh.areaAt(p.x, p.y, p.z, 80, 40));
    if (near >= 0) lookups.push(mesh.zAt(near, p.x, p.y), mesh.areaSize(near));
    if (i % 20 === 0) {
      const q = spot();
      const [x0, x1] = [Math.min(p.x, q.x), Math.max(p.x, q.x)];
      const [y0, y1] = [Math.min(p.y, q.y), Math.max(p.y, q.y)];
      mesh.forAreasInBox(x0, y0, x1, y1, -50, p.z, (area) => lookups.push(area));
      if (a >= 0 && near >= 0) lookups.push(+mesh.isPotentiallyVisible(a, near), mesh.connectionBetween(a, near));
    }
  }

  // Paths with danger, doors and brushes that come and go, and a place to keep away from.
  const world = { curtime: 0, brushes: map.collision, mapCollision: map.collision } as unknown as GameWorld;
  const find = new NavPathfinder(mesh, world, new NavBlockState(world, mesh));
  const path = new NavPath();
  const paths: number[] = [];
  for (let i = 0; i < 600; i++) {
    (world as { curtime: number }).curtime += from() * 3;
    const area = () => Math.floor(from() * mesh.areaCount);
    if (from() < 0.3) find.danger.add(2 + Math.floor(from() * 2), area(), 1 + from(), world.curtime);
    if (from() < 0.1) {
      const b = mesh.blockers[Math.floor(from() * mesh.blockers.length)]!;
      map.collision.setModelSolid(b.model, from() < 0.6);
    }
    const [start, goal] = [area(), from() < 0.05 ? -1 : area()];
    const to = goal >= 0 && from() < 0.5 ? mesh.center(goal, spot()) : spot();
    const opts = {
      team: Math.floor(from() * 4),
      dangerWeight: from() < 0.5 ? 0 : from() * 2,
      avoidArea: from() < 0.3 ? area() : -1,
      maxExpansions: from() < 0.2 ? 40 : 4000,
    };
    const ok = find.find(start, goal, to.x, to.y, to.z, opts, path);
    paths.push(+ok, find.lastExpansions, path.length);
    for (let k = 0; k < path.length; k++) paths.push(path.areas[k]!, k ? path.conns[k]! : -1);
    if (goal >= 0 && i % 5 === 0) paths.push(find.travelDistance(start, goal, opts.team, path));
  }
  if (process.env.DEBUG) console.error(name, mode, budget, stats(g.stats), bin.length);
  return {
    map: name,
    cs,
    maxNodes,
    budget,
    steps: hashNumbers(steps),
    stats: stats(g.stats),
    mesh: meshHash(mesh),
    file: hashNumbers(Array.from(bin)),
    size: bin.length,
    back: meshHash(decodeNavMesh(bin)),
    lookups: hashNumbers(lookups),
    paths: hashNumbers(paths),
    seed,
  };
}

writeFixture(out, { runs: Array.from({ length: Number(process.env.RUNS ?? 3) }, (_, i) => run(i)) });
