import { describe, expect, it } from 'vitest';
import { IN_ATTACK, IN_ATTACK2 } from '../../tf2-game/core/constants';
import { Driver } from '../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { harmonicSounds, type HarmonicSoundEvent } from '../audio/events';
import { readHudState } from '../client/hud-state';
import { compileLevel } from '../compiler';
import { DEV_TUNER, devTunerSource } from '../levels/dev_tuner';
import { attachHarmonicSim, TUNER, WEAPONS } from './index';
import { getPhase } from './phase';

async function load() {
  const level = compileLevel(devTunerSource(), { materials: HARMONIC_MATERIAL_LOOKUP });
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: 'dev_tuner',
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  const phase = getPhase(world)!;
  const d = new Driver(world);
  const sounds: HarmonicSoundEvent[] = [];
  const off = harmonicSounds.on((e) => sounds.push(e));
  d.idle(0.2);
  const ent = (n: string) => world.findByName(n)!;
  const lookAtEnt = (n: string) => {
    const e = ent(n);
    d.look({
      x: e.origin.x + (e.mins.x + e.maxs.x) / 2,
      y: e.origin.y + (e.mins.y + e.maxs.y) / 2,
      z: e.origin.z + (e.mins.z + e.maxs.z) / 2,
    });
  };
  /** Collects the Tuner by walking over it, and waits out the draw. */
  const arm = () => {
    d.walkTo(DEV_TUNER.tunerAt, { radius: 8 });
    d.idle(0.8);
  };
  const teleport = (x: number, y: number, z = 1) => {
    const p = world.player;
    for (const o of [p.origin, p.move.origin]) {
      o.x = x;
      o.y = y;
      o.z = z;
    }
    d.idle(0.1);
  };
  const dispose = () => off();
  return { world, sim, phase, d, sounds, ent, lookAtEnt, arm, teleport, dispose };
}

describe('The Tuner (H2.5)', () => {
  it('is a slot-4 weapon: picked up, equipped, with its view model', async () => {
    const { sim, arm, phase } = await load();
    expect(sim.weapons.state.owned.tuner).toBe(false);
    arm();
    expect(sim.weapons.state.owned.tuner).toBe(true);
    expect(sim.weapons.state.active).toBe('tuner');
    expect(WEAPONS.tuner.slot).toBe(4);
    expect(sim.weapons.viewFrame()?.mdl).toBe('models/harmonic/v_tuner.mdl');
    expect(phase.currentLayer).toBe('past');
  });

  it('shift: flips the aimed door to the other layer, costs charge, opens the way', async () => {
    const { sim, phase, d, ent, lookAtEnt, arm, sounds } = await load();
    arm();
    d.walkTo({ x: 290, y: 192, z: 0 }, { radius: 8 });
    expect(phase.getLayer(ent('door'))).toBe('past');
    // Blocked while it exists in the player's layer.
    d.walkTo({ x: 360, y: 192, z: 0 }, { timeout: 3 });
    expect(d.w.player.origin.x).toBeLessThan(320);
    lookAtEnt('door');
    d.press(IN_ATTACK);
    expect(phase.getLayer(ent('door'))).toBe('present');
    expect(sim.tuner.charge).toBe(TUNER.chargeMax - TUNER.shiftCost);
    expect(sounds.some((e) => e.type === 'sfx' && e.sound === 'tuner.shift')).toBe(true);
    const r = d.walkTo({ x: 370, y: 192, z: 0 }, { radius: 8 });
    expect(r.reached).toBe(true);
  });

  it('shift: refuses without charge, without a target, and during the cooldown', async () => {
    const { sim, phase, d, ent, lookAtEnt, arm } = await load();
    arm();
    d.walkTo({ x: 290, y: 192, z: 0 }, { radius: 8 });
    // No target: aim at the ceiling.
    d.cmd.viewAngles.x = -80;
    d.tick();
    expect(sim.tuner.shift()).toEqual({ ok: false, reason: 'no_target' });
    lookAtEnt('door');
    d.tick();
    sim.tuner.setCharge(TUNER.shiftCost - 1);
    expect(sim.tuner.shift()).toEqual({ ok: false, reason: 'no_charge' });
    expect(phase.getLayer(ent('door'))).toBe('past');
    sim.tuner.setCharge(TUNER.chargeMax);
    expect(sim.tuner.shift().ok).toBe(true);
    expect(sim.tuner.shift()).toEqual({ ok: false, reason: 'cooldown' });
  });

  it('shift: cannot target a wall-occluded object, nor a non-tunable one', async () => {
    const { sim, d, arm, ent } = await load();
    arm();
    // Straight ahead the nearest tunable is the door ...
    d.look({ x: 480, y: 192, z: -8 });
    d.tick();
    expect(sim.tuner.findTarget(2000)?.entity).toBe(ent('door'));
    // ... and the bridge, aimed at past the solid divider, is occluded.
    d.look({ x: 480, y: 100, z: -8 });
    d.tick();
    expect(sim.tuner.findTarget(2000)).toBeNull();
    expect(sim.tuner.shiftEntity(ent('dummy'))).toEqual({ ok: false, reason: 'not_shiftable' });
  });

  it('shift: refuses (and undoes) a shift that would embed the player', async () => {
    const { sim, phase, d, ent, arm, teleport } = await load();
    arm();
    // Open the door, then stand in its frame and try to bring it back.
    expect(sim.tuner.shiftEntity(ent('door')).ok).toBe(true);
    expect(phase.getLayer(ent('door'))).toBe('present');
    teleport(328, 192);
    expect(d.w.playerFits(d.w.player.origin)).toBe(true);
    sim.tuner.setCharge(TUNER.chargeMax);
    const charge = sim.tuner.charge;
    expect(sim.tuner.shiftEntity(ent('door'))).toEqual({ ok: false, reason: 'obstructed' });
    expect(phase.getLayer(ent('door'))).toBe('present');
    expect(sim.tuner.charge).toBe(charge); // a refused shift is free
    expect(d.w.playerFits(d.w.player.origin)).toBe(true);
    // Step out of the frame and it works.
    teleport(300, 192);
    d.run(2);
    expect(sim.tuner.shiftEntity(ent('door')).ok).toBe(true);
    expect(d.w.playerFits(d.w.player.origin)).toBe(true);
  });

  it('listen: reveals the other layer for its duration, costs charge, then cools down', async () => {
    const { sim, phase, d, arm } = await load();
    arm();
    expect(phase.listening).toBe(false);
    d.press(IN_ATTACK2);
    expect(phase.listening).toBe(true);
    expect(sim.tuner.charge).toBeCloseTo(TUNER.chargeMax - TUNER.listenCost, 5);
    expect(sim.tuner.hud().listening).toBe(true);
    expect(sim.tuner.listen()).toEqual({ ok: false, reason: 'already_listening' });
    d.idle(TUNER.listenDuration - 0.5);
    expect(phase.listening).toBe(true);
    d.idle(1);
    expect(phase.listening).toBe(false);
    // Cooldown after it ends.
    expect(sim.tuner.listen()).toEqual({ ok: false, reason: 'listening_cooldown' });
    d.idle(TUNER.listenCooldown + 0.1);
    expect(sim.tuner.listen().ok).toBe(true);
  });

  it('listen: needs charge', async () => {
    const { sim, arm } = await load();
    arm();
    sim.tuner.setCharge(TUNER.listenCost - 1);
    expect(sim.tuner.listen()).toEqual({ ok: false, reason: 'no_charge' });
  });

  it('charge regenerates after a delay, at a fixed rate, and signals when ready', async () => {
    const { sim, d, arm, sounds } = await load();
    arm();
    sim.tuner.setCharge(TUNER.chargeMax);
    expect(sim.tuner.listen().ok).toBe(true);
    sim.tuner.setCharge(10); // below a shift's cost
    const used = d.w.curtime;
    d.idle(TUNER.regenDelay - 0.3);
    expect(sim.tuner.charge).toBe(10);
    d.idle(0.3 + 0.2);
    const t0 = d.w.curtime;
    expect(t0 - used).toBeGreaterThanOrEqual(TUNER.regenDelay);
    const c0 = sim.tuner.charge;
    // Listening is still on (5 s): regen is paused while listening.
    expect(c0).toBe(10);
    d.idle(TUNER.listenDuration);
    const before = sim.tuner.charge;
    d.idle(1);
    expect(sim.tuner.charge - before).toBeGreaterThan(TUNER.regenRate * 0.8);
    expect(sim.tuner.charge - before).toBeLessThan(TUNER.regenRate * 1.2);
    d.idle(TUNER.chargeMax / TUNER.regenRate + 1);
    expect(sim.tuner.charge).toBe(TUNER.chargeMax);
    expect(sounds.some((e) => e.type === 'sfx' && e.sound === 'tuner.charge_ready')).toBe(true);
  });

  it('pull: moves an out-of-layer NPC into the player layer, at a cost', async () => {
    const { sim, phase, ent } = await load();
    const dummy = ent('dummy');
    expect(phase.isInPlayerLayer(dummy)).toBe(false);
    sim.tuner.setCharge(10);
    expect(sim.tuner.pull(dummy)).toEqual({ ok: false, reason: 'no_charge' });
    sim.tuner.setCharge(TUNER.chargeMax);
    const r = sim.tuner.pull(dummy);
    expect(r.ok).toBe(true);
    expect(phase.getLayer(dummy)).toBe('past');
    expect(phase.isInPlayerLayer(dummy)).toBe(true);
    expect(sim.tuner.charge).toBe(TUNER.chargeMax - TUNER.pullCost);
    expect(sim.tuner.pull(dummy)).toEqual({ ok: false, reason: 'same_layer' });
  });

  it('HUD: tuner charge/listening and layer appear once the Tuner is owned', async () => {
    const { sim, world, d, arm } = await load();
    let hud = readHudState({ player: world.player }, sim);
    expect(hud.tuner).toBeUndefined();
    expect(hud.layer).toBe('past');
    arm();
    hud = readHudState({ player: world.player }, sim);
    expect(hud.tuner).toEqual({ charge: TUNER.chargeMax, max: TUNER.chargeMax, listening: false });
    d.press(IN_ATTACK2);
    hud = readHudState({ player: world.player }, sim);
    expect(hud.tuner?.listening).toBe(true);
    expect(hud.tuner?.charge).toBeLessThan(TUNER.chargeMax);
  });

  it('reset (checkpoint reload) restores a full Tuner', async () => {
    const { sim, d, arm } = await load();
    arm();
    d.press(IN_ATTACK2);
    expect(sim.tuner.charge).toBeLessThan(TUNER.chargeMax);
    sim.tuner.reset();
    expect(sim.tuner.charge).toBe(TUNER.chargeMax);
  });

  it('the puzzle room is solvable headlessly: door, bridge crate, hatch', async () => {
    const { d, arm, lookAtEnt, world } = await load();
    arm();
    const walk = (x: number) => d.walkTo({ x, y: 192, z: 0 }, { radius: 8 });
    const shiftAt = (name: string) => {
      d.idle(0.2);
      lookAtEnt(name);
      d.tick();
      d.press(IN_ATTACK);
    };
    const recharge = () => d.idle(TUNER.regenDelay + TUNER.shiftCost / TUNER.regenRate + 1);

    expect(walk(290).reached).toBe(true);
    shiftAt('door');
    expect(walk(380).reached).toBe(true);
    // The bridge is a present-only crate: not walkable until shifted into the past.
    recharge();
    shiftAt('bridge');
    expect(walk(580).reached).toBe(true);
    expect(world.player.dead).toBe(false);
    expect(walk(700).reached).toBe(true);
    recharge();
    shiftAt('hatch');
    expect(walk(DEV_TUNER.goalX + 40).reached).toBe(true);
    expect(world.player.origin.z).toBeGreaterThan(-8);
  });
});
