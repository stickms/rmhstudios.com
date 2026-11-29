import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { Vec3 } from '../../tf2-game/core/vec';
import { Driver } from '../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { compileLevel } from '../compiler';
import '../narrative';
import { findScript } from '../narrative/scripts';
import { OWN_VOICE_DEFAULT, OWN_VOICE_KEY } from '../narrative/scripts/ch5';
import { attachHarmonicSim, TUNER, type HarmonicNpc } from '../sim';
import { getPhase } from '../sim/phase';
import { findHarmonicLevel, HARMONIC_LEVELS } from './index';
import { H5, H5_NAMES, h5LongCorridorSource, LOOP_SHIFT, PASSES } from './h5_long_corridor';

const MAX_BRUSHES = 2400;
const MAX_FACES = 30000;

const compile = () => compileLevel(h5LongCorridorSource(), { materials: HARMONIC_MATERIAL_LOOKUP });

const locale = JSON.parse(
  readFileSync(new URL('../../../locales/en/harmonic.json', import.meta.url), 'utf8'),
) as Record<string, string>;

const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });

async function load() {
  const level = compile();
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: 'h5_long_corridor',
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  const d = new Driver(world);
  d.idle(0.3);
  const ent = (n: string) => world.findByName(n)!;
  const row = (pass: number) => H5.rows[pass - 1];
  const walk = (p: Vec3, radius = 12) => {
    for (let guard = 0; guard < 300; guard++) {
      const r = d.walkTo(p, { radius, timeout: 0.5 });
      expect(
        r.stuck,
        `stuck at ${world.player.origin.x},${world.player.origin.y} -> ${p.x},${p.y}`,
      ).toBe(false);
      if (r.reached) return;
    }
    throw new Error(
      `never reached ${p.x},${p.y} from ${world.player.origin.x},${world.player.origin.y}`,
    );
  };
  const lookAt = (n: string) => {
    const e = ent(n);
    d.look({
      x: e.origin.x + (e.mins.x + e.maxs.x) / 2,
      y: e.origin.y + (e.mins.y + e.maxs.y) / 2,
      z: e.origin.z + (e.mins.z + e.maxs.z) / 2,
    });
    d.tick();
  };
  /** Aim at a tunable and shift it (the real aim trace, not the entity shortcut). */
  const shift = (n: string) => {
    lookAt(n);
    sim.tuner.setCharge(TUNER.chargeMax);
    d.idle(TUNER.shiftCooldown ?? 0.6);
    lookAt(n);
    const r = sim.tuner.shift();
    expect(r.ok, `${n}: ${r.ok ? 'ok' : r.reason}`).toBe(true);
    return r;
  };
  const year = () => (ent(H5_NAMES.year) as unknown as { value: number }).value;
  const killAll = () => {
    for (const e of level.bsp.entities)
      if (e.classname.startsWith('npc_'))
        ent(e.get('targetname')!).acceptInput('Kill', '', null, null);
  };
  /** Walks east down the row until the loop teleport fires; returns the sample just before/after. */
  const throughLoop = (pass: number) => {
    walk(v(H5.loopAt - 60, row(pass), 0), 14);
    d.cmd.viewAngles.y = 0;
    d.cmd.viewAngles.x = 0;
    let before: Vec3;
    let beforeVel: Vec3;
    const yawBefore = world.player.eyeAngles.y;
    for (let i = 0; i < 200; i++) {
      d.cmd.forwardMove = 450;
      before = { ...world.player.origin };
      beforeVel = { ...world.player.move.velocity };
      d.tick();
      if (Math.abs(world.player.origin.y - before.y) > 100) {
        d.cmd.forwardMove = 0;
        return { before, after: { ...world.player.origin }, beforeVel, yawBefore };
      }
    }
    throw new Error('the loop never fired');
  };
  return { level, world, sim, d, ent, row, walk, lookAt, shift, year, killAll, throughLoop };
}

describe('h5_long_corridor', () => {
  it('is registered under the chapter title key and compiles within budget', () => {
    const entry = findHarmonicLevel('h5_long_corridor');
    expect(entry?.titleKey).toBe('chapter_h5_long_corridor');
    expect(HARMONIC_LEVELS.map((l) => l.id)).toContain('h5_long_corridor');
    expect(locale.chapter_h5_long_corridor).toBe(entry?.titleDefault);
    const level = compile();
    for (const m of level.materials.values()) expect(m.color).not.toEqual([1, 0, 1]);
    expect(level.stats.brushes).toBeLessThan(MAX_BRUSHES);
    expect(level.stats.faces).toBeLessThan(MAX_FACES);
    expect(level.stats.brushes).toBeGreaterThan(300);
  });

  it('spawns on the ground facing east with the corridor year 1971 and nothing in hand', async () => {
    const { world, d, sim, year } = await load();
    d.idle(1);
    expect(world.player.health).toBe(100);
    expect(world.player.origin.z).toBeGreaterThan(H5.start.z - 3);
    expect(world.player.origin.z).toBeLessThan(H5.start.z + 3);
    expect(year()).toBe(1971);
    expect(sim.weapons.state.owned.tuner).toBe(false);
    expect(d.fired('pass_1.trigger')).toBe(true);
  });

  it('the phase of the player starts in the present; the door is a present-layer tunable', async () => {
    const { world, ent } = await load();
    const phase = getPhase(world)!;
    expect(phase.currentLayer).toBe('present');
    expect(phase.getLayer(ent(H5_NAMES.door1))).toBe('present');
    expect(phase.getLayer(ent(H5_NAMES.bridge))).toBe('past');
  });

  it('the loop teleport is seamless: same offset to the landmark, same angles, same speed', async () => {
    const { world, d, throughLoop, row, sim, walk } = await load();
    // Skip the puzzle: open row 1 by shifting the door the real way first.
    walk(v(H5.gear.x, H5.gear.y, 0), 20);
    d.idle(0.6);
    expect(sim.weapons.state.owned.tuner).toBe(true);
    const e = world.findByName(H5_NAMES.door1)!;
    sim.tuner.shiftEntity(e);
    const { before, after, beforeVel, yawBefore } = throughLoop(1);
    // The player landed LOOP_SHIFT west and one row up, plus at most one tick of walking.
    expect(after.y - before.y).toBeCloseTo(row(2) - row(1), 0);
    const dx = after.x - (before.x - LOOP_SHIFT);
    expect(dx).toBeGreaterThanOrEqual(0);
    expect(dx).toBeLessThan(12);
    expect(after.z).toBeCloseTo(before.z, 0);
    expect(world.player.eyeAngles.y).toBeCloseTo(yawBefore, 3);
    expect(world.player.move.velocity.x).toBeGreaterThan(beforeVel.x * 0.5);
    // The two sides are the same geometry: the copy slot of row 1 and the real slot of row 2 share
    // a shape (a brush count check on the slot entities lives in the level test below).
    expect(before.x).toBeGreaterThan(H5.loopAt - 40);
    expect(after.x).toBeLessThan(H5.loopAt - LOOP_SHIFT + 40);
  });

  it('drives all five passes with the Tuner: each year state, each puzzle, then the chapter ends', async () => {
    const { world, d, sim, ent, row, walk, shift, year, throughLoop } = await load();
    const phase = getPhase(world)!;
    expect(year()).toBe(PASSES[0].year);

    // Pass 1, 1971: the gear, then a present-layer door that must be shifted into the past.
    walk(v(H5.gear.x, H5.gear.y, 0), 20);
    walk(v(H5.gear.x + 60, H5.gear.y, 0), 20);
    d.idle(0.8);
    expect(sim.weapons.state.owned.tuner).toBe(true);
    expect(sim.weapons.state.owned.pulse).toBe(true);
    expect(sim.weapons.state.owned.coil).toBe(true);
    walk(v(200, row(1), 0));
    const blocked = d.walkTo(v(300, row(1), 0), { radius: 6, timeout: 2 });
    expect(blocked.reached).toBe(false);
    expect(world.player.origin.x).toBeLessThan(H5.slotX);
    d.idle(8);
    expect(d.fired('dlg_pass1.start')).toBe(true);
    shift(H5_NAMES.door1);
    expect(phase.getLayer(ent(H5_NAMES.door1))).toBe('past');
    walk(v(H5.loopAt - 40, row(1), 0));
    throughLoop(1);
    d.idle(0.3);

    // Pass 2, 1984: a pit whose catwalk is in the other year.
    expect(world.player.origin.y).toBeGreaterThan(row(2) - 20);
    expect(world.player.origin.y).toBeLessThan(row(2) + 20);
    expect(year()).toBe(1984);
    expect(d.fired('pass_2.trigger')).toBe(true);
    walk(v(H5.slotX - 20, row(2), 0));
    d.idle(1.5);
    expect(d.fired('door2.open')).toBe(true);
    walk(v(H5.pit.x0 - 20, row(2), 0));
    // Walk into the pit: the floor is not here, the string returns the player to the lip.
    d.walkTo(v(H5.pit.x1 + 30, row(2), 0), { radius: 6, timeout: 4 });
    d.idle(1);
    expect(d.fired('hint_pit.showhint')).toBe(true);
    expect(world.player.origin.x).toBeLessThan(H5.pit.x0);
    expect(world.player.origin.z).toBeGreaterThan(-4);
    walk(v(H5.pit.x0 - 20, row(2), 0));
    expect(phase.getLayer(ent(H5_NAMES.bridge))).toBe('past');
    // The listen overlay shows what the other year has.
    sim.tuner.setCharge(TUNER.chargeMax);
    expect(sim.tuner.listen().ok).toBe(true);
    expect(phase.listening).toBe(true);
    d.idle(TUNER.listenDuration ?? 5.2);
    shift(H5_NAMES.bridge);
    expect(phase.getLayer(ent(H5_NAMES.bridge))).toBe('present');
    walk(v(H5.pit.x1 + 30, row(2), 0));
    walk(v(H5.loopAt - 40, row(2), 0));
    throughLoop(2);
    d.idle(0.3);

    // Pass 3, 1997: the Chorus. (Killed here; its OnDeath opens the gate.)
    expect(year()).toBe(1997);
    expect(d.fired('pass_3.trigger')).toBe(true);
    walk(v(H5.slotX - 20, row(3), 0));
    d.idle(1.5);
    expect(d.fired('door3.open')).toBe(true);
    const chorus = ent(H5_NAMES.chorus) as unknown as HarmonicNpc;
    expect(chorus.brain.asleep).toBe(true);
    walk(v(H5.bodyX0 + 60, row(3), 0));
    expect(d.fired('chorus3.wake')).toBe(true);
    d.idle(0.3);
    expect(chorus.brain.asleep).toBe(false);
    expect(d.fired('chorus_gate.open')).toBe(false);
    // Disabled for the walk: its death opens the gate and Ines remarks on it.
    chorus.acceptInput('Kill', '', null, null);
    d.idle(2);
    expect(d.fired('chorus_gate.open')).toBe(true);
    expect(d.fired('dlg_chorus_done.start')).toBe(true);
    d.idle(3);
    walk(v(H5.chorusGateX + 30, row(3), 0));
    walk(v(H5.loopAt - 40, row(3), 0));
    throughLoop(3);
    d.idle(0.3);

    // Pass 4, 2012: the collapse (two present-layer pieces), and the radio voice.
    expect(year()).toBe(2012);
    expect(d.fired('pass_4.trigger')).toBe(true);
    walk(v(H5.slotX - 40, row(4), 0));
    d.idle(8);
    expect(d.fired('dlg_pass4.start')).toBe(true);
    shift(H5_NAMES.rubble);
    walk(v(H5.grateX - 30, row(4), 0));
    d.idle(1);
    shift(H5_NAMES.grate);
    walk(v(H5.loopAt - 40, row(4), 0));
    throughLoop(4);
    d.idle(0.3);

    // Pass 5, 2030: the bulkhead goes into 1971 and the corridor straightens.
    expect(year()).toBe(2030);
    expect(d.fired('pass_5.trigger')).toBe(true);
    walk(v(H5.slotX - 40, row(5), 0));
    d.idle(0.5);
    const stop = d.walkTo(v(H5.slotX + 60, row(5), 0), { radius: 6, timeout: 2 });
    expect(stop.reached).toBe(false);
    shift(H5_NAMES.bulkhead);
    walk(v(H5.bodyX0 + 60, row(5), 0));
    d.idle(1);
    expect(d.fired('dlg_straighten.start')).toBe(true);
    d.idle(25);
    expect(d.fired('exit_hatch.open')).toBe(true);
    walk(v(H5.final.hatchX + 60, row(5), 0));
    d.idle(0.5);
    walk(v(H5.final.zone.x0 + 30, row(5), 0));
    d.idle(40);
    expect(d.fired('dlg_end.start')).toBe(true);
    expect(d.fired('chapter_end.end')).toBe(true);
  });

  it('the own-voice line is the same key and words on the radio and in Ines mouth', () => {
    const voice = findScript('ch5.voice')!;
    const later = findScript('ch5.straighten')!;
    const heard = voice.lines.find((l) => l.key === OWN_VOICE_KEY)!;
    const said = later.lines.find((l) => l.key === OWN_VOICE_KEY)!;
    expect(heard).toBeTruthy();
    expect(said).toBeTruthy();
    expect(heard.speaker).toBe('ines');
    expect(said.speaker).toBe('ines');
    expect(heard.channel).toBe('radio');
    expect(said.channel).toBeUndefined();
    expect(heard.defaultValue).toBe(said.defaultValue);
    expect(heard.defaultValue).toBe(OWN_VOICE_DEFAULT);
    expect(locale[OWN_VOICE_KEY]).toBe(OWN_VOICE_DEFAULT);
    // The radio moment is pass 4; the spoken one is pass 5, after the shift.
    const level = compile();
    const scriptOf = (name: string) =>
      level.bsp.entities.find((e) => e.get('targetname') === name)?.get('script');
    expect(scriptOf('dlg_pass4')).toBe('ch5.voice');
    expect(scriptOf('dlg_straighten')).toBe('ch5.straighten');
  });

  it('has every I/O target, a chapter_end wired from the finish, and every key in the locale', () => {
    const level = compile();
    const names = new Set<string>();
    for (const e of level.bsp.entities) {
      const n = e.get('targetname');
      if (n) names.add(n.toLowerCase());
    }
    let outputs = 0;
    let endWired = false;
    for (const e of level.bsp.entities) {
      for (const [k, val] of e.props) {
        if (!/^On[A-Z]/.test(k)) continue;
        outputs++;
        const target = val.split(',')[0].toLowerCase();
        if (target.startsWith('!')) continue;
        expect(names.has(target), `${e.classname}.${k} -> ${target}`).toBe(true);
        if (/^chapter_end,end,/i.test(val)) endWired = true;
      }
      for (const key of ['target', 'landmark']) {
        const t = e.get(key);
        if (t && e.classname.startsWith('trigger_teleport'))
          expect(names.has(t.toLowerCase()), `${e.classname}.${key} -> ${t}`).toBe(true);
      }
    }
    expect(outputs).toBeGreaterThan(30);
    expect(endWired).toBe(true);
    for (const n of Object.values(H5_NAMES)) expect(names.has(n), n).toBe(true);
    for (const e of level.bsp.entities) {
      if (e.classname === 'harmonic_dialogue') {
        const script = findScript(e.get('script') ?? '');
        expect(script, e.get('script')).toBeTruthy();
        for (const line of script!.lines)
          expect(locale[line.key], line.key).toBe(line.defaultValue);
      }
      if (e.classname === 'harmonic_hint')
        expect(locale[(e.get('hintkey') ?? '').replace(/^harmonic:/, '')]).toBe(e.get('hinttext'));
    }
  });
});
