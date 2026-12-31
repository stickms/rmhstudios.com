/**
 * Runs of Void Breaker played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`).
 * `Math.random` is the seeded generator both have. An act is some frames with the same keys held, or what the screens do
 * between them. Every other run begins strong, so that the late waves and every boss come up; one act in ten holds
 * blind keys. A state is written with its numbers in millionths: the two engines are held within that distance.
 */
import { mulberry32 } from '@/lib/core/rng';
import { voidBreakerAssistFlags } from '@features/void-breaker/engine/assist-profile';
import { CHARACTERS, getCharacter } from '@features/void-breaker/engine/characters';
import { VoidBreakerEngine } from '@features/void-breaker/engine/game';
import { emptyMeta, META_NODES, metaBonuses } from '@features/void-breaker/engine/metaProgression';
import { combineModifiers, MODIFIERS } from '@features/void-breaker/engine/modifiers';
import type { InputState } from '@features/void-breaker/engine/types';
import { UPGRADE_DEFS } from '@features/void-breaker/engine/upgrades';
import { getWeapon, WEAPONS } from '@features/void-breaker/engine/weapons';

/** A number in millionths, as the Rust test writes it. */
const q = (x: number) => (Number.isFinite(x) ? Math.floor(x * 1e6 + 0.5) + 0 : null);

/** An object with every number in millionths. */
function cut(value: unknown): unknown {
  if (typeof value === 'number') return q(value);
  if (Array.isArray(value)) return value.map(cut);
  if (value === null || typeof value !== 'object') return value;
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, cut(v)]));
}

/* eslint-disable @typescript-eslint/no-explicit-any */
function snapshot(game: VoidBreakerEngine): unknown {
  const g = game as any;
  const active = <T extends { active: boolean }>(pool: T[]) =>
    pool.flatMap((item, slot) => (item.active ? [{ slot, ...item }] : []));
  const a = g.abilityProg.abilities;
  const d = g.dialogue.active;
  return cut({
    state: g.state,
    wave: g.wave,
    timers: [g.waveBreakTimer, g.countdownTimer, g.elapsedMs, g.hitStopTimer, g.slowMoTimer, g.arenaPhase],
    alive: [g.waveEnemiesAlive, g.waveEnemiesStartCount, g.waveEnemiesKilledCount],
    score: g.score,
    multipliers: [g.shardMultiplier, g.comboMultiplier, g.surgeMultiplier, g.maxMultiplier],
    combo: [g.comboCount, g.comboTimer, g.maxCombo],
    counts: [g.enemiesKilled, g.shardsCollected, g.detonations, g.bossesKilled, g.focusUsed],
    flags: [g.victory, g.controlsInverted, g.upgradeIsBossReward],
    shake: [g.shakeX, g.shakeY, g.trauma],
    wing: g.wingLevel,
    player: g.player,
    enemies: active(g.enemies),
    projectiles: active(g.projectiles),
    shards: active(g.shards),
    particles: active(g.particles),
    hearts: active(g.heartPickups),
    popups: g.popups.map((p: any) => [p.text, p.x, p.y, p.life, p.color]),
    shockwaves: g.shockwaves.map((s: any) => [s.x, s.y, s.radius, s.life, s.color, s.width]),
    orbitals: g.orbitals.map((o: any) => [o.x, o.y]),
    pending: g.pendingUpgrades.map((c: any) => [c.id, c.owned]),
    stacks: Object.entries(g.upgradeStacks),
    stats: g.stats,
    abilities: [
      [...a.unlockedIds],
      a.voidPulseCooldown,
      a.phaseShiftCooldown,
      a.phaseShiftActive,
      a.phaseShiftTimer,
      a.reflectShieldCooldown,
      a.reflectShieldActive,
      a.reflectShieldTimer,
      a.allySynergyCooldown,
      a.allySynergyActive,
      a.allySynergyTimer,
    ],
    ally: (({ active, x, y, hp, state, reviveTimer, fireTimer, aimAngle, phase }) => [
      active,
      x,
      y,
      hp,
      state,
      reviveTimer,
      fireTimer,
      aimAngle,
      phase,
    ])(g.allyCtrl.ally),
    obstacles: g.obstacles.map((o: any) => [o.active, o.hp]),
    map: g.currentMapConfig.id,
    boss: g.currentBossName,
    dialogue: d ? [d.line.speaker, g.dialogue.getDisplayText(), d.timer] : null,
    sfx: g.sfxEvents.map((e: any) => [e.name, e.pitch ?? null, e.gain ?? null]),
  });
}
/* eslint-enable @typescript-eslint/no-explicit-any */

const NOTHING: InputState = {
  up: false,
  down: false,
  left: false,
  right: false,
  mouseX: 800,
  mouseY: 500,
  detonate: false,
  dash: false,
  focus: false,
  pause: false,
  voidPulse: false,
  phaseShift: false,
  reflectShield: false,
  allySynergy: false,
};
/** The bits of an act's `keys`, from the lowest. */
const KEYS = [
  'up',
  'down',
  'left',
  'right',
  'detonate',
  'dash',
  'focus',
  'pause',
  'voidPulse',
  'phaseShift',
  'reflectShield',
  'allySynergy',
] as const;
/** How often each of the keys after the four ways is held. */
const HOW_OFTEN = [0.06, 0.05, 0.03, 0.004, 0.08, 0.05, 0.05, 0.05];

/** Runs away from what is near, toward what lies loose, and shoots the nearest. */
function hands(game: VoidBreakerEngine, roll: () => number): { keys: number; x: number; y: number } {
  const p = game.player;
  let dx = (800 - p.x) / 900;
  let dy = (500 - p.y) / 900;
  let aim = { x: p.x + 100, y: p.y };
  let near = Infinity;
  const flee = (x: number, y: number, weight: number) => {
    const d = Math.max(20, Math.hypot(x - p.x, y - p.y));
    if (d < 260) {
      dx -= ((x - p.x) / d) * (weight / d) * 60;
      dy -= ((y - p.y) / d) * (weight / d) * 60;
    }
  };
  for (const e of game.enemies) {
    if (!e.active) continue;
    const d = Math.hypot(e.x - p.x, e.y - p.y);
    if (d < near) {
      near = d;
      aim = { x: e.x, y: e.y };
    }
    flee(e.x, e.y, 1);
  }
  for (const b of game.projectiles) if (b.active && !b.isPlayer) flee(b.x, b.y, 2);
  const loose = game.shards.find((s) => s.active && !s.collected) ?? game.heartPickups.find((h) => h.active);
  if (loose) {
    dx += (loose.x - p.x) / 500;
    dy += (loose.y - p.y) / 500;
  }
  const held = [dy < -0.15, dy > 0.15, dx < -0.15, dx > 0.15, ...HOW_OFTEN.map((often) => roll() < often)];
  return { keys: held.reduce((bits, on, i) => bits | (on ? 1 << i : 0), 0), x: aim.x, y: aim.y };
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const roll = mulberry32((seed * 7919 + 13) | 0);
  const pick = <T>(from: readonly T[]) => from[Math.floor(roll() * from.length)]!;
  const strong = seed % 2 === 1;
  const start = {
    seed: (seed * 2654435761) >>> 0,
    character: pick(CHARACTERS).id,
    weapon: WEAPONS[seed % WEAPONS.length]!.id,
    levels:
      seed % 3 ? Object.fromEntries(META_NODES.map((n) => [n.id, Math.floor(roll() * (n.maxLevel + 1))])) : null,
    mods: MODIFIERS.filter(() => roll() < 0.2).map((m) => m.id),
    hp: strong ? 400 : 0,
    damage: strong ? [3, 8, 20][Math.floor(seed / 2) % 3]! : 0,
    rush: seed % 4 === 3,
    profile:
      seed % 6 === 4
        ? { ranked: false, speedFloor: 0.7, calmVisuals: seed % 12 === 4, holdToPress: true, noTimedInput: true }
        : null,
    upgrades: strong ? UPGRADE_DEFS.filter(() => roll() < 0.3).map((u) => u.id) : [],
  };

  const random = mulberry32(start.seed | 0);
  const real = Math.random;
  const seeded = <T>(run: () => T): T => {
    Math.random = random;
    try {
      return run();
    } finally {
      Math.random = real;
    }
  };

  const game = new VoidBreakerEngine();
  game.character = getCharacter(start.character);
  game.weapon = getWeapon(start.weapon);
  if (start.levels) game.metaBonuses = metaBonuses({ ...emptyMeta(), levels: start.levels });
  const { effects } = combineModifiers(start.mods);
  game.runModifiers = {
    ...effects,
    maxHpDelta: effects.maxHpDelta + start.hp,
    damageBonus: effects.damageBonus + start.damage,
  };
  game.bossRush = start.rush;
  game.assist = voidBreakerAssistFlags(start.profile as never);
  seeded(() => {
    game.startGame();
    for (const id of start.upgrades) {
      game.state = 'upgrade';
      game.pendingUpgrades = [{ id } as never];
      game.applyUpgrade(id);
    }
    if (start.upgrades.length) {
      game.state = 'countdown';
      game.waveBreakTimer = 0;
    }
    game.sfxEvents.length = 0;
  });
  yield [start];

  for (let act = 0; act < (strong ? 1100 : 400) && game.state !== 'gameOver'; act++) {
    let said: unknown;
    if (game.state === 'upgrade') {
      const id = pick(game.pendingUpgrades).id;
      said = { pick: id };
      seeded(() => game.applyUpgrade(id));
    } else if (game.state === 'paused' && roll() < 0.5) {
      said = 'resume';
      game.resume();
    } else if (game.awaitingContinue && roll() < 0.4) {
      said = 'continue';
      game.assistContinue();
    } else if (act % 400 === 200) {
      said = 'reload';
      const saved = JSON.parse(JSON.stringify(game.serializeGameState())) as Record<string, unknown>;
      seeded(() => game.hydrateGameState(saved));
    } else {
      let { keys, x, y } = hands(game, roll);
      if (roll() < 0.1) {
        keys = Math.floor(roll() * 4096);
        x = roll() * 1600;
        y = roll() * 1000;
      }
      const frames = 1 + Math.floor(roll() * 28);
      const rate = pick([60, 60, 60, 60, 120, 240, 30, 10]);
      x = Math.floor(x * 1000) / 1000;
      y = Math.floor(y * 1000) / 1000;
      said = { step: { frames, rate, keys, x, y } };
      const input = { ...NOTHING, mouseX: x, mouseY: y };
      KEYS.forEach((key, i) => (input[key] = (keys & (1 << i)) !== 0));
      seeded(() => {
        for (let i = 0; i < frames; i++) game.update(1 / rate, input);
      });
    }
    const after = snapshot(game);
    game.sfxEvents.length = 0;
    yield [said, after];
  }
}
