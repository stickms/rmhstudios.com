/** Records the damage formulas for `tests/data.rs`. Run with `web-rs/crates/source-sim/traces/run.sh data`. */
import {
  maxBuffedHealth,
  medicRegenPerTick,
} from "../../../../lib/tf2-game/data/classes";
import { buildingMaxHealth } from "../../../../lib/tf2-game/data/buildings";
import * as d from "../../../../lib/tf2-game/data/damage";
import { rng, writeFixture } from "./record";

const r = rng(7);
const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
const bits = [
  0,
  1 << 18,
  1 << 21,
  (1 << 21) | (1 << 17),
  1 << 17,
  1 << 10,
  2,
  64,
];
const cases = [];
for (let i = 0; i < 1500; i++) {
  const input = {
    damage: r() * 200,
    distance: r() * 2500,
    damageType: pick(bits),
    weaponId: pick([-1, 16, 22, 65, 79, 23, 24, 91, 74, 76, 85, 18]),
    crit: int(0, 2),
    optimal: r() < 0.3 ? int(100, 2000) : null,
  };
  const radius = r() < 0.1 ? 0 : int(20, 300);
  const size = { x: 48, y: 48, z: pick([62, 82, 55]) };
  const fallSpeed = r() * 2000,
    hp = int(100, 400),
    roll = r(),
    since = r() * 20,
    level = int(1, 3),
    base = int(50, 300);
  cases.push({
    input,
    radius,
    z: size.z,
    fallSpeed,
    hp,
    roll,
    since,
    level,
    base,
    out: [
      d.applyDistanceAndCrit({
        ...input,
        crit: (["none", "mini", "full"] as const)[input.crit]!,
        optimalDistance: input.optimal ?? undefined,
      }),
      d.radiusDamageAt(
        input.damage,
        radius,
        input.distance / 8,
        input.damageType,
      ),
      d.damageForce(size, input.damage, 9),
      d.fallDamage(fallSpeed, hp, roll),
      d.critChanceMultiplier(input.distance / 2),
      d.rapidFireCritStartChance(roll * 5),
      d.simpleSplineRemapValClamped(roll, 0.2, 0.8, -5, 9),
      medicRegenPerTick(since, roll > 0.5),
      maxBuffedHealth(hp),
      buildingMaxHealth(base, level),
    ],
  });
}
writeFixture(process.argv[2]!, cases);
