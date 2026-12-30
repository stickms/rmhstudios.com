/**
 * Records the wire: bit writes, input packets, events, reliable packets and a snapshot session, for
 * `tests/net_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh net`.
 */
import "../../../../lib/tf2-game/sim/register-all";
import { BitWriter } from "../../../../lib/tf2-game/net/bitbuf";
import { writeEvent } from "../../../../lib/tf2-game/net/event-codec";
import {
  decodeReliable,
  ReliableWriter,
} from "../../../../lib/tf2-game/net/protocol";
import {
  captureRecord,
  ClientSnapshotState,
  decodeSnapshot,
  SnapshotEncoder,
  type CapturedEntity,
  type EncodedEvent,
  type PvsCuller,
  type SnapshotFrame,
} from "../../../../lib/tf2-game/net/snapshot";
import {
  ClientStringKnowledge,
  ClientStringTable,
  ServerStringTable,
} from "../../../../lib/tf2-game/net/string-table";
import {
  canonicalizeUserCmd,
  decodeInputPacket,
  encodeInputPacket,
  type InputPacket,
} from "../../../../lib/tf2-game/net/usercmd-codec";
import {
  allNetSchemas,
  type NetSchema,
  type NetValue,
} from "../../../../lib/tf2-game/sim/net-schema";
import {
  emptyUserCmd,
  type UserCmd,
} from "../../../../lib/tf2-game/core/types";
import type { SimEvent } from "../../../../lib/tf2-game/sim/events";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

const r = rng(1234);
const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
const hex = (b: Uint8Array) => Buffer.from(b).toString("hex");
const real = () => {
  const k = int(0, 7);
  if (k === 0) return 0;
  if (k === 1) return int(-5, 5);
  if (k === 2) return int(-40000, 40000);
  if (k === 3) return int(-2000000, 2000000) / 64;
  if (k === 4) return (r() - 0.5) * 2;
  if (k === 5) return (r() - 0.5) * 40000;
  if (k === 6) return Math.fround((r() - 0.5) * 1000);
  return int(-3e9, 5e9) + 0.5;
};
const text = () =>
  pick([
    "",
    "models/player/scout.mdl",
    "Weapon_RocketLauncher.Single",
    "a b",
    "héllo ✓",
    "#TF_Key",
    "x".repeat(int(190, 300)),
    `s${int(0, 40)}`,
    "ü".repeat(200),
  ]);

// --- Bit writer -------------------------------------------------------------
function bitOps() {
  const w = new BitWriter(16);
  const ops: unknown[][] = [];
  for (let i = 0; i < 600; i++) {
    const kind = int(0, 9);
    const v = real();
    if (kind === 0) {
      const n = int(0, 32);
      const u = int(0, 2 ** 31) * 2;
      ops.push([0, u, n]);
      w.writeBits(u, n);
    } else if (kind === 1) {
      ops.push([1, v]);
      w.writeVarUint(v);
    } else if (kind === 2) {
      ops.push([2, v]);
      w.writeVarInt(v);
    } else if (kind === 3) {
      ops.push([3, v]);
      w.writeFloat32(v);
    } else if (kind === 4) {
      ops.push([4, v]);
      w.writeFloat64(v);
    } else if (kind === 5) {
      const b = pick([5, 8, 11, 16]);
      ops.push([5, v, b]);
      w.writeAngle(v, b);
    } else if (kind === 6) {
      const f = pick([5, 3]);
      ops.push([6, v, f]);
      w.writeCoord(v, f);
    } else if (kind === 7) {
      const a = r() * 2 - 1,
        b = r() < 0.3 ? 0 : r() * 2 - 1,
        c = r() * 2 - 1;
      ops.push([7, a, b, c]);
      w.writeNormal(a, b, c);
    } else if (kind === 8) {
      const s = text();
      ops.push([8, s]);
      w.writeString(s, 256);
    } else {
      const bits = int(1, 20);
      ops.push([9, v, -100, 100, bits]);
      w.writeQuantized(v, -100, 100, bits);
    }
  }
  return { ops, bytes: hex(w.toBytes()), bits: w.bitLength };
}

// --- Input packets ----------------------------------------------------------
function cmdNumbers(c: UserCmd): number[] {
  return [
    c.commandNumber,
    c.tickCount,
    c.viewAngles.x,
    c.viewAngles.y,
    c.viewAngles.z,
    c.forwardMove,
    c.sideMove,
    c.upMove,
    c.buttons,
    c.weaponSelect,
    c.randomSeed,
  ];
}
function inputs() {
  const out = [];
  for (let p = 0; p < 300; p++) {
    const count = int(1, 4);
    const first = int(0, 1000000);
    let tick = int(0, 1000000);
    const raw: number[][] = [];
    const cmds: UserCmd[] = [];
    let prev = emptyUserCmd();
    for (let i = 0; i < count; i++) {
      const c = emptyUserCmd();
      c.commandNumber = first + i;
      tick += r() < 0.8 ? 1 : int(-3, 9);
      c.tickCount = Math.max(0, tick);
      c.viewAngles =
        r() < 0.4
          ? { ...prev.viewAngles }
          : { x: (r() - 0.5) * 178, y: (r() - 0.5) * 360, z: 0 };
      c.forwardMove = pick([0, 450, -450, 1000.7, -0.4, int(-450, 450) + 0.5]);
      c.sideMove = r() < 0.5 ? prev.sideMove : int(-600, 600);
      c.upMove = pick([0, 0, 320]);
      c.buttons = r() < 0.5 ? prev.buttons : int(0, 1 << 26);
      c.weaponSelect = pick([0, 0, 1, 3, 20, -2]);
      raw.push(cmdNumbers(c).slice(0, 10));
      canonicalizeUserCmd(c);
      cmds.push(c);
      prev = c;
    }
    const packet: InputPacket = {
      ackTick: int(0, 100000),
      interpTicks: int(-3, 300),
      cmds,
    };
    const bytes = encodeInputPacket(packet);
    const decoded = decodeInputPacket(bytes)!;
    // A damaged copy: what both make of it has to agree too.
    const bad = bytes.slice(0, int(1, bytes.length));
    bad[int(0, bad.length - 1)]! ^= 1 << int(0, 7);
    const b = decodeInputPacket(bad);
    out.push({
      ack: packet.ackTick,
      interp: packet.interpTicks,
      raw,
      bytes: hex(bytes),
      decoded: hashNumbers([
        decoded.ackTick,
        decoded.interpTicks,
        ...decoded.cmds.flatMap(cmdNumbers),
      ]),
      bad: hex(bad),
      badDecoded: b
        ? hashNumbers([b.ackTick, b.interpTicks, ...b.cmds.flatMap(cmdNumbers)])
        : null,
    });
  }
  return out;
}

// --- Events -----------------------------------------------------------------
type Tagged = unknown;
const tag = (v: unknown): Tagged => {
  if (v === null || v === undefined) return null;
  if (Array.isArray(v)) return { a: v.map(tag) };
  if (typeof v === "object") {
    const o = v as Record<string, unknown>;
    if (
      Object.keys(o).length === 3 &&
      typeof o.x === "number" &&
      typeof o.y === "number" &&
      typeof o.z === "number"
    )
      return { v: [o.x, o.y, o.z] };
    return { o: Object.entries(o).map(([k, x]) => [k, tag(x)]) };
  }
  return v;
};
function randomValue(depth: number): unknown {
  const k = int(0, depth > 3 ? 4 : 7);
  if (k === 0) return r() < 0.5;
  if (k === 1) return int(-100, 100000);
  if (k === 2) return real();
  if (k === 3) return text();
  if (k === 4)
    return r() < 0.3
      ? null
      : { x: real(), y: real(), z: r() < 0.1 ? 20000 : real() };
  if (k === 5)
    return Array.from({ length: int(0, 4) }, () => randomValue(depth + 1));
  return { [pick(["a", "b", "kind"])]: randomValue(depth + 1), n: int(0, 9) };
}
function randomEvent(): Record<string, unknown> {
  const e: Record<string, unknown> = {
    type: pick(["sound", "effect", "death", "damage", "hud", "round"]),
  };
  for (const k of [
    "to",
    "notTo",
    "team",
    "name",
    "pos",
    "amount",
    "params",
    "stop",
  ]) {
    if (r() < 0.4)
      e[k] =
        k === "to" || k === "notTo" || k === "team"
          ? int(1, 4)
          : k === "stop"
            ? r() < 0.5
            : randomValue(1);
  }
  return e;
}
/** A structural hash of an event value; the Rust test walks its `Value` the same way. */
function valueHash(v: unknown): number {
  if (v === null || v === undefined) return hashNumbers([0]);
  if (typeof v === "boolean") return hashNumbers([1, +v]);
  if (typeof v === "number") return hashNumbers([2, v]);
  if (typeof v === "string") return hashNumbers([3, hashString(v)]);
  if (Array.isArray(v)) return hashNumbers([5, v.length, ...v.map(valueHash)]);
  const o = v as Record<string, unknown>;
  if (
    Object.keys(o).length === 3 &&
    typeof o.x === "number" &&
    typeof o.y === "number" &&
    typeof o.z === "number"
  )
    return hashNumbers([4, o.x, o.y, o.z]);
  return hashNumbers([
    6,
    ...Object.entries(o).flatMap(([k, x]) => [hashString(k), valueHash(x)]),
  ]);
}
const eventHash = (e: unknown): number => {
  const { type, ...rest } = e as Record<string, unknown>;
  return hashNumbers([hashString(type as string), valueHash(rest)]);
};

function events() {
  const table = new ServerStringTable();
  const out = [];
  for (let i = 0; i < 200; i++) {
    const e = randomEvent();
    const w = new BitWriter();
    const used: number[] = [];
    writeEvent(w, e as never, table, used);
    out.push({
      event: tag(e),
      bytes: hex(w.toBytes()),
      bits: w.bitLength,
      used,
    });
  }
  return out;
}

// --- Reliable packets -------------------------------------------------------
function reliable() {
  const table = new ServerStringTable();
  const client = new ClientStringTable();
  const w = new ReliableWriter();
  const out = [];
  for (let i = 0; i < 60; i++) {
    const tick = int(0, 1e6);
    w.begin(tick);
    const messages: unknown[] = [];
    for (let m = int(0, 5); m > 0; m--) {
      const k = int(0, 4);
      if (k === 0) {
        const e = randomEvent();
        const ew = new BitWriter();
        const used: number[] = [];
        writeEvent(ew, e as never, table, used);
        for (const id of used) {
          w.string(id, table.strings[id]!);
          messages.push(["s", id, table.strings[id]]);
        }
        w.event(ew.toBytes(), ew.bitLength);
        messages.push(["e", hex(ew.toBytes()), ew.bitLength]);
      } else if (k === 1) {
        const h = {
          localEntity: int(-1, 24),
          map: "ctf_2fort",
          mode: "ctf",
          maxPlayers: int(0, 24),
          seed: int(-1e9, 1e9),
          name: text(),
          snapshotInterval: 2,
        };
        w.hello(h);
        messages.push(["h", h]);
      } else if (k === 2) {
        const p = {
          entity: int(1, 24),
          present: r() < 0.7,
          name: text(),
          bot: r() < 0.5,
        };
        w.player(p);
        messages.push(["p", p]);
      } else {
        const rows = Array.from({ length: int(0, 3) }, () => ({
          entity: int(1, 24),
          score: int(-5, 90),
          kills: int(0, 40),
          deaths: int(0, 40),
          assists: int(0, 9),
          pingMs: int(-5, 20000) + 0.4,
          dominating: int(0, 3),
          ...(r() < 0.3
            ? { stats: Array.from({ length: int(0, 14) }, () => int(-2, 900)) }
            : {}),
        }));
        const ends = int(-5, 3000);
        w.scores(rows, ends);
        messages.push(["c", rows, ends]);
      }
    }
    const bytes = w.finish();
    out.push({
      tick,
      messages,
      bytes: bytes ? hex(bytes) : null,
      decoded: bytes ? decodeReliable(bytes, client)!.messages.length : 0,
    });
  }
  return out;
}

// --- Snapshots --------------------------------------------------------------
const schemas = allNetSchemas();
function randomField(kind: string): NetValue {
  if (kind === "bool") return r() < 0.5;
  if (kind === "str") return text();
  return real();
}
function record(s: NetSchema): NetValue[] {
  return s.fields.map((f) =>
    r() < 0.6
      ? f.kind === "str"
        ? ""
        : f.kind === "bool"
          ? false
          : 0
      : randomField(f.kind),
  );
}
const valueNumbers = (v: NetValue): number =>
  typeof v === "string" ? hashString(v) : Number(v);
function frameHash(f: SnapshotFrame): number {
  let h = 0x811c9dc5;
  f.keys.forEach((k, i) => {
    const s = f.states[i]!;
    h = hashNumbers(
      [k, s.serial, s.schema.id, +s.owner, ...s.values.map(valueNumbers)],
      h,
    );
  });
  return h;
}

function snapshots() {
  const table = new ServerStringTable();
  const encoder = new SnapshotEncoder(table);
  const masks = Array.from({ length: 8 }, () => int(0, 255));
  const culler = {
    clusterAt: (x: number) =>
      x < -3000 ? -1 : Math.floor(Math.abs(x) / 1000) % 8,
    row: (c: number) => Uint8Array.of(masks[c]!),
  } as unknown as PvsCuller;
  const viewers = [1, 2].map((id) => ({
    id,
    state: new ClientSnapshotState(new ClientStringKnowledge()),
    mirror: new Map<number, SnapshotFrame>(),
    lookup: new ClientStringTable(),
  }));
  interface Ent {
    key: number;
    serial: number;
    schema: NetSchema;
    rec: NetValue[];
    ownerId: number;
    ownerOnly: boolean;
    hideFrom: number;
    pos: [number, number, number];
    always: boolean;
  }
  const ents: Ent[] = [];
  const spawn = (key: number): Ent => {
    const schema = pick(schemas);
    const player = key <= 2;
    return {
      key,
      serial: int(1, 5000),
      schema: player ? schemas.find((s) => s.type === "player")! : schema,
      rec: record(player ? schemas.find((s) => s.type === "player")! : schema),
      ownerId: player ? key : r() < 0.2 ? int(1, 2) : -1,
      ownerOnly: !player && r() < 0.1,
      hideFrom: r() < 0.1 ? int(1, 2) : 0,
      pos: [int(-4000, 8000), int(-500, 500), int(0, 300)],
      always: player || r() < 0.3,
    };
  };
  for (const key of [0, 1, 2, 30, 31, 40, (1 << 20) + 8, (1 << 20) + 17])
    ents.push(spawn(key));
  let prev = new Map<number, CapturedEntity>();
  const ticks = [];
  let tick = 100;
  for (let t = 0; t < 150; t++) {
    tick += int(1, 3);
    for (const e of ents) {
      if (r() < 0.6) continue;
      for (let n = int(1, 6); n > 0; n--) {
        const i = int(0, e.schema.fields.length - 1);
        e.rec[i] = randomField(e.schema.fields[i]!.kind);
      }
      if (r() < 0.2) e.pos = [int(-4000, 8000), int(-500, 500), int(0, 300)];
    }
    if (r() < 0.15) {
      const key = int(3, 60);
      if (!ents.some((e) => e.key === key)) ents.push(spawn(key));
    }
    if (r() < 0.1 && ents.length > 3) ents.splice(int(3, ents.length - 1), 1);
    if (r() < 0.05) {
      const i = int(3, ents.length - 1);
      ents[i] = spawn(ents[i]!.key);
    }
    ents.sort((a, b) => a.key - b.key);
    const list: CapturedEntity[] = ents.map((e) => {
      const rec = Object.fromEntries(
        e.schema.fields.map((f, i) => [f.name, e.rec[i]!]),
      );
      return captureRecord(e.key, e.serial, e.schema, rec, {
        ownerId: e.ownerId,
        ownerOnly: e.ownerOnly,
        transmit: e.hideFrom ? (id) => id !== e.hideFrom : null,
        pos: { x: e.pos[0], y: e.pos[1], z: e.pos[2] },
        always: e.always,
        cluster: e.always ? -1 : culler.clusterAt(e.pos[0], 0, 0),
      });
    });
    prev = new Map(list.map((c) => [c.key, c]));
    void prev;
    const captured = { tick, list };
    const clients = viewers.map((v) => {
      const pending: unknown[] = [];
      const queued: EncodedEvent[] = [];
      while (r() < 0.3) {
        const e = randomEvent();
        const w = new BitWriter();
        const used: number[] = [];
        writeEvent(w, e as never, table, used);
        const back = int(0, 4);
        queued.push({
          tick: tick - back,
          bytes: w.toBytes(),
          bitLength: w.bitLength,
          strings: used,
          event: e as unknown as SimEvent,
        });
        pending.push([tag(e), back]);
      }
      v.state.pendingEvents = queued;
      const ack =
        r() < 0.6 && v.state.frames.length
          ? v.state.frames[int(0, v.state.frames.length - 1)]!.tick
          : 0;
      v.state.acknowledge(ack);
      const eye =
        r() < 0.1 ? null : { x: int(-2000, 6000), y: int(-300, 300), z: 64 };
      const maxBytes = r() < 0.25 ? int(60, 400) : 1400;
      const ackCmd = int(0, 1e6);
      const out = encoder.encode(v.state, captured, culler, {
        tick,
        ackCmd,
        viewer: { entityId: v.id, eye },
        maxBytes,
      });
      for (const id of out.newStrings) v.lookup.define(id, table.strings[id]!);
      const decoded = decodeSnapshot(
        out.bytes,
        (bt) => v.mirror.get(bt) ?? null,
        (id) => v.lookup.get(id),
      );
      let hash: number | string;
      if (typeof decoded === "string") hash = decoded;
      else {
        v.mirror.set(decoded.tick, decoded.frame);
        hash = hashNumbers([
          decoded.tick,
          decoded.baseTick,
          decoded.localEntity,
          decoded.ackCmd,
          frameHash(decoded.frame),
          ...decoded.events.flatMap((ev) => [ev.tick, eventHash(ev.event)]),
          ...decoded.created,
          -1,
          ...decoded.updated,
          -2,
          ...decoded.removed,
        ]);
      }
      return {
        pending,
        ack,
        eye: eye ? [eye.x, eye.y, eye.z] : null,
        maxBytes,
        ackCmd,
        bytes: hex(out.bytes),
        newStrings: out.newStrings,
        deferred: out.deferred,
        decoded: hash,
      };
    });
    ticks.push({
      tick,
      ents: ents.map((e) => ({
        key: e.key,
        serial: e.serial,
        schema: e.schema.id,
        rec: [...e.rec],
        ownerId: e.ownerId,
        ownerOnly: e.ownerOnly,
        hideFrom: e.hideFrom,
        pos: e.pos,
        always: e.always,
      })),
      clients,
    });
  }
  return { masks, ticks };
}

writeFixture(process.argv[2]!, {
  bits: bitOps(),
  inputs: inputs(),
  events: events(),
  reliable: reliable(),
  snapshots: snapshots(),
});
