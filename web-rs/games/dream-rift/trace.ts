/**
 * Runs of Dream Rift played by the TypeScript `GameSession` itself (director, world and patterns), for the Rust one to
 * repeat (`scripts/web-rs/traces.ts`). Its canvas, sound, store and socket are stubbed, and whatever it says to them is
 * part of the state that is compared. An act is a number of frames with the same keys held, or a relayed message. Most
 * runs begin with ships that cannot be hit and are helped against bosses, so that every stage and card comes up.
 */
import { GameSession } from "@features/dream-rift/engine/net/session";
import { setCanvasFactory } from "@features/dream-rift/engine/render/surface";
import { STAGES } from "@features/dream-rift/engine/data/stages";
import { dreamRiftAssistFlags } from "@features/dream-rift/engine/assist-profile";
import { useDreamRift } from "@features/dream-rift/engine/store";
import { mulberry32 } from "@/lib/core/rng";

const DIFFICULTIES = ["easy", "normal", "hard", "lunatic"] as const;
const CHARS = ["bllm", "mls", "qln", "dyj", "lmy"] as const;

// A canvas that takes anything and draws nothing.
const fakeContext: unknown = new Proxy(
  {},
  { get: () => () => ({ addColorStop() {}, width: 0 }), set: () => true },
);
setCanvasFactory((w, h) => ({
  canvas: { width: w, height: h },
  ctx: fakeContext,
}));
Object.assign(globalThis, {
  requestAnimationFrame: () => 0,
  cancelAnimationFrame: () => {},
});

/** FNV-1a over numbers as their bits and words as their bytes. */
class Digest {
  h = 0x811c9dc5;
  private f = new Float64Array(1);
  private b = new Uint8Array(this.f.buffer);
  byte(v: number) {
    this.h = Math.imul(this.h ^ v, 0x01000193) >>> 0;
  }
  add(...values: unknown[]) {
    for (const v of values) {
      if (typeof v === "number" || typeof v === "boolean") {
        const n = Number(v);
        this.f[0] = Number.isNaN(n) ? NaN : n === 0 ? 0 : n;
        if (Number.isNaN(n)) this.byte(0xfe);
        else for (const x of this.b) this.byte(x);
      } else if (v === null || v === undefined) this.byte(0xfd);
      else {
        for (const x of Buffer.from(String(v))) this.byte(x);
        this.byte(0xff);
      }
    }
  }
}

/* eslint-disable @typescript-eslint/no-explicit-any */
function digest(s: any, log: unknown[][]): unknown {
  const d = new Digest();
  const w = s.world;
  for (const p of w.players)
    d.add(
      p.slot,
      p.x,
      p.y,
      p.lives,
      p.bombs,
      p.power,
      p.graze,
      p.score,
      p.pointItems,
      p.hitboxR,
      p.invuln,
      p.deathbombWindow,
      p.bombActive,
      p.dead,
      p.respawnTimer,
      p.focus,
      p.firing,
      p.shotCd,
      p.renderX,
      p.renderY,
      p.prevRenderX,
      p.prevRenderY,
      p.moveDir,
      p.deaths,
      p.spellsCaptured,
      p.animTime,
    );
  const n: number[] = [];
  const pool = (all: any, each: (o: any) => void) => {
    n.push(all.activeCount);
    all.forEach(each);
  };
  pool(w.bullets, (b) =>
    d.add(
      b.x,
      b.y,
      b.prevX,
      b.prevY,
      b.vx,
      b.vy,
      b.speed,
      b.angle,
      b.accel,
      b.angularVel,
      b.minSpeed,
      b.maxSpeed,
      b.radius,
      b.drawRadius,
      b.shape,
      b.color,
      b.age,
      b.ttl,
      b.grazedMask,
      b.spin,
      b.dying,
    ),
  );
  pool(w.shots, (o) =>
    d.add(
      o.x,
      o.y,
      o.prevX,
      o.prevY,
      o.vx,
      o.vy,
      o.damage,
      o.radius,
      o.ownerSlot,
      o.kind,
      o.color,
      o.homing,
      o.targetId,
      o.age,
      o.pierce,
    ),
  );
  pool(w.items, (o) =>
    d.add(
      o.x,
      o.y,
      o.prevX,
      o.prevY,
      o.vx,
      o.vy,
      o.kind,
      o.age,
      o.attracted,
      o.value,
    ),
  );
  pool(w.enemies, (e) =>
    d.add(
      e.id,
      e.x,
      e.y,
      e.prevX,
      e.prevY,
      e.hp,
      e.maxHp,
      e.radius,
      e.variant,
      e.color,
      e.age,
      e.lifetime,
      e.enterX,
      e.enterY,
      e.holdFrames,
      e.exitDir,
      e.speed,
      e.patternId,
      e.dead,
      e.hitFlash,
    ),
  );
  pool(w.effects, (e) =>
    d.add(
      e.x,
      e.y,
      e.prevX,
      e.prevY,
      e.vx,
      e.vy,
      e.age,
      e.ttl,
      e.kind,
      e.color,
      e.size,
    ),
  );
  const b = w.boss;
  if (b)
    d.add(
      b.x,
      b.y,
      b.prevX,
      b.prevY,
      b.targetX,
      b.targetY,
      b.hp,
      b.phaseMaxHp,
      b.phaseIndex,
      b.phaseStartFrame,
      b.timeLeftFrames,
      b.themeIndex,
      b.defeated,
      b.introFrames,
      b.moveTimer,
      b.hitFlash,
      b.name,
    );
  else d.add(null);
  d.add(
    w.rng.s,
    w.bossVulnerable,
    s.stageIndex,
    s.phase,
    s.phaseFrame,
    s.runFrames,
    s.netTick,
    s.pendingPeerDamage,
    s.dialogueIndex,
    s.enemyIdCounter,
    s.nextGrazeMilestone,
    s.nextScoreMilestone,
    s.commentSalt,
    s.ambientTimer,
    s.hiScore,
    useDreamRift.getState().paused,
    s.ending?.frames ?? -1,
    s.ending?.cleared ?? false,
  );
  const said = new Digest();
  for (const entry of log.splice(0)) said.add(...entry);
  return { f: w.frame, h: d.h, n, p: s.phase, s: said.h };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r = mulberry32((seed * 7919 + 13) | 0);
  const upTo = (n: number) => Math.floor(r() * n);
  const role = seed % 3; // alone, host of a lobby, guest
  const players = role === 0 ? 1 : 2 + upTo(3);
  const localSlot = role === 2 ? 1 + upTo(players - 1) : 0;
  const roster = Array.from({ length: players }, (_, slot) => ({
    slot,
    userId: `u${slot}`,
    name: `P${slot}`,
    charId: CHARS[(seed + slot) % CHARS.length]!,
    isHost: slot === 0,
    isLocal: slot === localSlot,
  }));
  const hard = seed % 4 !== 3;
  const settings =
    seed % 5 === 4 && role === 0
      ? {
          ranked: false,
          holdToPress: true,
          speedFloor: 0.5,
          calmVisuals: true,
          colorSafe: false,
          noTimedInput: true,
        }
      : null;
  const practice =
    seed % 12 === 6
      ? { stage: upTo(3), boss: r() < 0.5 ? "boss" : "mid", card: 0 }
      : null;
  if (practice) practice.card = practice.boss === "boss" ? upTo(4) : 0;
  const config = {
    difficulty: DIFFICULTIES[seed % 4]!,
    seed: (seed * 2654435761) >>> 0,
    roster,
    isHost: role !== 2,
    localSlot,
    solo: role === 0,
    hiScore: seed % 2 ? 4000 : 0,
    dice: (seed * 31337) | 0,
    settings,
    practice,
    stage: practice || seed % 5 === 0 ? 0 : upTo(3),
    invulnerable: hard,
    lives: hard ? 30 : 3,
    power: seed % 2 ? 128 : upTo(100),
    bombs: hard ? 8 : 2,
  };
  yield [config];

  const random = Math.random;
  Math.random = mulberry32(config.dice);
  try {
    const log: unknown[][] = [];
    let held = { frame: {} as any, pausePressed: false, advancePressed: false };
    const sent = (msg: any) => {
      const d = msg.d
        ? Object.keys(msg.d)
            .sort()
            .flatMap((k) => [k, msg.d[k]])
        : [];
      log.push(["send", msg.k, msg.slot ?? -1, ...d]);
    };
    useDreamRift.setState({
      mode: config.solo ? "single" : "multi",
      paused: false,
      showHitbox: false,
      setStageBanner: (b: any) =>
        log.push(["banner", b?.title ?? null, b?.subtitle ?? null]),
      setDialogue: (v: any) =>
        log.push(
          v
            ? [
                "dialogue",
                v.speakerSide,
                v.speakerName,
                v.speakerChar,
                v.bossSprite,
                v.text,
                v.index,
                v.total,
              ]
            : ["dialogue", null],
        ),
      setResult: (v: any) =>
        log.push([
          "result",
          v.cleared,
          v.stageReached,
          v.score,
          v.graze,
          v.spellsCaptured,
          v.deaths,
          v.character,
          v.difficulty,
          ...v.perPlayer.flatMap((p: any) => [
            p.slot,
            p.name,
            p.score,
            p.charId,
          ]),
          v.combinedScore,
          v.timeSurvived,
          v.playerCount,
          v.isHost,
        ]),
      setScreen: () => {},
    });
    const session: any = new GameSession({
      transport: {
        isHost: config.isHost,
        localSlot,
        send: sent,
        start: () => {},
        stop: () => {},
      },
      difficulty: config.difficulty,
      seed: config.seed,
      roster,
      canvas: { getContext: () => fakeContext } as any,
      music: {
        play: (t: string) => log.push(["music", t]),
        stop: () => {},
      } as any,
      sfx: { play: (name: string) => log.push(["sfx", name]) } as any,
      input: { poll: () => held, setBindings: () => {} } as any,
      hiScore: config.hiScore,
      practice: practice
        ? {
            ...(practice as any),
            onEnd: (o: any) =>
              log.push([
                "practiced",
                o.stage,
                o.boss,
                o.card,
                o.captured,
                o.reason,
              ]),
          }
        : undefined,
    });
    session.renderer = {
      render: () => {},
      setStage: (index: number, theme: number) =>
        log.push(["stage", index, theme]),
      setBossSheet: (key: string) => log.push(["sheet", key]),
      addComment: (text: string, color: string) =>
        log.push(["comment", text, color]),
      flashScreen: (color: string, amount: number) =>
        log.push(["flash", color, amount]),
    };
    session.setAssist(dreamRiftAssistFlags(settings as any));
    session.start();
    if (config.stage) session.enterStage(config.stage);
    const boost = () => {
      for (const p of session.world.players) {
        if (config.invulnerable) p.invuln = 1_000_000;
        p.lives = config.lives;
        p.power = config.power;
        p.bombs = config.bombs;
      }
    };
    boost();
    // What starting said is said again by no act.
    log.length = 0;

    let done = 0;
    for (let step = 0; step < 900 && done < 12; step++) {
      const boss = session.world.boss;
      const talking =
        session.phase === "preDialogue" || session.phase === "postDialogue";
      let act: any;
      // A card the boss at hand does not have stops the TypeScript engine.
      const cards =
        STAGES[session.stageIndex]![
          session.phase === "boss" ? "boss" : "midboss"
        ].cards.length;
      const chance = r();
      if (boss && boss.introFrames <= 0 && chance < 0.12) {
        act = {
          hear: {
            k: "dmg",
            d: { v: 100 + upTo(1500) + (r() < 0.5 ? 0.5 : 0) },
          },
        };
      } else if (chance < 0.2) {
        const slot = upTo(players + 1);
        const messages = [
          {
            k: "p",
            slot,
            d: {
              x: upTo(384),
              y: upTo(448),
              f: upTo(2),
              fo: upTo(2),
              l: upTo(4),
              b: upTo(4),
              d: r() < 0.1 ? 1 : 0,
              s: upTo(3) * 1000,
              p: upTo(129),
              m: upTo(3) - 1,
            },
          },
          { k: "death", slot },
          { k: "bomb", slot },
          { k: "advance" },
          { k: "comment", d: { text: "gg", color: "#fff" } },
          {
            k: "world",
            d: {
              hp: upTo(3000),
              mx: upTo(2) * 3000,
              idx: upTo(3),
              bx: upTo(384),
              by: upTo(200),
              tl: upTo(2000),
            },
          },
          { k: "cmd", d: { t: "card", index: upTo(cards), captured: upTo(2) } },
          { k: "nonsense" },
        ];
        act = { hear: messages[upTo(messages.length)] };
      } else if (role === 2 && chance < 0.34) {
        const phases = [
          "intro",
          "waves",
          "midboss",
          "bridge",
          "preDialogue",
          "boss",
          "postDialogue",
          "stageClear",
        ];
        const at = phases.indexOf(session.phase);
        const cmds: any[] = [
          { t: "phase", phase: phases[(at + 1) % phases.length] },
          { t: "dlgAdvance", index: session.dialogueIndex + 1 },
          {
            t: "card",
            index: ((boss?.phaseIndex ?? 0) + 1) % cards,
            captured: upTo(2),
          },
          { t: "stage", stage: (session.stageIndex + 1) % 3 },
          { t: r() < 0.5 ? "victory" : "gameover" },
        ];
        const pick =
          talking && r() < 0.8
            ? 1
            : boss && r() < 0.6
              ? 2
              : r() < 0.93
                ? 0
                : 3 + upTo(2);
        act = { hear: { k: "cmd", d: cmds[pick] } };
      } else {
        const keys =
          (upTo(16) & (r() < 0.6 ? 15 : 0)) |
          (r() < 0.85 ? 16 : 0) |
          (r() < 0.01 ? 32 : 0) |
          (r() < 0.3 ? 64 : 0);
        act = {
          run: {
            keys,
            pause: config.solo && r() < 0.02,
            advance: talking ? r() < 0.6 : r() < 0.05,
            n: 1 + upTo(talking ? 4 : 40),
          },
        };
      }
      if (act.hear) session.onRelay(act.hear);
      else {
        const k = act.run.keys;
        const frame = {
          up: !!(k & 1),
          down: !!(k & 2),
          left: !!(k & 4),
          right: !!(k & 8),
          shot: !!(k & 16),
          bomb: !!(k & 32),
          focus: !!(k & 64),
        };
        for (let i = 0; i < act.run.n; i++) {
          held = {
            frame,
            pausePressed: i === 0 && act.run.pause,
            advancePressed: act.run.advance,
          };
          // The loop stops itself once the results are out.
          if (session.running) session.tick();
        }
        // A paused run is let go on again.
        if (useDreamRift.getState().paused && r() < 0.5)
          useDreamRift.setState({ paused: false });
        else if (useDreamRift.getState().paused) act.run.stay = true;
        if (!act.run.stay) act.run.unpause = true;
      }
      yield [act, digest(session, log)];
      if (!session.running) done++;
    }
    session.running = false;
  } finally {
    Math.random = random;
  }
}
