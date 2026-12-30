/**
 * Records `playerMove` over a made world with seeded inputs, for `tests/movement_traces.rs`.
 * Run with `web-rs/crates/source-sim/traces/run.sh movement`.
 */
import * as C from "../../../../lib/tf2-game/core/constants";
import type { UserCmd } from "../../../../lib/tf2-game/core/types";
import { emptyUserCmd } from "../../../../lib/tf2-game/core/types";
import {
  boxBrush,
  BoxWorld,
  rampBrush,
  waterBrush,
  type Brush,
} from "../../../../lib/tf2-game/sim/__fixtures__/box-world";
import { playerMove } from "../../../../lib/tf2-game/sim/movement";
import {
  createMoveState,
  type MoveContext,
  type MoveState,
} from "../../../../lib/tf2-game/sim/movement-types";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

const v = (x: number, y: number, z: number) => ({ x, y, z });

function world(seed: number): Brush[] {
  const r = rng(seed);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const b: Brush[] = [
    boxBrush(v(-1024, -1024, -64), v(1024, 1024, 0)),
    boxBrush(v(-1056, -1024, 0), v(-1024, 1024, 512)),
    boxBrush(v(1024, -1024, 0), v(1056, 1024, 512)),
    boxBrush(v(-1024, -1056, 0), v(1024, -1024, 512)),
    boxBrush(v(-1024, 1024, 0), v(1024, 1056, 512)),
  ];
  const surfaces = ["concrete", "metal", "ice", "sand", "wood"];
  // Clutter near the middle, so a wandering player meets it.
  for (let i = 0; i < 70; i++) {
    const x = int(-640, 600);
    const y = int(-640, 600);
    const surfaceName = surfaces[int(0, 4)]!;
    const kind = int(0, 9);
    if (kind === 0)
      b.push(
        rampBrush(x, x + int(64, 256), y, y + int(64, 192), 0, int(16, 220), {
          surfaceName,
        }),
      );
    else if (kind === 1) {
      const rise = int(6, 20);
      for (let s = 0; s < 6; s++)
        b.push(
          boxBrush(
            v(x + s * 24, y, 0),
            v(x + (s + 1) * 24, y + 96, rise * (s + 1)),
            { surfaceName },
          ),
        );
    } else if (kind === 2)
      b.push(
        boxBrush(
          v(x, y, int(50, 100)),
          v(x + int(64, 192), y + int(64, 192), 130),
          { surfaceName },
        ),
      );
    else if (kind === 3)
      b.push(
        boxBrush(v(x, y, 0), v(x + int(8, 160), y + int(8, 160), int(4, 18)), {
          surfaceName,
        }),
      );
    else if (kind === 4)
      b.push(
        boxBrush(v(x, y, 0), v(x + 49, y + 49, 82), {
          entity: 2 + int(0, 3),
          contents: C.CONTENTS_MONSTER,
        }),
      );
    else if (kind === 5)
      b.push(
        boxBrush(v(x, y, 0), v(x + 96, y + 16, 128), {
          contents: r() < 0.5 ? C.CONTENTS_REDTEAM : C.CONTENTS_BLUETEAM,
        }),
      );
    else if (kind === 6)
      b.push(waterBrush(v(x, y, 0), v(x + 256, y + 256, int(20, 200))));
    else
      b.push(
        boxBrush(
          v(x, y, 0),
          v(x + int(32, 128), y + int(32, 128), int(16, 120)),
          { surfaceName },
        ),
      );
  }
  if (seed % 3 === 0) b.push(waterBrush(v(-512, -512, 0), v(512, 0, 150)));
  if (seed % 5 === 0)
    b.push(
      boxBrush(v(0, 0, 0), v(400, 400, 60), {
        contents: C.CONTENTS_SLIME,
        surfaceName: "slime",
      }),
    );
  return b;
}

const SURFACES: Record<
  string,
  { friction: number; jumpFactor: number; maxSpeedFactor: number }
> = {
  ice: { friction: 0.1, jumpFactor: 1, maxSpeedFactor: 1 },
  sand: { friction: 0.9, jumpFactor: 0.8, maxSpeedFactor: 0.85 },
};
const DEFAULT = { friction: 0.8, jumpFactor: 1, maxSpeedFactor: 1 };

export function stateNumbers(s: MoveState): number[] {
  const o: number[] = [];
  const vec = (a: { x: number; y: number; z: number }) => o.push(a.x, a.y, a.z);
  o.push(s.classIndex, s.team, s.moveType, s.observerMode, +s.dead);
  vec(s.origin);
  vec(s.velocity);
  vec(s.baseVelocity);
  o.push(s.viewOffsetZ);
  vec(s.punchAngle);
  vec(s.punchAngleVel);
  o.push(
    s.flags,
    s.groundEntity,
    s.fallVelocity,
    s.gravity,
    s.surfaceFriction,
    hashString(s.surfaceName),
    s.maxSpeed,
  );
  o.push(
    s.oldButtons,
    s.oldForwardMove,
    +s.ducked,
    +s.ducking,
    s.duckTime,
    s.duckTimer,
    s.airDucked,
  );
  o.push(
    s.airDash,
    +s.jumping,
    s.scoutHype,
    s.waterLevel,
    s.waterType,
    s.waterJumpTime,
  );
  vec(s.waterJumpVel);
  o.push(
    s.swimSoundTime,
    s.stepSoundTime,
    s.stepSkip,
    s.stuckLast,
    +s.passingThroughEnemies,
    +s.gameMoved,
  );
  o.push(
    s.conds,
    s.stunAmount,
    +s.stunForwardOnly,
    s.stunLerpTarget,
    s.lastMovementStunChange,
    +s.stunNeedsFadeOut,
  );
  return o;
}

interface Poke {
  tick: number;
  conds?: number;
  stunAmount?: number;
  stunForwardOnly?: boolean;
  velocity?: [number, number, number];
  attrs?: number;
  moveType?: number;
  dead?: boolean;
  frozen?: boolean;
  gravity?: number;
  maxSpeed?: number;
  gameMoved?: boolean;
}

/** The item sets `attrs` picks from; the Rust side has the same table. */
function setAttrs(s: MoveState, n: number): void {
  const a = s.attrs;
  Object.assign(a, {
    jumpHeightMod: n === 1 ? 1.2 : 1,
    airControlMod: n === 2 ? 3 : 1,
    blastJumpAirControlMod: n === 2 ? 2 : 1,
    airDashCount: n === 3 ? 2 : 1,
    airDashDisabled: n === 4,
    noJump: n === 5,
    noDuck: n === 5,
    cannotSwim: n === 6,
    swimmingMastery: n === 7,
    forwardPull: n === 8 ? 50 : 0,
    hypeResetsOnJump: n === 9 ? 25 : 0,
    parachute: n === 10,
    parachuteDisabled: false,
    agilityRune: n === 11,
    spinWhileStunned: n === 12,
  });
}

function scenario(seed: number, ticks: number) {
  const r = rng(seed * 977 + 5);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const brushes = world(seed);
  const cls = 1 + (seed % 9);
  const team = 2 + (seed % 2);
  const s = createMoveState(cls, team);
  s.origin = v(int(-300, 300), int(-300, 300), int(1, 200));
  const origin = [s.origin.x, s.origin.y, s.origin.z];
  const events: number[] = [];
  const note = (...n: number[]) => events.push(...n);
  const ctx: MoveContext = {
    world: new BoxWorld(brushes),
    curtime: 0,
    filter: (e) => e !== 1,
    entityIndex: 1,
    isPlayer: (e) => e >= 2 && e <= 5,
    getEntityVelocity: (e, out) => {
      out.x = e * 10;
      out.y = -e;
      out.z = e === 3 ? -40 : 0;
    },
    surfaceProps: (n) => SURFACES[n] ?? DEFAULT,
    onLand: (f) => note(1, f),
    onFallDamage: (f) => note(2, f),
    onJump: (d) => note(3, +d),
    onFootstep: (n, vol) => note(4, hashString(n), vol),
    onWaterLevelChange: (a, b, splash) => note(5, a, b, +splash),
    onSwimSound: () => note(6),
    onChargeEnd: () => note(7),
  };

  const cmds: number[][] = [];
  const pokes: Poke[] = [];
  const hashes: number[] = [];
  const states: number[][] = [];
  const cmd: UserCmd = emptyUserCmd();
  let hold = 0;
  let yawRate = 0;
  for (let t = 0; t < ticks; t++) {
    if (hold-- <= 0) {
      hold = int(2, 50);
      const move = () => [450, 450, 450, 0, -450, 200, 3][int(0, 6)]!;
      cmd.forwardMove = move();
      cmd.sideMove = r() < 0.5 ? 0 : move();
      cmd.upMove = r() < 0.1 ? 320 : 0;
      let buttons = 0;
      if (r() < 0.35) buttons |= C.IN_JUMP;
      if (r() < 0.25) buttons |= C.IN_DUCK;
      if (r() < 0.1) buttons |= C.IN_ATTACK;
      if (r() < 0.1) buttons |= C.IN_ATTACK2;
      if (r() < 0.1) buttons |= C.IN_SPEED;
      cmd.buttons = buttons;
      cmd.viewAngles = v(int(-890, 890) / 10, int(-1800, 1800) / 10, 0);
      yawRate = r() < 0.4 ? int(-60, 60) / 10 : 0;
      // [first tick, forward, side, up, buttons, pitch, yaw, yaw a tick]
      cmds.push([
        t,
        cmd.forwardMove,
        cmd.sideMove,
        cmd.upMove,
        cmd.buttons,
        cmd.viewAngles.x,
        cmd.viewAngles.y,
        yawRate,
      ]);
    }
    cmd.viewAngles.y += yawRate;

    if (r() < 0.012) {
      const p: Poke = { tick: t };
      const kind = int(0, 9);
      if (kind === 0) p.conds = 1 << int(0, 13);
      else if (kind === 1) p.conds = 0;
      else if (kind === 2) {
        p.stunAmount = [0, 0.3, 0.75][int(0, 2)]!;
        p.stunForwardOnly = r() < 0.3;
      } else if (kind === 3) {
        p.velocity = [int(-900, 900), int(-900, 900), int(-200, 1200)];
        p.gameMoved = r() < 0.5;
      } else if (kind === 4) p.attrs = int(0, 12);
      else if (kind === 5)
        p.moveType = r() < 0.2 ? C.MOVETYPE_NOCLIP : C.MOVETYPE_WALK;
      else if (kind === 6) p.dead = r() < 0.3;
      else if (kind === 7) p.frozen = r() < 0.3;
      else if (kind === 8) p.gravity = [0, 0.5, 2][int(0, 2)]!;
      else p.maxSpeed = [80, 110, 230, 300, 400, 750][int(0, 5)]!;
      pokes.push(p);
      if (p.conds !== undefined) s.conds = p.conds;
      if (p.stunAmount !== undefined) {
        s.stunAmount = p.stunAmount;
        s.stunForwardOnly = p.stunForwardOnly!;
      }
      if (p.velocity) [s.velocity.x, s.velocity.y, s.velocity.z] = p.velocity;
      if (p.gameMoved !== undefined) s.gameMoved = p.gameMoved;
      if (p.attrs !== undefined) setAttrs(s, p.attrs);
      if (p.moveType !== undefined) s.moveType = p.moveType;
      if (p.dead !== undefined) s.dead = p.dead;
      if (p.frozen !== undefined)
        s.flags = p.frozen ? s.flags | C.FL_FROZEN : s.flags & ~C.FL_FROZEN;
      if (p.gravity !== undefined) s.gravity = p.gravity;
      if (p.maxSpeed !== undefined) s.maxSpeed = p.maxSpeed;
    }

    cmd.commandNumber++;
    playerMove(s, cmd, ctx);
    ctx.curtime += C.TICK_INTERVAL;
    const n = stateNumbers(s);
    hashes.push(hashNumbers(events, hashNumbers(n)));
    events.length = 0;
    if (t % 250 === 249) states.push(n);
  }
  return {
    seed,
    cls,
    team,
    origin,
    brushes: brushes.map((b) => ({
      planes: b.planes.map((p) => [p.normal.x, p.normal.y, p.normal.z, p.dist]),
      mins: [b.mins.x, b.mins.y, b.mins.z],
      maxs: [b.maxs.x, b.maxs.y, b.maxs.z],
      contents: b.contents,
      surface: b.surfaceName,
      entity: b.entity,
    })),
    cmds,
    pokes,
    hashes,
    states,
  };
}

const out = process.argv[2]!;
const scenarios = Array.from({ length: 27 }, (_, i) => scenario(i + 1, 1200));
writeFixture(out, { scenarios });
