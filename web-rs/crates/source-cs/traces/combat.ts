/**
 * Records what stands alone (weapon data, armour, falloff, accuracy, recoil, walls, stamina, money, buying, flashes) for
 * `tests/combat_traces.rs`: both sides draw the same arguments, and a hash is kept for every thousand answers.
 */
import * as combat from '../../../../lib/csgo-game/combat';
import * as economy from '../../../../lib/csgo-game/economy';
import * as movement from '../../../../lib/csgo-game/movement';
import { UniformRandomStream } from '../../../../lib/tf2-game/core/random';
import { flashAmount } from '../../../../lib/csgo-game/weapons';
import { isBehind } from '../../../../lib/csgo-game/weapons/knife';
import { shotDirection } from '../../../../lib/csgo-game/weapons/bullets';
import {
  buildCsWeaponTable,
  setCsWeaponData,
  type CsItemsDocument,
  type CsWeaponInfo,
} from '../../../../lib/csgo-game/data/weapon-data';
import { WEAPON_DATA_FIXTURE } from '../../../../lib/csgo-game/data/__fixtures__/weapon-data.fixture';
import { hashNumbers, hashString, rng, writeFixture } from './record';

const BLOCKS = Number(process.env.BLOCKS ?? 60);
/** `BLOCKS` hashes of a thousand answers each. */
function blocks(seed: number, answer: (r: () => number) => number[]): number[] {
  const r = rng(seed);
  return Array.from({ length: BLOCKS }, () => {
    let h = 0x811c9dc5;
    for (let i = 0; i < 1000; i++) h = hashNumbers(answer(r), h);
    return h;
  });
}
const int = (r: () => number, lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
const float = (r: () => number, lo: number, hi: number) => lo + r() * (hi - lo);
const pick = <T>(r: () => number, a: readonly T[]): T => a[int(r, 0, a.length - 1)]!;

const infoHash = (w: CsWeaponInfo): number =>
  hashNumbers([
    ...[w.name, w.short, w.category, w.viewModel, w.worldModel, w.shotSound, w.grenade ?? ''].map(hashString),
    w.defindex,
    w.slot,
    w.price,
    w.killAward,
    w.team,
    w.damage,
    w.range,
    w.rangeModifier,
    w.bullets,
    w.penetration,
    w.armorRatio,
    w.cycleTime,
    w.cycleTimeAlt,
    +w.fullAuto,
    w.clipSize,
    w.reserveMax,
    w.maxSpeed,
    w.maxSpeedAlt,
    w.spread,
    w.spreadAlt,
    ...[w.inaccuracy, w.inaccuracyAlt].flatMap((i) => [i.stand, i.crouch, i.move, i.jump, i.land, i.ladder, i.fire]),
    w.recoveryStand,
    w.recoveryCrouch,
    ...[w.recoil, w.recoilAlt].flatMap((x) => [x.angle, x.angleVariance, x.magnitude, x.magnitudeVariance]),
    w.recoil.seed,
    w.zoomLevels,
    ...w.zoomFov,
    ...w.zoomTime,
    w.flinchLarge,
    w.flinchSmall,
    w.tracerFrequency,
    w.reloadTime,
    +w.reloadsSingly,
    w.deployTime,
    +w.hasSilencer,
    ...[false, true].flatMap((z) => [
      ...combat.buildRecoilTable(w.recoil.seed, z && w.zoomLevels > 0 ? w.recoilAlt : w.recoil),
    ]),
  ]);
const tableHash = (doc: CsItemsDocument): number => {
  const t = buildCsWeaponTable(doc);
  return hashNumbers([
    ...[...t.weapons.values()].map(infoHash),
    ...[...t.byDefindex].sort((a, b) => a[0] - b[0]).flatMap(([k, w]) => [k, hashString(w.name)]),
    ...[...t.gear.values()]
      .sort((a, b) => (a.name < b.name ? -1 : 1))
      .flatMap((g) => [hashString(g.name), g.price, g.team]),
  ]);
};

/** Documents as the pipeline might write them: blocks, numbers, gaps, old scripts, odd names. */
const r = rng(99);
const ATTRS = [
  'in game price',
  'kill award',
  'damage',
  'range',
  'range modifier',
  'bullets',
  'penetration',
  'armor ratio',
  'cycletime',
  'cycletime alt',
  'is full auto',
  'primary clip size',
  'primary reserve ammo max',
  'max player speed',
  'max player speed alt',
  'spread',
  'spread alt',
  'inaccuracy stand',
  'inaccuracy crouch alt',
  'inaccuracy move',
  'inaccuracy fire alt',
  'recovery time stand',
  'recovery time crouch',
  'recoil angle',
  'recoil angle variance',
  'recoil magnitude alt',
  'recoil seed',
  'zoom levels',
  'zoom fov 1',
  'zoom time 2',
  'flinch velocity modifier large',
  'tracer frequency',
  'reload time',
  'deploy time',
  'has silencer',
];
const value = () =>
  pick(r, [
    String(int(r, 0, 300)),
    `${int(r, 0, 90)}.${int(r, 0, 99)}`,
    int(r, -3, 300),
    { value: String(int(r, 0, 9)) },
    { value: int(r, 0, 9) },
    'x',
    '12abc',
    ' 7',
    '',
    '.5e1',
    null,
  ]);
const documents = Array.from({ length: 40 }, () => {
  const items: Record<string, unknown> = {};
  const scripts: Record<string, unknown> = {};
  for (let i = int(r, 1, 8); i > 0; i--) {
    const name =
      pick(r, ['weapon_', 'weapon_', 'Weapon_', 'item_']) +
      pick(r, [
        'ak47',
        'nova',
        'taser',
        'c4',
        'decoy',
        'newgun',
        'kevlar',
        'defuser',
        'assaultsuit',
        'tagrenade',
        'xm1014',
      ]);
    items[name] =
      pick(r, [0, 1, 1, 1, 1]) === 0
        ? pick(r, [null, 5, 'x', {}, []])
        : {
            defindex: int(r, 1, 12),
            item_gear_slot: pick(r, ['rifle', 'Melee', 'secondary', 'grenade', 'heavy', 'c4', undefined]),
            used_by_classes: pick(r, [
              undefined,
              { terrorists: '1' },
              { 'counter-terrorists': 1 },
              { terrorists: '1', 'counter-terrorists': '0' },
              { terrorists: 1, 'counter-terrorists': 1 },
            ]),
            visuals: pick(r, [
              undefined,
              {
                weapon_type: pick(r, ['Knife', 'Rifle', 'SniperRifle', 'Grenade', 'Taser', 'odd']),
                sound_single_shot: 'S.One',
              },
            ]),
            model_player: pick(r, [undefined, 'v.mdl']),
            model_world: pick(r, [undefined, 'w.mdl']),
            attributes: pick(r, [
              undefined,
              Object.fromEntries(ATTRS.filter(() => r() < 0.5).map((a) => [a, value()])),
            ]),
          };
    if (r() < 0.4)
      scripts[name.toLowerCase()] = {
        damage: value(),
        clip_size: value(),
        weaponprice: value(),
        weaponarmorratio: value(),
        maxplayerspeed: value(),
      };
  }
  const text = JSON.stringify(r() < 0.8 ? { v: 1, items, scripts } : { v: 1, items });
  return [text, tableHash(JSON.parse(text))] as const;
});

const table = setCsWeaponData(WEAPON_DATA_FIXTURE);
const infos = [...table.weapons.values()];
const NAMES = [
  ...infos.map((w) => w.short),
  ...infos.map((w) => w.name),
  'vest',
  'Kevlar',
  'vesthelm',
  'assaultsuit',
  'defuser',
  'defusekit',
  'm4a4',
  'usp',
  'p2000',
  'incendiary',
  ' smoke ',
  'flash',
  'HE',
  'nonsense',
  'item_kevlar',
  'item_defuser',
  '',
];
const MATERIALS = [
  'wood/crate',
  'Glass/WINDOW',
  'metal/door',
  'concrete/wall',
  'plaster/wall',
  'dirt/ground',
  '',
  'metal/grate',
  'cs_dust/sand_brick',
  'vent',
  'unknown',
  'nature/rock',
  'props/carpet',
];
const HITGROUPS = [0, 1, 2, 3, 4, 5, 6, 7, 10];

const out = {
  weapons: tableHash(WEAPON_DATA_FIXTURE),
  documents,
  math: blocks(1, (r) => [
    Math.exp(float(r, -40, 40)),
    Math.exp(float(r, -1, 1)),
    Math.exp(-float(r, 0, 800)),
    Math.pow(float(r, 0, 1.2), float(r, 0, 20)),
    Math.pow(float(r, 0, 100), float(r, -5, 5)),
    Math.atan2(float(r, -1, 1) * 2 ** int(r, -70, 70), float(r, -1, 1) * 2 ** int(r, -70, 70)),
    Math.atan2(float(r, -3000, 3000), float(r, -3000, 3000)),
  ]),
  armor: blocks(2, (r) => {
    const o = combat.applyArmor(
      float(r, 0, 400),
      pick(r, HITGROUPS),
      pick(r, [0, int(r, 0, 100), 100]),
      r() < 0.5,
      float(r, 0.2, 2.5),
      { health: 0, armor: 0 },
    );
    const w = pick(r, infos);
    return [
      o.health,
      o.armor,
      combat.hitGroupMultiplier(pick(r, HITGROUPS)),
      combat.rangeDamage(w.damage, w.rangeModifier, float(r, 0, 8192)),
    ];
  }),
  accuracy: blocks(3, (r) => {
    const w = pick(r, infos);
    const zoomed = r() < 0.4;
    const s = {
      onGround: r() < 0.8,
      ducked: r() < 0.3,
      speed: float(r, 0, 350),
      weaponSpeed: pick(r, [0, w.maxSpeed, w.maxSpeedAlt]),
      zoomed,
      penalty: float(r, 0, 60),
    };
    const inaccuracy = combat.csInaccuracy(w, s);
    const pellets = int(r, 1, 9);
    const offsets = new Float64Array(32);
    combat.csShotOffsets(new UniformRandomStream(int(r, 0, 1 << 30)), inaccuracy, w.spread, pellets, offsets);
    const d = shotDirection({ x: float(r, -89, 89), y: float(r, -180, 180), z: 0 }, offsets, 0, { x: 0, y: 0, z: 0 });
    return [
      inaccuracy,
      combat.recoverPenalty(s.penalty, w, s.ducked, pick(r, [0.015, 0.1])),
      ...offsets,
      d.x,
      d.y,
      d.z,
    ];
  }),
  recoil: blocks(4, (r) => {
    const w = pick(r, infos);
    const punch = { x: float(r, -20, 5), y: float(r, -10, 10), vx: float(r, -60, 5), vy: float(r, -30, 30) };
    if (r() < 0.2) punch.vx = punch.vy = 0;
    combat.kickAimPunch(punch, combat.recoilTableFor(w, r() < 0.5), float(r, -1, 200));
    const out: number[] = [];
    for (let i = 0; i < 4; i++) {
      combat.decayAimPunch(punch, 0.015);
      out.push(punch.x, punch.y, punch.vx, punch.vy);
    }
    return out;
  }),
  walls: blocks(5, (r) => {
    const m = pick(r, MATERIALS);
    const power = pick(r, [0, 0.5, 1, 2, 2.5]);
    const depth = combat.penetrationDepth(power, m);
    return [
      combat.materialPenetration(m),
      depth,
      combat.maxPenetrations(power),
      combat.damageAfterPenetration(float(r, 0, 120), float(r, 0, 80), depth),
    ];
  }),
  movement: blocks(6, (r) => {
    const s = float(r, 0, 100);
    return [
      movement.staminaScale(s),
      movement.staminaAfterJump(s),
      movement.staminaAfterLand(s, float(r, -100, 1200)),
      movement.staminaRecover(s, 0.015),
      movement.csMaxSpeed(float(r, 0, 400), r() < 0.5, float(r, -0.2, 1.2), s),
      movement.csFallDamage(float(r, 0, 1500)),
    ];
  }),
  money: blocks(7, (r) => {
    const team = pick(r, [2, 3]);
    const reason = pick(r, [1, 7, 8, 9, 10, 12, 0]);
    const streak = int(r, -1, 9);
    const alive = r() < 0.5;
    const planted = r() < 0.5;
    const carried = pick(r, ['', ...infos.map((w) => w.name)]);
    const full = pick(r, ['', ...infos.map((w) => w.short)]);
    const ctx = {
      alive: r() < 0.9,
      team,
      money: int(r, 0, 6000),
      inBuyZone: r() < 0.9,
      buyTime: r() < 0.9,
      free: r() < 0.1,
      armor: pick(r, [0, 50, 100]),
      helmet: r() < 0.5,
      defuser: r() < 0.5,
      slotWeapon: () => carried,
      canCarryGrenade: (kind: string) => kind !== full,
    };
    const b = economy.checkBuy(pick(r, NAMES), ctx);
    const bought = b.ok
      ? [
          1,
          b.price,
          hashString(b.item.kind),
          hashString(b.item.kind === 'weapon' ? b.item.info.name : ''),
          b.item.kind === 'armor' ? +b.item.helmet : 0,
        ]
      : [0, hashString(b.reason)];
    return [
      economy.lossBonus(streak),
      economy.winReward(reason),
      economy.lossReward(team, streak, reason, alive, planted),
      economy.killReward(int(r, -1, 60)),
      ...bought,
    ];
  }),
  looks: blocks(8, (r) => {
    const at = () => ({ x: float(r, -900, 900), y: float(r, -900, 900), z: float(r, 0, 200) });
    const v = at();
    const len = Math.hypot(v.x, v.y, v.z);
    const f = { x: v.x / len, y: v.y / len, z: v.z / len };
    return [flashAmount(at(), f, at()), +isBehind(at(), at(), float(r, -180, 180))];
  }),
};
writeFixture(process.argv[2]!, out);
