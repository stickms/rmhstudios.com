/**
 * Records a predicting client for `tests/client_traces.rs`: a world without authority whose player is put back from the
 * host's records now and then, and runs the same commands as the host in between.
 */
import { BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import type { NetRecord } from '../../../../lib/tf2-game/sim/net-schema';
import { csBrushes, csEntities, setupCs } from '../../../../lib/csgo-game/__fixtures__/cs-world';
import { NET_CS_PLAYER, NET_CS_WEAPON } from '../../../../lib/csgo-game/net-schema';
import { restoreCsPlayerFromRecords, type CsPlayer } from '../../../../lib/csgo-game/player';
import type { CsWeapon } from '../../../../lib/csgo-game/weapons';
import { CsWorld } from '../../../../lib/csgo-game/world';
import { hashNumbers, hashString, rng, writeFixture } from './record';

setupCs();
const num = (v: unknown): number => (typeof v === 'string' ? hashString(v) : v === undefined ? 0 : Number(v));
const NAMES = [
  'ak47',
  'm4a1',
  'awp',
  'glock',
  'hkp2000',
  'nova',
  'mac10',
  'mp9',
  'hegrenade',
  'flashbang',
  'molotov',
  'knife',
  'c4',
];
const BUTTONS = [1, 2, 4, 2048, 8192, 1 << 17];

function run(seed: number) {
  const r = rng(seed * 31 + 7);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const chance = (p: number) => r() < p;
  const worlds = [true, false].map((isServer) => {
    const w = new CsWorld({
      collision: new BoxWorld(csBrushes()),
      entities: csEntities(),
      settings: { freezeTime: 0, roundTime: 5 },
      options: { seed, isServer, lagCompensation: isServer },
    });
    const p = w.addPlayer('p') as CsPlayer;
    p.requestTeam(2 + (seed % 2));
    p.requestClass(1);
    for (let i = 0; i < 4; i++) w.step();
    return { w, p };
  });
  const [host, client] = worlds as [(typeof worlds)[0], (typeof worlds)[0]];
  const hashes: number[] = [];
  const held = { buttons: 0, fwd: 0, yaw: 0, pitch: 0 };
  for (let t = 0; t < 1200; t++) {
    if (t % 25 === 0) {
      if (chance(0.7)) {
        const w = host.p.giveNamedWeapon(`weapon_${pick(NAMES)}`);
        if (w) host.p.switchToSlot(w.slot);
      }
      if (chance(0.3)) host.p.velocity.z = 300;
      const rec: Record<string, unknown> = {};
      host.p.writeNet(rec as NetRecord);
      const weapons = (host.p.weapons as (CsWeapon | null)[]).flatMap((w, slot) => {
        if (!w) return [];
        const record: Record<string, unknown> = {};
        for (const f of NET_CS_WEAPON.fields) record[f.name] = f.kind === 'bool' ? false : 0;
        w.writeNet(record as NetRecord);
        return [{ slot, record: record as NetRecord }];
      });
      restoreCsPlayerFromRecords(client.p, rec as NetRecord, weapons);
      client.w.tickCount = host.w.tickCount;
      client.w.curtime = host.w.curtime;
    }
    if (chance(0.08)) {
      held.buttons = 0;
      for (const bit of BUTTONS) if (chance(0.2)) held.buttons |= bit;
      if (chance(0.5)) held.buttons |= 1;
      held.fwd = pick([-450, 0, 450]);
      held.yaw = int(-180, 180);
      held.pitch = int(-60, 60);
    }
    const seedOf = int(0, 1 << 30);
    const select = chance(0.03) ? int(1, 5) : 0;
    let h = 0x811c9dc5;
    for (const { w, p } of worlds) {
      w.queueCommand(p.id, {
        commandNumber: t,
        tickCount: w.tickCount + 1,
        viewAngles: { x: held.pitch, y: held.yaw, z: 0 },
        forwardMove: held.fwd,
        sideMove: 0,
        upMove: 0,
        buttons: held.buttons,
        weaponSelect: select,
        randomSeed: seedOf,
      });
      w.step();
      const rec: Record<string, unknown> = {};
      p.writeNet(rec as NetRecord);
      const out = NET_CS_PLAYER.fields.map((f) => num(rec[f.name]));
      for (const x of p.weapons as (CsWeapon | null)[]) {
        if (!x) continue;
        const record: Record<string, unknown> = {};
        x.writeNet(record as NetRecord);
        out.push(...NET_CS_WEAPON.fields.map((f) => num(record[f.name])));
        out.push(...((x as unknown as { lastShotDirs?: Float64Array }).lastShotDirs ?? []));
      }
      out.push(w.drainEvents().length);
      h = hashNumbers(out, h);
    }
    if (t % 5 === 4) hashes.push(h);
  }
  return { seed, hashes };
}

const runs = Array.from({ length: Number(process.env.RUNS ?? 10) }, (_, i) => run(i + 1));
writeFixture(process.argv[2]!, { runs });
