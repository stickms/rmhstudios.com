import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { vec3, type Vec3 } from '../../tf2-game/core/vec';
import { Driver } from '../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { compileLevel } from '../compiler';
import '../narrative';
import { getFlags } from '../narrative';
import { findScript } from '../narrative/scripts';
import {
  attachHarmonicSim,
  type HarmonicNpc,
  type MeridianTuned,
  type MeridianVoss,
  type UnstrungNpc,
} from '../sim';
import { getPhase } from '../sim/phase';
import { findHarmonicLevel, HARMONIC_LEVELS } from './index';
import { H6, H6_ENEMIES, h6DriveRoomSource } from './h6_drive_room';

const MAX_BRUSHES = 1500;
const MAX_FACES = 24000;

const compile = () => compileLevel(h6DriveRoomSource(), { materials: HARMONIC_MATERIAL_LOOKUP });

async function load(sanaHelped?: boolean) {
  const level = compile();
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: 'h6_drive_room',
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  world.player.buddha = true;
  if (sanaHelped !== undefined) getFlags(world).set('sanaHelped', sanaHelped);
  const d = new Driver(world);
  return { level, world, sim, d };
}

const locale = JSON.parse(
  readFileSync(new URL('../../../locales/en/harmonic.json', import.meta.url), 'utf8'),
) as Record<string, string>;

const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });
const named = <T>(world: SpWorld, n: string) => world.findByName(n) as unknown as T;

function makeWalker(world: SpWorld, d: Driver) {
  return (p: Vec3, radius = 14) => {
    for (let guard = 0; guard < 400; guard++) {
      const r = d.walkTo(p, { radius, timeout: 0.5 });
      expect(
        r.stuck,
        `stuck walking to ${p.x},${p.y} at ${world.player.origin.x},${world.player.origin.y},${world.player.origin.z}`,
      ).toBe(false);
      if (r.reached) return;
    }
    throw new Error(
      `never reached ${p.x},${p.y} at ${world.player.origin.x},${world.player.origin.y}`,
    );
  };
}

/** Everything but Voss and the drifters is killed (a scripted walk-through with the enemies disabled). */
function disarm(world: SpWorld) {
  for (const e of H6_ENEMIES) {
    if (e.name === 'voss') continue;
    named<HarmonicNpc>(world, e.name).acceptInput('Kill', '', null, null);
  }
}

describe('h6_drive_room', () => {
  it('is registered under the chapter title key and compiles within budget', () => {
    const entry = findHarmonicLevel('h6_drive_room');
    expect(entry?.titleKey).toBe('chapter_h6_drive_room');
    expect(HARMONIC_LEVELS.map((l) => l.id)).toContain('h6_drive_room');
    expect(locale.chapter_h6_drive_room).toBe(entry?.titleDefault);
    expect(entry?.titleDefault).toBe('Drive Room');
    const level = compile();
    for (const m of level.materials.values()) expect(m.color).not.toEqual([1, 0, 1]);
    expect(level.stats.faces).toBeLessThan(MAX_FACES);
    expect(level.stats.faces).toBeGreaterThan(500);
    expect(level.stats.brushes).toBeLessThan(MAX_BRUSHES);
  });

  it('spawns the player on the ground, with the roster present and asleep', async () => {
    const { world, d } = await load();
    d.idle(1);
    expect(world.player.health).toBe(100);
    expect(world.player.origin.z).toBeGreaterThan(H6.start.z - 3);
    expect(world.player.origin.z).toBeLessThan(H6.start.z + 3);
    for (const e of H6_ENEMIES) {
      const n = named<HarmonicNpc>(world, e.name);
      expect(n, e.name).toBeTruthy();
      expect(n.brain.asleep, e.name).toBe(true);
    }
    const level = compile();
    const classes = level.bsp.entities.map((x) => x.classname);
    expect(classes.filter((c) => c === 'npc_meridian_tuned')).toHaveLength(3);
    expect(classes.filter((c) => c === 'npc_meridian_voss')).toHaveLength(1);
  });

  it('wakes the bay at its door, and the tuned trooper pulls a drifter across, once, then stops after LampOff', async () => {
    const { world, d } = await load();
    d.idle(0.3);
    const phase = getPhase(world)!;
    const tuned = named<MeridianTuned>(world, 'tuned_a1');
    const drifters = ['drifter_a1', 'drifter_a2'].map((n) => named<UnstrungNpc>(world, n));
    for (const dr of drifters) dr.nextFlipAt = Infinity;
    world.teleportEntity(world.player, v(440, 0, 0), null, null);
    d.idle(0.3);
    d.walkTo(v(470, 0, 0), { radius: 10, timeout: 2 });
    d.idle(0.3);
    expect(d.fired('trooper_a1.wake')).toBe(true);
    d.idle(15, () => tuned.pulled > 0);
    expect(tuned.pulled).toBeGreaterThan(0);
    expect(drifters.some((dr) => phase.isInPlayerLayer(dr))).toBe(true);
    d.idle(1);
    expect(d.fired('lamp_dialogue.start')).toBe(true);
    tuned.acceptInput('LampOff', '', null, null);
    const n = tuned.pulled;
    for (const dr of drifters) phase.setEntityLayer(dr, 'past');
    d.idle(20);
    expect(tuned.pulled).toBe(n);
  });

  it('plays Sana’s scene for both sanaHelped values and turns every lamp off', async () => {
    for (const helped of [true, false]) {
      const { world, d } = await load(helped);
      d.idle(0.3);
      world.findByName('sana_relay')!.acceptInput('Trigger', '', null, null);
      d.idle(40, () => d.fired('sana_done.trigger'));
      expect(d.fired('sana.enable')).toBe(true);
      expect(d.fired('flag_sana.test')).toBe(true);
      expect(d.fired('sana_helped_dialogue.start'), `helped=${helped}`).toBe(helped);
      expect(d.fired('sana_alone_dialogue.start'), `helped=${helped}`).toBe(!helped);
      expect(d.fired('lamps_off.trigger')).toBe(true);
      for (const n of ['tuned_a1', 'tuned_b1', 'tuned_b2'])
        expect(named<MeridianTuned>(world, n).lit, n).toBe(false);
    }
  });

  it('brings Sana in by the lamp pulls or the fallback timer, and the breach opens the east door', async () => {
    const { world, d } = await load(true);
    disarm(world);
    d.idle(0.3);
    world.findByName('breach_start')!.acceptInput('Trigger', '', null, null);
    d.idle(2);
    expect(d.fired('breach_door.open')).toBe(true);
    d.idle(60, () => d.fired('sana_relay.trigger'));
    expect(d.fired('sana_relay.trigger')).toBe(true);
    // Voss's men are inside the room: the door gap lets them through.
    expect(H6.breachDoor.max.x).toBeGreaterThan(H6.room.x1);
  });

  async function playToSurrender(helped: boolean) {
    const ctx = await load(helped);
    const { world, d } = ctx;
    d.idle(0.3);
    disarm(world);
    const walk = makeWalker(world, d);
    for (const p of H6.path) walk(p);
    d.idle(0.5);
    expect(d.fired('lind1_dialogue.start')).toBe(true);
    // Lind's two scenes, then the breach.
    d.idle(120, () => d.fired('breach_start.trigger'));
    expect(d.fired('lind1_dialogue.start')).toBe(true);
    expect(d.fired('lind2_dialogue.start')).toBe(true);
    expect(d.fired('breach_start.trigger')).toBe(true);
    // Voss is untouchable until the scene: ordinary damage cannot end him.
    const voss = named<MeridianVoss>(world, 'voss');
    d.idle(120, () => d.fired('lamps_off.trigger'));
    expect(d.fired('lamps_off.trigger')).toBe(true);
    expect(voss.dead).toBe(false);
    expect(voss.surrendered).toBe(false);
    voss.acceptInput('Kill', '', world.player, null);
    d.idle(60, () => d.fired('choice_relay.trigger'));
    expect(voss.surrendered).toBe(true);
    expect(d.fired('surrender_dialogue.start')).toBe(true);
    expect(d.fired('choice_relay.trigger')).toBe(true);
    expect(d.fired('choice_hint.showhint')).toBe(true);
    return { ...ctx, voss, walk };
  }

  it('spare path: walking to the console with Voss alive sets vossSpared and ends the chapter', async () => {
    for (const helped of [true, false]) {
      const { world, d, voss, walk } = await playToSurrender(helped);
      getFlags(world).set('vossSpared', false);
      walk(v(H6.consoleStand.x, H6.consoleStand.y, 0), 24);
      d.idle(60, () => d.fired('chapter_end.end'));
      expect(getFlags(world).get('vossSpared')).toBe(true);
      expect(voss.dead).toBe(false);
      expect(d.fired('spared_dialogue.start')).toBe(true);
      expect(d.fired('killed_dialogue.start')).toBe(false);
      expect(d.fired('lind_back.enable')).toBe(true);
      expect(d.fired('end_dialogue.start')).toBe(true);
      expect(d.fired('chapter_end.end')).toBe(true);
    }
  });

  it('kill path: shooting him after he surrenders sets vossSpared 0 and still ends the chapter', async () => {
    const { world, d, voss, sim, walk } = await playToSurrender(true);
    getFlags(world).set('vossSpared', true);
    sim.combat.applyDamage(voss, {
      amount: 3,
      type: 'bullet',
      attacker: world.player,
      position: voss.origin,
      direction: vec3(1, 0, 0),
    });
    d.idle(0.5);
    expect(voss.dead).toBe(true);
    expect(d.fired('killed_relay.trigger')).toBe(true);
    expect(getFlags(world).get('vossSpared')).toBe(false);
    d.idle(8);
    expect(d.fired('killed_dialogue.start')).toBe(true);
    walk(v(H6.consoleStand.x, H6.consoleStand.y, 0), 24);
    d.idle(60, () => d.fired('chapter_end.end'));
    expect(d.fired('spared_dialogue.start')).toBe(false);
    expect(getFlags(world).get('vossSpared')).toBe(false);
    expect(d.fired('chapter_end.end')).toBe(true);
  });

  it('has every I/O target, a chapter_end wired from the finish, and every dialogue key in the locale', () => {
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
    }
    expect(outputs).toBeGreaterThan(50);
    expect(endWired).toBe(true);
    expect(names.has('chapter_end')).toBe(true);
    for (const e of level.bsp.entities) {
      if (e.classname === 'harmonic_dialogue') {
        const script = findScript(e.get('script') ?? '');
        expect(script, e.get('script')).toBeTruthy();
        for (const line of script!.lines)
          expect(locale[line.key], line.key).toBe(line.defaultValue);
      }
      if (e.classname === 'harmonic_hint')
        expect(locale[e.get('hintkey') ?? ''], e.get('hintkey')).toBe(e.get('hinttext'));
    }
  });
});
