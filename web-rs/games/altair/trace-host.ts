/**
 * Records co-op runs of the TypeScript HostDriver / HostSim for `tests/host.rs`, which plays the same calls in Rust and
 * holds it to the same world, snapshots, events and run log.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/altair/trace-host.ts
 *
 * Each line of `tests/host.jsonl` is one run. Floats of the world are hashed bit for bit.
 */
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  HostDriver,
  type HostEnd,
} from "@features/altair/engine/multiplayer/host-driver";
import {
  decodeSnapshot,
  type DecodedSnapshot,
} from "@features/altair/engine/multiplayer/snapshot";
import { SnapshotBuffer } from "@features/altair/engine/multiplayer/snapshot-buffer";
import type {
  GameEvent,
  GameStateSnapshot,
} from "@features/altair/engine/multiplayer/types";
import { replayRun } from "@features/altair/engine/verify/replay";

const float = new DataView(new ArrayBuffer(8));
const step = (h: number, byte: number) => Math.imul(h ^ byte, 0x01000193) >>> 0;
/** FNV-1a over the doubles; both zeros are one, as are all NaNs. */
function numbers(values: number[]): number {
  let h = 0x811c9dc5;
  for (const v of values) {
    float.setFloat64(0, v === 0 ? 0 : Number.isNaN(v) ? NaN : v, true);
    for (let i = 0; i < 8; i++) h = step(h, float.getUint8(i));
  }
  return h;
}
function text(s: string): number {
  let h = 0x811c9dc5;
  for (const b of Buffer.from(s)) h = step(h, b);
  return h;
}

/** A snapshot's text. The boss warning's timer runs down to 1e-16, which only a browser writes as script does. */
function comparable(snapshot: string): number {
  return text(
    snapshot.replace(/("bossWarning":\{"bossId":"\w+","timer":)[^}]+/, "$10"),
  );
}

/** What the world holds, one hash for each part, so that a difference names it. */
function probe(d: HostDriver): number[] {
  const sim = d.sim;
  const w = sim.world;
  const players = sim.playerIds().flatMap((id) => {
    const e = sim.getPlayer(id)!;
    const p = sim.getPlayerProgress(id)!;
    const l = sim.getLoadout(id)!;
    return [
      ...[
        e.x,
        e.y,
        e.hp,
        e.maxHp,
        e.iFrames,
        e.downTimer,
        e.revivalProgress,
        e.threatScore,
        e.damageDealt,
      ],
      ...[
        p.level,
        p.xp,
        p.kills,
        p.coins,
        l.weapons.length,
        l.passives.length,
        l.catalysts.length,
      ],
      ...l.weapons.flatMap((x) => [x.level, x.cooldownTimer]),
    ];
  });
  return [
    numbers([
      sim.tick,
      w.time,
      w.nextId,
      w.sharedKills,
      w.bossActive ? 1 : 0,
      w.bossWarning?.timer ?? -1,
    ]),
    numbers(players),
    numbers(
      w.enemies.flatMap((e) => [
        e.id,
        e.x,
        e.y,
        e.hp,
        e.maxHp,
        e.isDead ? 1 : 0,
      ]),
    ),
    numbers(
      w.projectiles.flatMap((p) => [
        p.id,
        p.x,
        p.y,
        p.vx,
        p.vy,
        p.damage,
        p.lifetime,
      ]),
    ),
    numbers(w.pickups.flatMap((p) => [p.id, p.x, p.y, p.value])),
    numbers(w.summons.flatMap((s) => [s.id, s.x, s.y, s.hp])),
  ];
}

function decoded(s: DecodedSnapshot): number {
  return numbers([
    s.tick,
    s.time,
    s.sharedKills,
    ...s.players.flatMap((p) => [
      p.x,
      p.y,
      p.hp,
      p.facingX,
      p.facingY,
      p.revive,
      p.state,
    ]),
    ...s.enemies.flatMap((e) => [
      e.id,
      e.x,
      e.y,
      e.hpFrac,
      e.isBoss ? 1 : 0,
      e.isDead ? 1 : 0,
    ]),
    ...s.projectiles.flatMap((p) => [
      p.id,
      p.x,
      p.y,
      p.vx,
      p.vy,
      p.radius,
      p.isEnemy ? 1 : 0,
      p.color,
    ]),
    ...s.pickups.flatMap((p) => [p.id, p.x, p.y, p.value]),
  ]);
}

interface Plan {
  seed: number;
  doubleTime: boolean;
  classes: string[];
  /** Game steps at most. */
  steps: number;
  /** Someone drops in and someone leaves. */
  churn: boolean;
  /** They stand still once a minute has gone, so the run is lost and ends. */
  idle?: boolean;
}

const PLANS: Plan[] = [
  {
    seed: 1,
    doubleTime: false,
    classes: ["knight", "arcanist"],
    steps: 9000,
    churn: false,
  },
  {
    seed: 2024,
    doubleTime: true,
    classes: ["ranger", "berserker", "necromancer"],
    steps: 16000,
    churn: false,
  },
  {
    seed: 77,
    doubleTime: true,
    classes: ["plague_doctor", "hemomancer", "chronomancer", "knight"],
    steps: 14000,
    churn: false,
  },
  {
    seed: 4000000000,
    doubleTime: false,
    classes: ["necromancer", "chronomancer"],
    steps: 8000,
    churn: true,
  },
  {
    seed: 9,
    doubleTime: true,
    classes: ["arcanist", "ranger"],
    steps: 30000,
    churn: false,
    idle: true,
  },
];

async function record(plan: Plan): Promise<string> {
  // The player's own stream: not the sim's.
  let a = (plan.seed ^ 0x5bd1e995) >>> 0;
  const random = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), a | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  const players = plan.classes.map((classId, slot) => ({
    playerId: `p${slot}`,
    classId,
    slot,
  }));
  // Out of slot order, so that the sorting is compared.
  if (plan.seed === 2024) players.reverse();
  const ops: unknown[] = [];
  let sent: string[] = [];
  let events: GameEvent[] = [];
  let offers: unknown[] = [];
  let ids: string[] = players.map((p) => p.playerId);
  let end: HostEnd | null = null;
  const samples: { raw: string; at: number }[] = [];
  const driver = new HostDriver({
    players,
    doubleTime: plan.doubleTime,
    seed: plan.seed,
    send: (s: GameStateSnapshot) => sent.push(JSON.stringify(s)),
    onEvents: (e) => events.push(...e),
    onLevelUpOffer: (id, offer) =>
      offers.push([id, offer.choices, offer.remaining, offer.level]),
    onEnd: (e) => (end = e),
  });
  let now = 1000;
  driver.advance(now);
  ops.push(["a", now, 0, [], [], [], probe(driver)]);

  const heading = new Map<string, number>();
  const quiet = new Map<string, number>();
  let n = 0;
  let joined = false;
  let left = false;
  while (!end && driver.sim.tick < plan.steps) {
    n++;
    if (plan.churn && !joined && driver.sim.tick > 1500) {
      joined = true;
      const init = { playerId: "late", classId: "ranger", slot: 3 };
      driver.sim.addPlayer(init);
      ids.push("late");
      ops.push(["j", init]);
    }
    if (plan.churn && joined && !left && driver.sim.tick > 3000) {
      left = true;
      driver.sim.removePlayer("p1");
      ids = ids.filter((i) => i !== "p1");
      ops.push(["r", "p1"]);
    }

    for (const id of ids) {
      if ((quiet.get(id) ?? 0) > n) continue;
      if (random() < 0.002) quiet.set(id, n + 40);
      const me = driver.sim.getPlayer(id)!;
      const downed = ids
        .map((o) => driver.sim.getPlayer(o)!)
        .find((o) => o.isDowned);
      const world = driver.sim.world;
      // Revive a teammate, else flee what is near, else fetch, else wander around the others.
      let tx = 0;
      let ty = 0;
      const near = world.enemies.filter(
        (e) => !e.isDead && Math.hypot(e.x - me.x, e.y - me.y) < 90,
      );
      const pickup = world.pickups.find(
        (p) => Math.hypot(p.x - me.x, p.y - me.y) < 300,
      );
      let h = heading.get(id) ?? random() * 6.28;
      h += (random() - 0.5) * 0.3;
      heading.set(id, h);
      const lead = driver.sim.getPlayer(ids[0]!)!;
      if (downed && downed !== me) {
        tx = downed.x - me.x;
        ty = downed.y - me.y;
      } else if (near.length > 2) {
        for (const e of near) {
          tx += me.x - e.x;
          ty += me.y - e.y;
        }
      } else if (Math.hypot(lead.x - me.x, lead.y - me.y) > 250) {
        tx = lead.x - me.x;
        ty = lead.y - me.y;
      } else if (pickup) {
        tx = pickup.x - me.x;
        ty = pickup.y - me.y;
      } else {
        tx = Math.cos(h);
        ty = Math.sin(h);
      }
      const m = Math.hypot(tx, ty) || 1;
      // Longer than one now and then, so that the clamp is compared.
      const scale = random() < 0.05 ? 1.7 : 1;
      // Not a hair below zero: `Math.round` would make it -0, which the live TypeScript host keeps and the log (JSON,
      // so the server's replay, and the Rust host) does not.
      const flat = (v: number) =>
        Math.abs(v) < 0.01 ? 0 : Math.round(v * 1000) / 1000;
      const dx = flat((tx / m) * scale);
      const dy = flat((ty / m) * scale);
      if (plan.idle && driver.sim.tick > 3600) continue;
      if (id === ids[0]) {
        driver.localInput(id, dx, dy);
        ops.push(["l", id, dx, dy]);
      } else if (n % 4 === 0) {
        driver.input(id, dx, dy, now);
        ops.push(["i", id, dx, dy, now]);
      }
    }

    for (const id of driver.sim.pendingLevelUpPlayers()) {
      // The last player often lets the overlay time out.
      if (random() < (id === ids[ids.length - 1] ? 0.002 : 0.05)) {
        const pick =
          random() < 0.05
            ? 7
            : Math.floor(
                random() * driver.sim.getPendingLevelUp(id)!.choices.length,
              );
        ops.push(["c", id, pick, driver.chooseUpgrade(id, pick)]);
      }
    }

    now += n % 701 === 0 ? 450 : 40 + Math.floor(random() * 25);
    sent = [];
    events = [];
    offers = [];
    const steps = driver.advance(now);
    ops.push([
      "a",
      now,
      steps,
      sent.map(comparable),
      events,
      offers,
      probe(driver),
    ]);
    if (n % 1500 < 3 && sent.length > 0)
      samples.push({ raw: sent[0]!, at: now });
  }

  // What a guest makes of the host's snapshots.
  const buffer = new SnapshotBuffer();
  const views: unknown[] = [];
  for (const { raw, at } of samples) {
    const d = decodeSnapshot(JSON.parse(raw))!;
    const kept = buffer.push(d, at);
    views.push([
      raw,
      at,
      kept,
      decoded(d),
      [-60, -10, 10, 100].map((o) => decoded(buffer.sample(at + o)!)),
    ]);
  }

  const over = end as HostEnd | null;
  const log = driver.sim.getRunLog();
  const replay = await replayRun(log);
  if (!replay.ok)
    throw new Error(`TypeScript cannot replay its own log: ${replay.detail}`);
  const seen = new Map<string, number>();
  for (const op of ops as unknown[][]) {
    if (op[0] === "a")
      for (const e of op[4] as GameEvent[])
        seen.set(e.type, (seen.get(e.type) ?? 0) + 1);
  }
  console.log([...seen].map(([k, v]) => `${k} ${v}`).join(", "));
  console.log(
    `seed ${plan.seed}: ${driver.sim.tick} steps, ${driver.sim.world.time.toFixed(0)} s, ${driver.sim.status}, ` +
      `bosses ${driver.sim.bossesDefeated.join(",") || "none"}, boss met ${driver.sim.world.bossActive}, ` +
      `levels ${driver.sim.getPlayerStats().map((p) => p.level)}, log ${log.ev.length}`,
  );
  return JSON.stringify({
    seed: plan.seed,
    doubleTime: plan.doubleTime,
    players,
    ops,
    views,
    ended: !!over,
    log: JSON.stringify(log),
    stats: driver.sim.getPlayerStats(),
    sharedKills: driver.sim.world.sharedKills,
    time: driver.sim.world.time,
  });
}

const lines: string[] = [];
for (const plan of PLANS) lines.push(await record(plan));
writeFileSync(
  join(import.meta.dirname, "tests/host.jsonl"),
  lines.join("\n") + "\n",
);
