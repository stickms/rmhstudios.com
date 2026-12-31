/**
 * Records the TypeScript `Tf2MatchHost` over the made maps of `source-sim/traces/modes-map.ts`: humans joining,
 * sending input packets (some late, doubled or missing) and commands, bots standing, and every packet that comes
 * out, for `tests/host_traces.rs`. Run with `web-rs/crates/source-server/traces/run.sh`; `DEBUG=seed,tick` prints a
 * tick's packets.
 */
import { BspEntity } from "../../../../lib/tf2-game/formats/keyvalues";
import { encodeInputPacket } from "../../../../lib/tf2-game/net/usercmd-codec";
import { decodeReliable } from "../../../../lib/tf2-game/net/protocol";
import {
  decodeSnapshot,
  type SnapshotFrame,
} from "../../../../lib/tf2-game/net/snapshot";
import {
  StandStillBrain,
  Tf2MatchHost,
} from "../../../../lib/tf2-game/server/tf2-match-host";
import { createGameModeForMap } from "../../../../lib/tf2-game/sim/modes";
import { registerAllSimModules } from "../../../../lib/tf2-game/sim/register-all";
import {
  defaultWeaponStats,
  registerWeapon,
  StubWeapon,
} from "../../../../lib/tf2-game/sim/weapon-api";
import { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { ClientStringTable } from "../../../../lib/tf2-game/net/string-table";
import { BrushWorld } from "../../source-sim/traces/brush-world";
import { build } from "../../source-sim/traces/modes-map";
import {
  hashNumbers,
  hashString,
  rng,
  writeFixture,
} from "../../source-sim/traces/record";

/** A value by what it says, whatever order an object's keys are in. */
function valueHash(v: unknown): number {
  if (v === undefined || v === null) return hashNumbers([0]);
  if (typeof v === "boolean") return hashNumbers([1, +v]);
  if (typeof v === "number") return hashNumbers([2, v]);
  if (typeof v === "string") return hashNumbers([3, hashString(v)]);
  if (Array.isArray(v)) return hashNumbers([5, v.length, ...v.map(valueHash)]);
  const o = v as Record<string, unknown>;
  if (Object.keys(o).length === 3 && typeof o.x === "number")
    return hashNumbers([4, o.x, o.y as number, o.z as number]);
  return hashNumbers([
    6,
    ...Object.keys(o)
      .filter((k) => o[k] !== undefined)
      .sort()
      .flatMap((k) => [hashString(k), valueHash(o[k])]),
  ]);
}

/** What one client has decoded so far. */
interface Mirror {
  strings: ClientStringTable;
  frames: Map<number, SnapshotFrame>;
}

/** A packet by what the client reads out of it, and its length. */
function digest(
  data: Uint8Array,
  reliable: boolean,
  m: Mirror,
  show: boolean,
): number {
  if (reliable) {
    const d = decodeReliable(data, m.strings)!;
    if (show) console.error(JSON.stringify(d));
    const defs = d.messages
      .flatMap((x) => (x.kind === "string" ? [x.value] : []))
      .sort();
    const rest = d.messages.filter((x) => x.kind !== "string");
    return hashNumbers([data.length, d.tick, valueHash(defs), valueHash(rest)]);
  }
  const d = decodeSnapshot(
    data,
    (t) => m.frames.get(t) ?? null,
    (id) => m.strings.get(id),
  );
  if (typeof d === "string") throw new Error(d);
  m.frames.set(d.tick, d.frame);
  if (m.frames.size > 80) m.frames.delete(m.frames.keys().next().value!);
  const n = [
    data.length,
    d.tick,
    d.baseTick,
    d.localEntity,
    d.ackCmd,
    valueHash(d.events),
    valueHash(d.created),
    valueHash(d.updated),
    valueHash(d.removed),
  ];
  if (show) console.error("events", JSON.stringify(d.events));
  d.frame.keys.forEach((key, i) => {
    const e = d.frame.states[i]!;
    n.push(key, e.serial, e.schema.id, +e.owner, valueHash(e.values));
    if (show)
      console.error(
        key,
        e.schema.id,
        JSON.stringify(
          Object.fromEntries(
            e.schema.fields.map((f, k) => [f.name, e.values[k]]),
          ),
        ),
      );
  });
  return hashNumbers(n);
}

const debug = (process.env.DEBUG ?? "").split(",").map(Number);
registerAllSimModules();
// The buildings are not in Rust: the Engineer's PDAs, the builder and the sapper do nothing on either side.
for (const name of [
  "pda_engineer_build",
  "pda_engineer_destroy",
  "builder",
  "sapper",
])
  registerWeapon(
    `tf_weapon_${name}`,
    ({ classname, defindex, slot, stats }) =>
      new StubWeapon(
        defaultWeaponStats({ classname, defindex, slot, ...stats }),
      ),
  );

function run(seed: number) {
  const r = rng(seed * 9973 + 5);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const kind = (seed - 1) % 4;
  const map = build(kind, r);
  const world = new GameWorld({
    map: {
      collision: new BrushWorld(map.boxes, map.models),
      entities: map.entities.map((kv) => new BspEntity(kv)),
    } as never,
    options: {
      seed: seed * 131,
      isServer: true,
      lagCompensation: true,
      rules: {
        preroundTime: 1,
        respawnWaveTime: 2,
        bonusRoundTime: 3,
        waitingForPlayersTime: 1,
      },
    },
  });
  world.setMode(createGameModeForMap(world));
  const options = {
    matchId: "m",
    map: pick(["cp_test", "koth_test"]),
    mode: "cp" as const,
    maxPlayers: seed % 3 === 0 ? 6 : 24,
    botCount: pick([0, 4, 6]),
    botDifficulty: "easy" as const,
    name: "A room",
    seed: seed * 131,
  };
  const autoTeam = seed % 2 === 0;
  const autoClass = seed % 4 === 0;
  const host = new Tf2MatchHost(options, {
    world,
    botBrain: () => new StandStillBrain(),
    autoTeam,
    autoClass,
  });

  interface Seat {
    id: number;
    next: number;
    sent: unknown[];
    fwd: number;
    side: number;
    yaw: number;
    pitch: number;
    buttons: number;
    mirror: Mirror;
  }
  const seats = new Map<number, Seat>();
  let nextId = 1;
  const ticks: unknown[] = [];
  const hashes: number[][] = [];
  const names = [
    "ana",
    "  bo\u0007b  ",
    "",
    "a name much longer than the thirty-two characters a player keeps",
    "Žofie",
  ];
  const classes = [
    "scout",
    "sniper",
    "soldier",
    "demoman",
    "medic",
    "heavy",
    "pyro",
    "spy",
    "random",
  ];
  for (let t = 0; t < 2500; t++) {
    const ops: unknown[][] = [];
    const join = () => {
      const id = nextId++;
      const name = pick(names);
      const spectate = r() < 0.1;
      ops.push(["add", id, name, spectate]);
      host.addPlayer(id, { name, spectate });
      seats.set(id, {
        id,
        next: 1,
        sent: [],
        fwd: 450,
        side: 0,
        yaw: 0,
        pitch: 0,
        buttons: 0,
        mirror: { strings: new ClientStringTable(), frames: new Map() },
      });
      if (!spectate && !autoTeam) {
        ops.push(["team", id, pick(["red", "blue", "auto"])]);
        host.onCommand(id, { kind: "team", team: ops.at(-1)![2] as "red" });
        ops.push(["class", id, pick(classes)]);
        host.onCommand(id, { kind: "class", cls: ops.at(-1)![2] as "scout" });
      }
    };
    if (t === 0) for (let i = 0; i < 4; i++) join();
    if (r() < 0.004 && seats.size < 8) join();
    for (const s of [...seats.values()]) {
      if (r() < 0.0015) {
        ops.push(["remove", s.id]);
        host.removePlayer(s.id);
        seats.delete(s.id);
        continue;
      }
      if (r() < 0.001) {
        ops.push(["resync", s.id]);
        host.resyncPlayer(s.id);
        s.next = 1;
        s.sent = [];
        s.mirror = { strings: new ClientStringTable(), frames: new Map() };
      }
      if (r() < 0.004) {
        const c = pick(["team", "class", "voice", "extra", "chat"]);
        if (c === "team") {
          const team = pick(["red", "blue", "spectator", "auto"]);
          ops.push(["team", s.id, team]);
          host.onCommand(s.id, { kind: "team", team: team as "red" });
        } else if (c === "class") {
          const cls = pick(classes);
          ops.push(["class", s.id, cls]);
          host.onCommand(s.id, { kind: "class", cls: cls as "scout" });
        } else if (c === "voice") {
          const menu = int(0, 2) as 0,
            item = int(0, 7);
          ops.push(["voice", s.id, menu, item]);
          host.onCommand(s.id, { kind: "voice", menu, item });
        } else if (c === "extra") {
          // The developer console is not in Rust, so only the game commands it leaves alone.
          const command = pick([
            "disguise",
            "disguise",
            "lastdisguise",
            "nonsense",
          ]);
          const args = [int(1, 9), int(2, 3)];
          ops.push(["extra", s.id, command, args]);
          host.onCommand(s.id, { kind: "extra", command, args });
        } else {
          ops.push(["chat", s.id]);
          host.onCommand(s.id, {
            kind: "chat",
            text: "hello",
            teamOnly: false,
          });
        }
      }
      if (r() < 0.05) {
        s.fwd = pick([450, 450, 450, -450, 0]);
        s.side = pick([0, 0, 450, -450]);
        s.buttons =
          (r() < 0.2 ? 2 : 0) |
          (r() < 0.05 ? 4 : 0) |
          (r() < 0.25 ? 1 : 0) |
          (r() < 0.05 ? 2048 : 0) |
          (r() < 0.05 ? 8192 : 0);
      }
      if (r() < 0.05) {
        s.yaw = int(-180, 180);
        s.pitch = int(-100, 100);
      }
      if (r() < 0.06) continue; // a lost packet's tick
      const fresh = r() < 0.01 ? int(3, 8) : r() < 0.02 ? 0 : 1;
      for (let k = 0; k < fresh; k++)
        s.sent.push({
          commandNumber: s.next++,
          tickCount: t + int(-3, 4) < 0 ? 0 : t + int(0, 2),
          viewAngles: { x: s.pitch, y: s.yaw, z: 0 },
          forwardMove: s.fwd,
          sideMove: s.side,
          upMove: 0,
          buttons: s.buttons,
          weaponSelect: r() < 0.01 ? int(1, 4) : 0,
          randomSeed: 0,
        });
      if (s.sent.length === 0) continue;
      let cmds = s.sent.slice(-int(1, 4));
      // Now and then an old packet again.
      if (r() < 0.02) cmds = s.sent.slice(0, 2);
      const bytes = encodeInputPacket({
        ackTick: Math.max(0, t - int(0, r() < 0.02 ? 200 : 6)),
        interpTicks: int(0, 7),
        cmds: cmds as never,
      });
      const packet = r() < 0.003 ? bytes.slice(0, 3) : bytes;
      ops.push(["input", s.id, [...packet]]);
      host.onInput(s.id, packet);
      if (s.sent.length > 16) s.sent.splice(0, s.sent.length - 8);
    }
    host.tick();
    const out = host.drainOutgoing();
    const show = debug[0] === seed && debug[1] === t;
    hashes.push(
      out.map((p) => {
        if (show) console.error("packet", p.to, p.reliable);
        return hashNumbers([
          p.to as number,
          +p.reliable,
          digest(p.data, p.reliable, seats.get(p.to as number)!.mirror, show),
        ]);
      }),
    );
    ticks.push(ops);
  }
  const summary = host.summary();
  return {
    seed: seed * 131,
    options: {
      map: options.map,
      mode: options.mode,
      maxPlayers: options.maxPlayers,
      botCount: options.botCount,
      autoTeam,
      autoClass,
    },
    boxes: map.boxes,
    models: map.models,
    entities: map.entities,
    ticks,
    hashes,
    summary: {
      tick: summary.tick,
      teamScores: summary.teamScores,
      state: summary.round?.state,
      timeLeft: summary.round?.timeLeft ?? null,
      players: summary.players,
    },
  };
}

writeFixture(process.argv[2]!, {
  runs: Array.from({ length: Number(process.env.RUNS ?? 8) }, (_, i) =>
    run(i + 1),
  ),
});
