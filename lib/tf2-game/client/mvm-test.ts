/**
 * The Mann vs. Machine numbers of a HUD test (`MatchOptions.hudTest: 'mvm'`).
 *
 * The game has no Mann vs. Machine rules, so nothing here is played: it is a scripted mission — a
 * countdown, a wave that empties, a tank, the wave-complete card, the next wave — as the state the
 * MvM panels read. Shooting the enemy bot takes a robot off the wave and pays credits, so the counters
 * can be watched moving. It is a function of the clock and the kills it is told about, so it needs no
 * timers and a test can step it.
 */
import type { HudMvm, HudMvmEnemy, HudMvmPhase } from './hud-state';

export const MVM_PHASES: readonly HudMvmPhase[] = ['setup', 'wave', 'tank', 'complete'];

/** How long each part lasts when nobody holds it (seconds). */
export const MVM_PHASE_SECONDS: Readonly<Record<HudMvmPhase, number>> = { setup: 20, wave: 45, tank: 25, complete: 12 };
/** A robot falls on its own this often (seconds), so the bar moves without a shot. */
const ATTRITION_SECONDS = 2.5;
const CREDITS_PER_ROBOT = 25;
const START_CREDITS = 400;
const WAVE_BONUS = 100;
const TANK_CREDITS = 500;

interface WaveDef {
  enemies: readonly HudMvmEnemy[];
}

/** Crash Course-like waves: every icon is one the HUD base ships. */
const WAVES: readonly WaveDef[] = [
  {
    enemies: [
      { icon: 'scout', count: 14, kind: 'normal' },
      { icon: 'soldier', count: 8, kind: 'normal' },
      { icon: 'spy', count: 4, kind: 'support' },
    ],
  },
  {
    enemies: [
      { icon: 'heavy', count: 2, kind: 'miniboss' },
      { icon: 'medic', count: 4, kind: 'normal' },
      { icon: 'pyro', count: 12, kind: 'normal' },
      { icon: 'demo', count: 8, kind: 'normal', crit: true },
      { icon: 'spy', count: 4, kind: 'support' },
    ],
  },
  {
    enemies: [
      { icon: 'soldier', count: 3, kind: 'miniboss', crit: true },
      { icon: 'heavy', count: 10, kind: 'normal' },
      { icon: 'scout', count: 16, kind: 'normal' },
      { icon: 'demo', count: 8, kind: 'normal' },
      { icon: 'pyro', count: 6, kind: 'support' },
      { icon: 'spy', count: 4, kind: 'support' },
    ],
  },
];

const counted = (e: HudMvmEnemy) => e.kind === 'normal' || e.kind === 'miniboss';
const totalOf = (w: WaveDef) => w.enemies.reduce((n, e) => n + (counted(e) ? e.count : 0), 0);

export class MvmTest {
  private wave = 0;
  private phase: HudMvmPhase = 'setup';
  private since: number;
  /** The phase the tester keeps on screen; null plays the mission through. */
  private held: HudMvmPhase | null = null;
  private credits = START_CREDITS;
  private kills = 0;
  /** Kills already counted when the wave began. */
  private killsAtWave = 0;
  private seenKills = 0;

  constructor(now: number) {
    this.since = now;
  }

  get hold(): HudMvmPhase | null {
    return this.held;
  }

  /** Jumps to a phase and stays there (its numbers keep moving), or plays on with null. */
  setHold(phase: HudMvmPhase | null, now: number): void {
    this.held = phase;
    if (phase && phase !== this.phase) this.enter(phase, now);
    else this.since = Math.max(this.since, now - MVM_PHASE_SECONDS[this.phase]);
  }

  private enter(phase: HudMvmPhase, now: number): void {
    if (phase === 'setup' && this.phase === 'complete') this.wave = (this.wave + 1) % WAVES.length;
    if (phase === 'complete' && this.phase !== 'complete') this.credits += WAVE_BONUS;
    if (phase === 'wave' || (phase === 'tank' && this.phase !== 'wave')) this.killsAtWave = this.kills;
    this.phase = phase;
    this.since = now;
  }

  /** Robots gone from the wave: the player's kills and the ones that fell on their own. */
  private fallen(age: number, total: number): number {
    const own = Math.floor(age / ATTRITION_SECONDS) + (this.kills - this.killsAtWave);
    // While a wave is held it starts over instead of running out, so there is always something to see.
    if (this.held === 'wave' || this.held === 'tank') return own % total;
    return Math.min(own, total - (this.phase === 'wave' ? 1 : 0));
  }

  /** The state now; `enemyKills` is how many kills the player has on the scoreboard. */
  update(now: number, enemyKills: number): HudMvm {
    if (enemyKills > this.seenKills) {
      const n = enemyKills - this.seenKills;
      this.kills += n;
      if (this.phase === 'wave' || this.phase === 'tank') this.credits += n * CREDITS_PER_ROBOT;
    }
    this.seenKills = enemyKills;

    let age = Math.max(0, now - this.since);
    if (!this.held && age >= MVM_PHASE_SECONDS[this.phase]) {
      if (this.phase === 'tank') this.credits += TANK_CREDITS;
      this.enter(MVM_PHASES[(MVM_PHASES.indexOf(this.phase) + 1) % MVM_PHASES.length], now);
      age = 0;
    }
    const length = MVM_PHASE_SECONDS[this.phase];
    const loop = this.held ? age % length : age;
    const def = WAVES[this.wave];
    const total = totalOf(def);
    // The tank phase carries on from the wave's end: the last third of the robots, and the tank.
    const waveAge = this.phase === 'tank' ? age + MVM_PHASE_SECONDS.wave : age;
    const between = this.phase === 'setup' || this.phase === 'complete';
    let gone = between ? 0 : this.fallen(waveAge, total);
    const remaining = total - gone;
    // They fall in the order the icons are listed.
    const enemies = def.enemies.map((e) => {
      if (!counted(e)) return { ...e };
      const lost = Math.min(e.count, gone);
      gone -= lost;
      return { ...e, count: e.count - lost };
    });
    return {
      phase: this.phase,
      wave: this.wave + 1,
      waves: WAVES.length,
      enemies,
      remaining,
      total,
      credits: this.credits,
      worldCredits: this.phase === 'wave' || this.phase === 'tank' ? 25 * (1 + (Math.floor(age / 4) % 5)) : 0,
      startsIn: this.phase === 'setup' ? Math.max(0, length - loop) : null,
      bosses: this.phase === 'tank' ? [{ icon: 'tank', health: Math.max(0.02, 1 - loop / length) }] : [],
      summary:
        this.phase === 'complete'
          ? { collected: total * CREDITS_PER_ROBOT - 75, missed: 75, bonus: WAVE_BONUS, age: loop }
          : null,
    };
  }
}
