/**
 * Records the round rules, the conditions, the max-speed rules and the damage knockback against made
 * worlds, for `tests/rules_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh rules`.
 */
import {
  calculateMaxSpeed,
  tfFallDamage,
  type MaxSpeedInput,
} from "../../../../lib/tf2-game/sim/class-speeds";
import { Conditions } from "../../../../lib/tf2-game/sim/conditions";
import {
  GameRules,
  type GameMode,
  type RulesOptions,
} from "../../../../lib/tf2-game/sim/rules";
import { applyPushFromDamage } from "../../../../lib/tf2-game/sim/damage-push";
import { createDamageInfo } from "../../../../lib/tf2-game/sim/damage-info";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

const r = rng(99);
const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;

// --- Rules -------------------------------------------------------------------
interface P {
  id: number;
  team: number;
  playerClass: number;
  desiredClass: number;
  lifeState: number;
  deathTime: number;
  respawnTimeOverride: number;
  removed: boolean;
  spawnOk: boolean;
  spawnPlayer(): boolean;
  isPlayer(): boolean;
}

function rulesRun(run: number) {
  const options: Partial<RulesOptions> = {
    respawnWaveTime: pick([0, 4, 10, 20]),
    bonusRoundTime: pick([1, 5]),
    preroundTime: pick([0.5, 2]),
    waitingForPlayersTime: pick([0, 1]),
    timeLimit: pick([0, 0, 1]),
    winLimit: pick([0, 0, 2]),
    maxRounds: pick([0, 0, 3]),
    stalemateEnable: r() < 0.3,
    disableRespawnTimes: r() < 0.15,
    instantRespawn: r() < 0.15,
    loopForever: r() < 0.7,
  };
  const useMode = run % 2 === 0;
  const log: number[] = [];
  const entities: (P | undefined)[] = [];
  const world = {
    curtime: 0,
    entities,
    events: {
      push: (e: Record<string, unknown>) =>
        log.push(
          1,
          hashString(String(e.kind)),
          Number(e.state ?? -1),
          Number(e.team ?? -1),
          Number(e.reason ?? -1),
          e.fullRound === undefined ? -1 : +Boolean(e.fullRound),
        ),
    },
    cleanUpMap: () => log.push(2),
    forEachEntity: (fn: (e: { acceptInput(n: string): void }) => void) =>
      fn({ acceptInput: (n) => void log.push(3, hashString(n)) }),
    forEachPlayer: (fn: (p: P) => void) =>
      entities.forEach((p) => p && !p.removed && fn(p)),
    entity: () => null,
  };
  const rules = new GameRules(world as never, options);
  if (useMode) {
    const mode: GameMode = {
      name: "test",
      onRoundStart: () => void log.push(10),
      onRoundActive: (rl) => void log.push(11, rl.state),
      think: (rl) => {
        const k = Math.floor(world.curtime * 1000) % 977;
        if (k < 3 && rl.state === 4)
          rl.setWinningTeam(2 + (k % 2), 1 + (k % 4), k !== 1);
        else if (k === 5 && rl.state === 4) rl.setStalemate(5);
      },
      onRoundWin: (rl, team, reason) =>
        void log.push(12, team, reason, rl.state),
      allowsRespawn: (_rl, p) => (p as unknown as P).id !== 3,
      respawnWaveTime: (_rl, team) => (team === 2 ? 7 : undefined),
      forceMapResetNextRound: () =>
        rules.roundsPlayed % 3 === 2 ? false : undefined,
    };
    rules.mode = mode;
  }
  const ops: number[][] = [];
  const hashes: number[] = [];
  const apply = (op: number[]) => {
    const [kind, a, b, c] = op as [number, number, number, number];
    if (kind === 0) {
      const p: P = {
        id: a,
        team: 0,
        playerClass: 0,
        desiredClass: 0,
        lifeState: 2,
        deathTime: 0,
        respawnTimeOverride: -1,
        removed: false,
        spawnOk: true,
        isPlayer: () => true,
        spawnPlayer() {
          log.push(4, this.id);
          if (!this.spawnOk) return false;
          this.lifeState = 0;
          if (this.desiredClass) this.playerClass = this.desiredClass;
          return true;
        },
      };
      entities[a] = p;
    } else if (kind === 1) delete entities[a];
    else if (entities[a]) {
      const p = entities[a]!;
      if (kind === 2) {
        p.team = b;
        p.desiredClass = c;
      } else if (kind === 3) {
        p.lifeState = b;
        p.deathTime = world.curtime;
        p.respawnTimeOverride = c;
      } else if (kind === 4) p.spawnOk = !!b;
    }
    if (kind === 5) rules.setWinningTeam(a, b, !!c);
    else if (kind === 6) rules.setStalemate(a);
    else if (kind === 7) rules.setSetup(!!a);
    else if (kind === 8) rules.setOvertime(!!a);
    else if (kind === 9) rules.setTeamRespawnWaveTime(a, b);
    else if (kind === 10) rules.addTeamScore(a, b);
  };
  for (let t = 0; t < 2500; t++) {
    world.curtime = t * 0.1;
    while (r() < 0.12) {
      const kind = pick([0, 0, 1, 2, 2, 2, 3, 3, 4, 5, 6, 7, 8, 9, 10]);
      let op = [kind, int(1, 12), 0, 0];
      if (kind === 2) op = [2, op[1]!, pick([0, 1, 2, 3]), int(0, 9)];
      else if (kind === 3)
        op = [3, op[1]!, pick([1, 2]), pick([-1, -1, 3, 20])];
      else if (kind === 4) op = [4, op[1]!, r() < 0.8 ? 1 : 0, 0];
      else if (kind === 5) {
        if (r() < 0.8) continue;
        op = [5, pick([0, 2, 3]), int(1, 8), r() < 0.7 ? 1 : 0];
      } else if (kind === 6) {
        if (r() < 0.9) continue;
        op = [6, 6, 0, 0];
      } else if (kind === 7 || kind === 8) op = [kind, r() < 0.5 ? 1 : 0, 0, 0];
      else if (kind === 9) op = [9, pick([2, 3]), pick([-1, 3, 12]), 0];
      else if (kind === 10) op = [10, pick([2, 3]), 1, 0];
      ops.push([t, ...op]);
      apply(op);
    }
    rules.think();
    const alive = entities.filter((p): p is P => !!p);
    hashes.push(
      hashNumbers([
        ...log,
        rules.state,
        rules.stateEnteredAt,
        rules.stateTransitionTime,
        rules.winningTeam,
        rules.winReason,
        rules.roundsPlayed,
        rules.roundStartTime,
        ...rules.teamScores,
        ...rules.nextRespawnWave,
        +rules.forceMapReset,
        +rules.scoreAdded,
        rules.mapStartTime,
        +rules.inSetup,
        +rules.inOvertime,
        +rules.gameOver,
        ...alive.flatMap((p) => [
          p.id,
          p.lifeState,
          rules.nextRespawnTime(p as never),
          rules.minTimeWhenPlayerMaySpawn(p as never),
          +rules.isReadyToSpawn(p as never),
          +rules.canSpawnInstantly(p as never),
        ]),
      ]),
    );
    log.length = 0;
  }
  return { options, mode: useMode, ops, hashes };
}

// --- Conditions ----------------------------------------------------------------
function conditions() {
  const c = new Conditions();
  const log: number[] = [];
  c.onAdded = (cond, provider) => log.push(1, cond, provider);
  c.onRemoved = (cond, provider) => log.push(2, cond, provider);
  const ops: number[][] = [];
  const hashes: number[] = [];
  for (let i = 0; i < 3000; i++) {
    const kind = pick([0, 0, 0, 1, 2, 3, 3, 3]);
    const op = [
      kind,
      r() < 0.5 ? int(0, 40) : int(0, 165),
      pick([-1, 0.01, 0.1, 1, 5]),
      pick([-1, 3, 9]),
    ];
    if (r() < 0.005) op[0] = 4;
    ops.push(op);
    const [k, cond, d, prov] = op as [number, number, number, number];
    if (k === 0) c.add(cond, d, prov);
    else if (k === 1) c.remove(cond);
    else if (k === 2) c.setDuration(cond, d);
    else if (k === 3) c.think(0.015);
    else c.clear();
    hashes.push(
      hashNumbers([
        ...log,
        ...c.bits,
        c.duration(cond),
        c.getProvider(cond),
        +c.critBoosted,
        +c.invulnerable,
      ]),
    );
    log.length = 0;
  }
  return { ops, hashes };
}

// --- Max speed -----------------------------------------------------------------
function speeds() {
  const out = [];
  for (let i = 0; i < 1200; i++) {
    const maybe = <T>(v: T) => (r() < 0.25 ? v : undefined);
    const input: MaxSpeedInput = JSON.parse(
      JSON.stringify({
        classIndex: int(0, 10),
        isObserver: r() < 0.05,
        observerRoaming: r() < 0.5,
        canMove: maybe(r() < 0.5),
        disguiseClass: maybe(int(0, 9)),
        stealthed: maybe(true),
        aiming: maybe(true),
        aimingWithBow: maybe(true),
        aimingSpeedMult: maybe(r() * 2),
        speedBoost: maybe(true),
        teamWin: maybe(pick(["none", "winner", "loser"])),
        weaponSpeedMod: maybe(r() * 2),
        swordSpeedMod: maybe(1 + r()),
        shieldCharging: maybe(true),
        carryingObject: maybe(true),
        loserStunned: maybe(true),
        stunByTrigger: maybe(true),
        moveSpeedMult: maybe(r() * 2),
        healTargetMaxSpeed: maybe(int(200, 750)),
        activeWeaponSpeedMult: maybe(r() * 2),
        heavyEnergyBuff: maybe(true),
        babyFaceHype: maybe(r() * 130 - 10),
      }),
    );
    const fall = r() * 2000;
    out.push({
      input,
      speed: calculateMaxSpeed(input),
      fall,
      damage: tfFallDamage(fall, int(125, 450), 0.8 + r() * 0.4),
      args: [] as number[],
    });
    const o = out[out.length - 1]!;
    const hp = int(125, 450),
      spread = 0.8 + r() * 0.4;
    o.args = [hp, spread];
    o.damage = tfFallDamage(fall, hp, spread);
  }
  return out;
}

// --- Knockback -------------------------------------------------------------------
function pushes() {
  const out = [];
  for (let i = 0; i < 1000; i++) {
    const c = new Conditions();
    if (r() < 0.05) c.add(51);
    const id = 1;
    const ducked = r() < 0.4;
    const info = createDamageInfo();
    info.attacker = r() < 0.5 ? id : 2;
    info.inflictor = 7;
    info.damage = r() * (r() < 0.1 ? 4000 : 150);
    info.damageForForce = r() < 0.3 ? r() * 150 : 0;
    info.damageType = pick([0, 2, 64, 66]);
    info.customKill = pick([0, 0, 44]);
    info.weaponId = pick([0, 61, 22]);
    const sentry =
      r() < 0.3 ? [int(-2000, 2000), int(-2000, 2000), int(-100, 100)] : null;
    const cls = int(1, 9);
    const flags = r() < 0.5 ? 1 : 0;
    const reduce = r() < 0.2 ? 0.6 : 1;
    const dir = { x: r() * 2 - 1, y: r() * 2 - 1, z: r() * 2 - 1 };
    const canMove = r() < 0.95;
    const got = {
      force: [0, 0, 0],
      rocket: false,
      airReset: false,
      blast: false,
      pushed: false,
    };
    const move = { flags, airDucked: 5 };
    const player = {
      id,
      playerClass: cls,
      origin: { x: 0, y: 0, z: 0 },
      mins: { x: -24, y: -24, z: 0 },
      maxs: { x: 24, y: 24, z: ducked ? 62 : 82 },
      move,
      cond: c,
      wornAttributes:
        reduce === 1
          ? []
          : [
              {
                apply: (k: string, v: number) =>
                  k === "damage_force_reduction" ? v * reduce : v,
              },
            ],
      weapons: [],
      activeSlot: 0,
      world: {
        rules: { canPlayerMove: () => canMove },
        options: { preroundPushFromDamage: false },
        entity: () =>
          sentry
            ? {
                isBaseObject: () => true,
                origin: { x: sentry[0], y: sentry[1], z: sentry[2] },
              }
            : null,
      },
      setBlastJumpState: () => void (got.rocket = true),
      applyAbsVelocityImpulse: (f: { x: number; y: number; z: number }) => {
        got.force = [f.x, f.y, f.z];
        got.pushed = true;
      },
      takenBlastDamageSinceLastMovement: false,
    };
    applyPushFromDamage(player as never, info, dir);
    got.airReset = move.airDucked === 0;
    got.blast = player.takenBlastDamageSinceLastMovement;
    out.push({
      cls,
      flags,
      ducked,
      reduce,
      canMove,
      hidden: c.has(51),
      self: info.attacker === id,
      damage: info.damage,
      force: info.damageForForce,
      type: info.damageType,
      custom: info.customKill,
      weapon: info.weaponId,
      sentry,
      dir: [dir.x, dir.y, dir.z],
      got,
    });
  }
  return out;
}

writeFixture(process.argv[2]!, {
  rules: Array.from({ length: 14 }, (_, i) => rulesRun(i)),
  conditions: conditions(),
  speeds: speeds(),
  pushes: pushes(),
});
