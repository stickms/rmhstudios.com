/**
 * Small maps for the recordings, as BSP files: an arena with two spawn rooms behind doors, a pool, a pit that kills,
 * stairs, ramps, a catwalk, a low tunnel and crates of every height, with the entities of a game mode. No content of
 * the game is in them. Rust and the TypeScript both parse the file.
 */
import { rng } from "../../source-sim/traces/record";

type V = readonly [number, number, number];
interface Brush {
  mins: V;
  maxs: V;
  contents: number;
  /** A ramp: its top goes from the first height, at the low x, to the second. */
  slope?: readonly [number, number];
}

const SOLID = 0x1;
const WATER = 0x20;
const CLIP = 0x10000;

class Bytes {
  a: number[] = [];
  private put(size: number, set: (v: DataView) => void) {
    const b = new Uint8Array(size);
    set(new DataView(b.buffer));
    this.a.push(...b);
    return this;
  }
  i16 = (...all: number[]) => (all.forEach((v) => this.put(2, (d) => d.setInt16(0, v, true))), this);
  i32 = (...all: number[]) => (all.forEach((v) => this.put(4, (d) => d.setInt32(0, v, true))), this);
  f32 = (...all: number[]) => (all.forEach((v) => this.put(4, (d) => d.setFloat32(0, v, true))), this);
  text = (s: string) => (this.a.push(...new TextEncoder().encode(s), 0), this);
}

/** The world's brushes, and those of each brush entity, with a tree over them that cuts space in halves. */
function buildBsp(world: Brush[], models: Brush[][], entities: string, seed: number): Uint8Array {
  const r = rng(seed);
  const planes: number[][] = [];
  const planeIds = new Map<string, number>();
  const plane = (x: number, y: number, z: number, d: number) => {
    const n = [Math.fround(x), Math.fround(y), Math.fround(z), Math.fround(d)];
    const key = n.join();
    let id = planeIds.get(key);
    if (id === undefined) {
      id = planes.length;
      planeIds.set(key, id);
      planes.push([...n, x === 1 ? 0 : y === 1 ? 1 : z === 1 ? 2 : 3]);
    }
    return id;
  };
  const brushes = new Bytes();
  const sides = new Bytes();
  let sideCount = 0;
  let brushCount = 0;
  const addBrush = (b: Brush) => {
    const of = [
      plane(1, 0, 0, b.maxs[0]),
      plane(-1, 0, 0, -b.mins[0]),
      plane(0, 1, 0, b.maxs[1]),
      plane(0, -1, 0, -b.mins[1]),
      plane(0, 0, 1, b.maxs[2]),
      plane(0, 0, -1, -b.mins[2]),
    ];
    if (b.slope) {
      const rise = b.slope[1] - b.slope[0];
      const run = b.maxs[0] - b.mins[0];
      const len = Math.hypot(rise, run);
      of.push(plane(-rise / len, 0, run / len, (-rise * b.mins[0] + run * b.slope[0]) / len));
    }
    for (const p of of) sides.i16(p, 0, 0, 0);
    brushes.i32(sideCount, of.length, b.contents);
    sideCount += of.length;
    return brushCount++;
  };
  const leafs = new Bytes();
  const leafBrushes = new Bytes();
  const nodes: number[][] = [];
  let leafCount = 0;
  let leafBrushCount = 0;
  let clusters = 0;
  const addLeaf = (list: number[], contents: number, cluster: number, mins: V, maxs: V) => {
    leafs.i32(contents).i16(cluster, 0, ...mins, ...maxs, 0, 0, leafBrushCount, list.length, -1, 0);
    leafBrushes.i16(...list);
    leafBrushCount += list.length;
    return -1 - leafCount++;
  };
  addLeaf([], SOLID, -1, [0, 0, 0], [0, 0, 0]);
  const all = world.map((b) => ({ ...b, id: addBrush(b) }));
  const centers: V[] = [];
  const split = (list: typeof all, mins: V, maxs: V): number => {
    const inside = list.filter((b) => [0, 1, 2].every((k) => b.mins[k]! < maxs[k]! && b.maxs[k]! > mins[k]!));
    const size = [0, 1, 2].map((k) => maxs[k]! - mins[k]!);
    const axis = size.indexOf(Math.max(...size));
    if (inside.length <= 2 || size[axis]! <= 300) {
      const full = inside.some(
        (b) =>
          !b.slope && b.contents === SOLID && [0, 1, 2].every((k) => b.mins[k]! <= mins[k]! && b.maxs[k]! >= maxs[k]!),
      );
      if (!full) centers.push([0, 1, 2].map((k) => (mins[k]! + maxs[k]!) / 2) as unknown as V);
      return addLeaf(
        inside.map((b) => b.id),
        full ? SOLID : 0,
        full ? -1 : clusters++,
        mins,
        maxs,
      );
    }
    const at = Math.round((mins[axis]! + maxs[axis]!) / 2);
    const n = nodes.length;
    nodes.push([]);
    const high = [...mins] as [number, number, number];
    const low = [...maxs] as [number, number, number];
    high[axis] = low[axis] = at;
    const p = plane(axis === 0 ? 1 : 0, axis === 1 ? 1 : 0, axis === 2 ? 1 : 0, at);
    nodes[n] = [p, split(inside, high, maxs), split(inside, mins, low), ...mins, ...maxs];
    return n;
  };
  const lo: V = [-2048, -1280, -512];
  const hi: V = [2048, 1280, 768];
  split(all, lo, hi);
  const modelRows = new Bytes().f32(...lo, ...hi, 0, 0, 0).i32(0, 0, 0);
  for (const own of models) {
    const mins = [0, 1, 2].map((k) => Math.min(...own.map((b) => b.mins[k]!))) as unknown as V;
    const maxs = [0, 1, 2].map((k) => Math.max(...own.map((b) => b.maxs[k]!))) as unknown as V;
    const leaf = addLeaf(own.map(addBrush), SOLID, -1, mins, maxs);
    nodes.push([plane(0, 0, 1, mins[2]), leaf, leaf, ...mins, ...maxs]);
    modelRows.f32(...mins, ...maxs, 0, 0, 0).i32(nodes.length - 1, 0, 0);
  }
  const nodeRows = new Bytes();
  for (const [p, a, b, ...box] of nodes) nodeRows.i32(p!, a!, b!).i16(...box, 0, 0, 0, 0);
  // Who may see whom: some of the far ones do not.
  const row = (clusters + 7) >> 3;
  const pvs = Array.from({ length: clusters }, () => new Uint8Array(row));
  for (let i = 0; i < clusters; i++)
    for (let j = i; j < clusters; j++) {
      const d = Math.hypot(...[0, 1, 2].map((k) => centers[i]![k]! - centers[j]![k]!));
      if (i !== j && d > 500 && r() < 0.25) continue;
      pvs[i]![j >> 3]! |= 1 << (j & 7);
      pvs[j]![i >> 3]! |= 1 << (i & 7);
    }
  const packed: number[] = [];
  const offsets: number[] = [];
  const base = 4 + clusters * 8;
  for (const one of pvs) {
    offsets.push(base + packed.length, base + packed.length);
    for (let i = 0; i < row; i++) {
      if (one[i]) {
        packed.push(one[i]!);
        continue;
      }
      let run = 1;
      while (i + run < row && !one[i + run] && run < 255) run++;
      packed.push(0, run);
      i += run - 1;
    }
  }
  const vis = new Bytes().i32(clusters, ...offsets);
  vis.a.push(...packed);

  const planeRows = new Bytes();
  for (const [x, y, z, d, kind] of planes) planeRows.f32(x!, y!, z!, d!).i32(kind!);
  const lumps: Record<number, number[]> = {
    0: new Bytes().text(entities).a,
    1: planeRows.a,
    2: new Bytes().f32(0.5, 0.5, 0.5).i32(0, 64, 64, 64, 64).a,
    4: vis.a,
    5: nodeRows.a,
    6: new Bytes().f32(...new Array<number>(16).fill(0)).i32(0, 0).a,
    10: leafs.a,
    14: modelRows.a,
    17: leafBrushes.a,
    18: brushes.a,
    19: sides.a,
    43: new Bytes().text("CONCRETE/FLOOR").a,
    44: new Bytes().i32(0).a,
  };
  const head = 8 + 64 * 16 + 4;
  const body: number[] = [];
  const table = new Bytes();
  for (let i = 0; i < 64; i++) {
    const own = lumps[i] ?? [];
    table.i32(own.length ? head + body.length : 0, own.length, i === 10 ? 1 : 0, 0);
    for (const v of own) body.push(v);
    while (body.length % 4) body.push(0);
  }
  return Uint8Array.from([...new Bytes().i32(0x50534256, 20).a, ...table.a, ...new Bytes().i32(seed).a, ...body]);
}

/** "live" has only what `source-sim` has in Rust: no doors and no gate. */
export type Mode = "ctf" | "cp" | "koth" | "pl" | "live";
const NOT_LIVE = ["func_door", "func_brush", "trigger_multiple"];

export function makeMap(mode: Mode, seed: number): Uint8Array {
  const r = rng(seed * 7919 + 5);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(all: readonly T[]) => all[int(0, all.length - 1)]!;
  const world: Brush[] = [];
  const models: Brush[][] = [];
  const entities: [string, string][][] = [];
  const box = (mins: V, maxs: V, contents = SOLID, slope?: readonly [number, number]) => ({
    mins,
    maxs,
    contents,
    slope,
  });
  const put = (mins: V, maxs: V, contents = SOLID, slope?: readonly [number, number]) =>
    void world.push(box(mins, maxs, contents, slope));
  /** The same on both sides. */
  const both = (mins: V, maxs: V, contents = SOLID, slope?: readonly [number, number]) => {
    put(mins, maxs, contents, slope);
    put([-maxs[0], mins[1], mins[2]], [-mins[0], maxs[1], maxs[2]], contents, slope && [slope[1], slope[0]]);
  };
  const entity = (classname: string, keys: Record<string, string | number> = {}, own?: Brush[]) => {
    if (mode === "live" && NOT_LIVE.includes(classname)) return;
    if (own) keys = { ...keys, model: `*${models.push(own)}` };
    entities.push([
      ["classname", classname],
      ...Object.entries(keys).map(([k, v]) => [k, String(v)] as [string, string]),
    ]);
  };
  entity("worldspawn", { mapname: `${mode}_test${seed}` });

  // The floor, with the pool and the pit in it, the outer walls and the ceiling.
  const X = 1472;
  const Y = 864;
  const pool = { x: 224, y0: -704, y1: -512 };
  const pit = { x: 160, y0: 512, y1: 672 };
  put([-X, -Y, -64], [X, pool.y0, 0]);
  both([pool.x, pool.y0, -64], [X, pool.y1, 0]);
  put([-X, pool.y1, -64], [X, pit.y0, 0]);
  both([pit.x, pit.y0, -64], [X, pit.y1, 0]);
  put([-X, pit.y1, -64], [X, Y, 0]);
  put([-pool.x - 32, pool.y0 - 32, -192], [pool.x + 32, pool.y1 + 32, -128]);
  put([-pit.x - 32, pit.y0 - 32, -448], [pit.x + 32, pit.y1 + 32, -384]);
  for (const [p, bottom] of [
    [pool, -128],
    [pit, -384],
  ] as const) {
    both([p.x, p.y0 - 32, bottom], [p.x + 32, p.y1 + 32, -64]);
    put([-p.x, p.y0 - 32, bottom], [p.x, p.y0, -64]);
    put([-p.x, p.y1, bottom], [p.x, p.y1 + 32, -64]);
  }
  put([-pool.x, pool.y0, -128], [pool.x, pool.y1, -int(8, 24)], WATER);
  entity("trigger_hurt", { damage: 300, damagetype: 0 }, [box([-pit.x, pit.y0, -384], [pit.x, pit.y1, -160])]);
  both([X, -Y - 64, -64], [X + 64, Y + 64, 576]);
  put([-X, -Y - 64, -64], [X, -Y, 576]);
  put([-X, Y, -64], [X, Y + 64, 576]);
  put([-X - 64, -Y - 64, 576], [X + 64, Y + 64, 640]);

  // A spawn room at each end, with a door for its team, one that is open and a way out over the wall.
  const W = 1120;
  const wall = (y0: number, y1: number, z0 = 0, z1 = 576) => both([W, y0, z0], [W + 32, y1, z1]);
  wall(-Y, -448);
  wall(-448, -320, 112);
  wall(-320, 256);
  wall(256, 384, 128);
  wall(384, Y);
  both([W + 32, -Y, 0], [X, -Y + 160, 576]);
  for (const team of [2, 3]) {
    const s = team === 2 ? -1 : 1;
    const side = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number) =>
      box([Math.min(s * x0, s * x1), y0, z0], [Math.max(s * x0, s * x1), y1, z1]);
    entity("filter_activator_tfteam", { targetname: `team${team}`, TeamNum: team });
    entity("func_door", { targetname: `door${team}`, movedir: "-90 0 0", speed: 200, wait: 2, lip: 4, spawnflags: 0 }, [
      side(W + 8, W + 24, -448, -320, 0, 112),
    ]);
    entity(
      "trigger_multiple",
      {
        filtername: `team${team}`,
        spawnflags: 1,
        wait: 0.5,
        OnStartTouchAll: `door${team},Open,,0,-1`,
        OnEndTouchAll: `door${team},Close,,0,-1`,
      },
      [side(W - 96, W + 128, -448, -320, 0, 112)],
    );
    entity("func_respawnroom", { TeamNum: team }, [side(W + 32, X, -Y + 160, Y, 0, 400)]);
    entity("func_regenerate", { TeamNum: team }, [side(X - 48, X, 640, 736, 0, 96)]);
    for (let i = 0; i < 6; i++)
      entity("info_player_teamspawn", {
        origin: `${s * (1220 + (i % 2) * 130)} ${-200 + i * 110} 8`,
        TeamNum: team,
        angles: `0 ${team === 2 ? 0 : 180} 0`,
        controlpoint: "",
      });
  }
  // A gate that the map takes away or puts there.
  entity("func_brush", { targetname: "gate", Solidity: 0, StartDisabled: seed % 2 }, [
    box([-16, -160, 0], [16, 32, 160]),
  ]);

  // Stairs to a platform on each side, a catwalk between them, and a ramp down.
  const top = 96;
  for (let i = 0; i < 6; i++) both([560 + i * 32, -96, 0], [592 + i * 32, 32, 16 * (i + 1)]);
  both([752, -224, 0], [976, 160, top]);
  both([448, 160, 0], [976, 288, top], SOLID, [0, top]);
  const beam = pick([48, 64, 80]);
  put([-752, -192, top - 16], [752, -192 + beam, top]);
  // A low tunnel, to be crouched through, and a slope too steep to stand on.
  both([256, -Y, 72], [448, -640, 200]);
  both([240, 320, 0], [320, 448, 200], SOLID, [0, 200]);
  // Crates: a step, a jump, too high, and in the way.
  for (let i = 0; i < 16; i++) {
    const [x, y] = [int(60, 1000), int(-600, 780)];
    const [w, d, h] = [int(24, 110), int(24, 110), pick([12, 18, 30, 45, 60, 66, 100, 180])];
    if (x + w > pit.x - 60 && y + d > pit.y0 - 60 && x < pit.x + 60 && y < pit.y1 + 60) continue;
    if (x < 300 && Math.abs(y) < 220) continue;
    const z = r() < 0.2 ? 64 : 0;
    both([x, y, z], [x + w, y + d, z + h], r() < 0.1 ? CLIP : SOLID);
  }

  for (const [kind, x, y] of [
    ["healthkit_medium", 700, 600],
    ["ammopack_full", 500, -400],
    ["healthkit_small", 0, -350],
    ["ammopack_small", 850, -100],
  ] as const)
    for (const s of x ? [-1, 1] : [1]) entity(`item_${kind}`, { origin: `${s * x} ${y} ${x === 850 ? top + 8 : 24}` });

  const point = (name: string, index: number, owner: number, x: number, more: Record<string, string | number> = {}) => {
    entity("team_control_point", {
      targetname: name,
      point_index: index,
      point_default_owner: owner,
      point_printname: name,
      point_group: 0,
      origin: `${x} 0 8`,
      ...more,
    });
    entity(
      "trigger_capture_area",
      {
        targetname: `${name}_area`,
        area_cap_point: name,
        area_time_to_cap: mode === "koth" ? 8 : 4,
        team_cancap_2: 1,
        team_cancap_3: 1,
        team_numcap_2: 1,
        team_numcap_3: 1,
        team_startcap_2: 1,
        team_startcap_3: 1,
      },
      [box([x - 128, -128, 0], [x + 128, 128, 120])],
    );
  };
  if (mode === "ctf")
    for (const team of [2, 3]) {
      const s = team === 2 ? -1 : 1;
      entity("item_teamflag", {
        TeamNum: team,
        targetname: `flag${team}`,
        GameType: 0,
        ReturnTime: 60,
        origin: `${s * 860} ${-60} ${top + 8}`,
      });
      entity("func_capturezone", { TeamNum: team }, [box([s * 860 - 64, 60, top], [s * 860 + 64, 150, top + 100])]);
    }
  if (mode === "cp") {
    point("red", 0, 2, -420, { team_previouspoint_3_0: "mid" });
    point("mid", 1, 0, 0);
    point("blu", 2, 3, 420, { team_previouspoint_2_0: "mid" });
    entity("team_control_point_master", {
      targetname: "master",
      team_base_icon_2: "a",
      team_base_icon_3: "a",
      caplayout: "0 1 2",
      score_style: 0,
    });
  }
  if (mode === "koth") {
    entity("tf_logic_koth", { timer_length: 90, unlock_point: 6 });
    point("hill", 0, 0, 0);
    entity("team_control_point_master", { targetname: "master", caplayout: "0" });
  }
  if (mode === "pl") {
    const stops = [
      [-560, -430],
      [-300, -430],
      [0, -430],
      [300, -430],
      [560, -430],
      [700, -520],
    ] as const;
    stops.forEach(([x, y], i) =>
      entity("path_track", {
        targetname: `track${i}`,
        ...(i + 1 < stops.length ? { target: `track${i + 1}` } : {}),
        origin: `${x} ${y} 24`,
      }),
    );
    for (const [name, i, x] of [
      ["first", 0, 0],
      ["last", 1, 700],
    ] as const)
      entity("team_control_point", {
        targetname: name,
        point_index: i,
        point_default_owner: 2,
        point_printname: name,
        origin: `${x} -430 8`,
        ...(i ? { team_previouspoint_3_0: "first" } : {}),
      });
    entity("team_control_point_master", {
      targetname: "master",
      caplayout: "0 1",
      cpm_restrict_team_cap_win: 0,
      custom_position_x: -1,
      custom_position_y: -1,
    });
    entity(
      "func_tracktrain",
      {
        targetname: "cart",
        target: "track0",
        speed: 80,
        startspeed: 80,
        wheels: 50,
        height: 24,
        spawnflags: 2,
        origin: "-560 -430 24",
      },
      [box([-40, -24, 0], [40, 24, 40])],
    );
    entity(
      "trigger_capture_area",
      {
        targetname: "cart_area",
        parentname: "cart",
        area_cap_point: "",
        area_time_to_cap: 1,
        team_cancap_2: 0,
        team_cancap_3: 1,
        team_numcap_3: 1,
        team_startcap_3: 1,
        origin: "-560 -430 24",
      },
      [box([-128, -128, -24], [128, 128, 100])],
    );
    entity("team_train_watcher", {
      targetname: "watcher",
      TeamNum: 3,
      train: "cart",
      start_node: "track0",
      goal_node: "track5",
      linked_pathtrack_1: "track2",
      linked_cp_1: "first",
      linked_pathtrack_2: "track5",
      linked_cp_2: "last",
      train_can_recede: 1,
      speed_forward_modifier: 1,
    });
    entity("team_round_timer", {
      targetname: "timer",
      timer_length: 300,
      max_length: 600,
      start_paused: 0,
      show_in_hud: 1,
      setup_length: 0,
      auto_countdown: 1,
    });
  }
  const lump = entities.map((e) => `{\n${e.map(([k, v]) => `"${k}" "${v}"`).join("\n")}\n}`).join("\n");
  return buildBsp(world, models, lump, seed);
}
