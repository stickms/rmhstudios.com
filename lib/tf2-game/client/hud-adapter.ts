/**
 * Adapters from the game's state to the HUD snapshot (`hud-state.ts`).
 *
 * TF2 has two inputs:
 *   - **Entity records** (`HudSource`): the newest snapshot as the client holds
 *     it — the local player's owner-view record and weapons, the rules, and every
 *     networked entity (control points, timers, flags, the train watcher, the
 *     objective resource, buildings, other players). `hudSourceFromSnapshot`
 *     builds one from `client/net/snapshot-client.ts`; tests build them by hand.
 *   - **Events** (`HudEventLog`): deaths, damage, chat, HUD text, round results
 *     — the parts of the HUD that are a history rather than a state (kill feed,
 *     damage numbers, freeze cam, chat lines, hit/kill sound cues, dominations).
 *
 * `buildHudState(source, log, opts)` puts the two together once per HUD frame.
 * Half-Life 2 and Portal feed `HudEventLog` their captions and fill `hl2` /
 * `portal` themselves (`adaptHl2Suit`, `adaptPortalGun`; their worlds are not
 * networked).
 *
 * Environment-agnostic: no DOM, no React.
 */

import type { Vec3 } from '../core/vec';
import { CLASS_NAMES, TF_CLASS_ENGINEER, TF_CLASS_SPY, TF_TEAM_BLUE, TF_TEAM_RED } from '../core/constants';
import { CLASS_DATA, TF_AMMO, type AmmoType } from '../data/classes';
import { MINIGUN, SNIPER_RIFLE, STICKYBOMB, STOCK_WEAPONS } from '../data/weapons';
import { TF_COND, CRIT_BOOST_CONDS, INVULN_CONDS } from '../sim/conditions';
import { LIFE_ALIVE } from '../sim/entity';
import { OBS_MODE_IN_EYE } from '../sim/movement-types';
import {
  GR_STATE_GAME_OVER,
  GR_STATE_PREGAME,
  GR_STATE_PREROUND,
  GR_STATE_RND_RUNNING,
  GR_STATE_STALEMATE,
  GR_STATE_STARTGAME,
  GR_STATE_TEAM_WIN,
} from '../sim/rules';
import { isPlayerType, type NetRecord } from '../sim/net-schema';
import { implementingScript, isOwnClassScript, weaponScript } from '../sim/items/scripts';
import { hookInt } from '../sim/items/attributes';
import { decodeItems } from '../sim/items/loadout';
import { catalogItem } from '../sim/items/registry';
import { weaponSpecFor } from '../sim/loadout';
import { adaptItemMeters, shieldEquipped, weaponAttribute, wornItems } from './item-meters';
import {
  TF_DEATH_ASSISTER_DOMINATION,
  TF_DEATH_ASSISTER_REVENGE,
  TF_DEATH_DOMINATION,
  TF_DEATH_REVENGE,
  type SimEvent,
} from '../sim/events';
import type { ChatMessage } from '../net/events';
import { SCORE_STATS } from '../net/protocol';
import { CALLER_SECONDS, numberOrigin } from './project';
import { killIconName, killInfoToken } from './kill-icons';
import {
  emptyAmmo,
  emptyBuilding,
  emptyConditions,
  emptyEngineer,
  emptyHudState,
  emptyMatch,
  emptyMeters,
  maxBuffedHealth,
  type HudAmmo,
  type HudBuilding,
  type HudCaption,
  type HudCenterMessage,
  type HudChatLine,
  type HudConditions,
  type HudControlPoint,
  type HudDamageNumber,
  type HudEngineer,
  type HudFreezeCam,
  type HudGame,
  type HudKillEntry,
  type HudKillParty,
  type HudNotification,
  type HudLocalPlayer,
  type HudLoadoutAnswer,
  type HudMatch,
  type HudMeters,
  type HudMode,
  type HudPayload,
  type HudDisguise,
  type HudSapper,
  type HudRoundState,
  type HudScoreRow,
  type HudState,
  type HudTimer,
  type HudWeaponSlot,
  type HudAccountDelta,
  type HudHurt,
} from './hud-state';
import { clamp01 } from '@/lib/core/math';

// ─── The source ────────────────────────────────────────────────────────────

/** One networked entity as the HUD sees it: its id, net type name and fields. */
export interface HudEntity {
  id: number;
  /** NetSchema.type: 'player', 'control_point', 'round_timer', 'flag', 'train_watcher', 'sentrygun'… */
  type: string;
  record: NetRecord;
}

export interface HudScoreSource {
  score: number;
  kills: number;
  deaths: number;
  assists: number;
  pingMs: number;
  dominating?: number;
  stats?: readonly number[];
}

export interface HudSource {
  /** Server time (seconds) the records represent — tick × TICK_INTERVAL, interpolated. */
  curtime: number;
  localEntity: number;
  localPlayer: NetRecord | null;
  localWeapons: ReadonlyArray<{
    slot: number;
    record: NetRecord;
  }>;
  rules: NetRecord | null;
  entities: ReadonlyArray<HudEntity>;
  names: ReadonlyMap<
    number,
    {
      name: string;
      bot: boolean;
    }
  >;
  scores: ReadonlyMap<number, HudScoreSource>;
  map?: string;
  /** The server's name. */
  server?: string;
  /** Server time the map's time limit runs out, 0 without one. */
  mapEndsAt?: number;
  /** The camera, for what the HUD points at. */
  view?: { origin: Vec3; yaw: number };
}

/** Degrees clockwise from straight ahead to `x, y` (`CTFArrowPanel::GetAngleRotation`), in steps of three. */
export function bearingTo(view: { origin: Vec3; yaw: number }, x: number, y: number): number {
  const at = (Math.atan2(y - view.origin.y, x - view.origin.x) * 180) / Math.PI;
  const turn = (((view.yaw - at) % 360) + 540) % 360;
  return Math.round((turn - 180) / 3) * 3;
}

/** The parts of `SnapshotClient` this module reads (kept structural so tests need no decoder). */
export interface SnapshotLike {
  localEntity: number;
  rules(): NetRecord | null;
  localPlayer(): NetRecord | null;
  localWeapons(): Array<{
    slot: number;
    record: NetRecord;
  }>;
  forEachEntity(
    fn: (
      state: {
        key: number;
        schema: {
          type: string;
        };
      },
      record: NetRecord,
    ) => void,
  ): void;
  readonly roster: ReadonlyMap<
    number,
    {
      name: string;
      bot: boolean;
    }
  >;
  readonly scores: ReadonlyMap<number, HudScoreSource>;
  readonly mapEndsAt?: number;
  hello?: {
    map: string;
    name?: string;
  } | null;
}

/** A `HudSource` over the snapshot client's newest frame. */
export function hudSourceFromSnapshot(client: SnapshotLike, curtime: number): HudSource {
  const entities: HudEntity[] = [];
  client.forEachEntity((state, record) =>
    entities.push({
      id: state.key,
      type: state.schema.type,
      record,
    }),
  );
  return {
    curtime,
    localEntity: client.localEntity,
    localPlayer: client.localPlayer(),
    localWeapons: client.localWeapons(),
    rules: client.rules(),
    entities,
    names: client.roster,
    scores: client.scores,
    map: client.hello?.map,
    server: client.hello?.name,
    mapEndsAt: client.mapEndsAt,
  };
}

// ─── Small record readers ──────────────────────────────────────────────────

const num = (r: NetRecord | null | undefined, k: string, d = 0): number => {
  const v = r?.[k];
  return typeof v === 'number' && Number.isFinite(v) ? v : typeof v === 'boolean' ? (v ? 1 : 0) : d;
};
const bool = (r: NetRecord | null | undefined, k: string): boolean => {
  const v = r?.[k];
  return v === true || (typeof v === 'number' && v !== 0);
};
const str = (r: NetRecord | null | undefined, k: string): string => {
  const v = r?.[k];
  return typeof v === 'string' ? v : '';
};

/** Reads TF_COND bit `cond` from a player record's cond0…cond4 words. */
export function recordHasCond(r: NetRecord, cond: number): boolean {
  const word = num(r, `cond${cond >>> 5}`) >>> 0;
  return (word & (1 << (cond & 31))) !== 0;
}

const anyCond = (r: NetRecord, conds: readonly number[]): boolean => conds.some((c) => recordHasCond(r, c));

// Mirrors of constants owned by modules the HUD does not otherwise need (checked by hud-adapter.test.ts).
/** sim/buildings/teleporter.ts TELEPORTER_STATE_READY. */
export const TELEPORTER_STATE_READY = 2;
const TELEPORTER_STATE_RECHARGING = 6;
/** sim/weapons/constants.ts AC_STATE_* (minigun). */
export const AC_STATE_IDLE = 0;
export const AC_STATE_STARTFIRING = 1;
export const AC_STATE_SPINNING = 3;
/** sim/entities/flag.ts TF_FLAGINFO_*. */
export const TF_FLAGINFO_HOME = 0;
export const TF_FLAGINFO_STOLEN = 1;
export const TF_FLAGINFO_DROPPED = 2;
/** sim/weapons/medigun.ts: aux1 bit 0 is chargeRelease. */
const MEDIGUN_RELEASE_BIT = 1;

const MINI_CRIT_CONDS: readonly number[] = [TF_COND.OFFENSEBUFF, TF_COND.ENERGY_BUFF, TF_COND.MINICRITBOOSTED_ON_KILL];

// ─── Local player ──────────────────────────────────────────────────────────

export function adaptConditions(r: NetRecord, health: number, maxHealth: number): HudConditions {
  const c = emptyConditions();
  const has = (cond: number) => recordHasCond(r, cond);
  c.burning = has(TF_COND.BURNING) || has(TF_COND.BURNING_PYRO);
  c.bleeding = has(TF_COND.BLEEDING);
  c.ubered = anyCond(r, INVULN_CONDS);
  c.critBoosted = anyCond(r, CRIT_BOOST_CONDS);
  c.miniCritBoosted = anyCond(r, MINI_CRIT_CONDS);
  c.cloaked = has(TF_COND.STEALTHED) || has(TF_COND.STEALTHED_BLINK);
  c.disguised = has(TF_COND.DISGUISED);
  c.disguising = has(TF_COND.DISGUISING);
  c.disguiseTeam = c.disguised ? num(r, 'disguiseTeam') : 0;
  c.disguiseClass = c.disguised ? num(r, 'disguiseClass') : 0;
  c.zoomed = has(TF_COND.ZOOMED);
  c.taunting = has(TF_COND.TAUNTING);
  c.jarated = has(TF_COND.URINE);
  c.milked = has(TF_COND.MAD_MILK);
  c.markedForDeath = has(TF_COND.MARKEDFORDEATH) || has(TF_COND.MARKEDFORDEATH_SILENT);
  c.overhealed = health > maxHealth || has(TF_COND.HEALTH_OVERHEALED);
  c.stunned = has(TF_COND.STUNNED);
  c.active = HUD_CONDS.filter(has);
  return c;
}

/** The conditions a panel or an overlay of the HUD shows by number (`HudConditions.active`). */
const HUD_CONDS: readonly number[] = [
  TF_COND.PHASE,
  TF_COND.OFFENSEBUFF,
  TF_COND.SHIELD_CHARGE,
  TF_COND.STUNNED,
  TF_COND.BURNING,
  TF_COND.URINE,
  TF_COND.BLEEDING,
  TF_COND.DEFENSEBUFF,
  TF_COND.MAD_MILK,
  TF_COND.REGENONDAMAGEBUFF,
  TF_COND.MARKEDFORDEATH,
  TF_COND.MARKEDFORDEATH_SILENT,
  TF_COND.MEDIGUN_UBER_BULLET_RESIST,
  TF_COND.MEDIGUN_UBER_BLAST_RESIST,
  TF_COND.MEDIGUN_UBER_FIRE_RESIST,
  TF_COND.MEDIGUN_SMALL_BULLET_RESIST,
  TF_COND.MEDIGUN_SMALL_BLAST_RESIST,
  TF_COND.MEDIGUN_SMALL_FIRE_RESIST,
  64, // TF_COND_STEALTHED_USER_BUFF
  TF_COND.PARACHUTE_ACTIVE,
  TF_COND.GAS,
];

const specOf = (defindex: number, cls: number) => (CLASS_NAMES[cls] ? weaponSpecFor(defindex, cls) : null);
/** A weapon's script, the stock one's or an unlock's own. */
const scriptOf = (defindex: number, cls: number) => {
  const spec = specOf(defindex, cls);
  return spec ? weaponScript(spec.classname) : undefined;
};

/** An item's name, from the item schema when it is installed, else the stock table. */
const itemName = (defindex: number): string => catalogItem(defindex)?.n ?? STOCK_WEAPONS[defindex]?.displayName ?? '';

/**
 * `CDisguiseStatus`: the disguise target's name (the Spy's own without one), the health the disguise shows
 * (kept by the disguise kit) and the weapon it carries, the target's primary or the class's stock one.
 */
function adaptDisguise(src: HudSource, r: NetRecord): HudDisguise {
  const cls = num(r, 'disguiseClass');
  const targetId = num(r, 'disguiseTarget');
  const target = targetId > 0 ? src.entities.find((e) => e.id === targetId && isPlayerType(e.type))?.record : undefined;
  const kit = src.localWeapons.find((w) => scriptOf(num(w.record, 'defindex', -1), num(r, 'cls'))?.scriptName === 'tf_weapon_pda_spy');
  const maxHealth = CLASS_DATA[cls]?.maxHealth ?? 125;
  const worn = target && num(target, 'cls') === cls ? decodeItems(str(target, 'items')).weapons : [];
  const primary = worn.find((w) => w.slot === 'primary' && !w.worn)?.item ?? CLASS_DATA[cls]?.defaultLoadout?.primary;
  return {
    name: src.names.get(targetId)?.name || src.names.get(src.localEntity)?.name || '',
    health: Math.max(0, Math.round(num(kit?.record, 'aux2') || maxHealth)),
    maxHealth,
    weaponName: primary === undefined ? '' : itemName(primary),
  };
}

/** The weapon records by slot, with their item names. */
export function adaptWeaponSlots(
  weapons: ReadonlyArray<{
    slot: number;
    record: NetRecord;
  }>,
  activeSlot: number,
): HudWeaponSlot[] {
  const out: HudWeaponSlot[] = [];
  for (const w of weapons) {
    const defindex = num(w.record, 'defindex', -1);
    const slot = num(w.record, 'slot', w.slot);
    out.push({
      slot,
      defindex,
      name: itemName(defindex),
      active: slot === activeSlot,
    });
  }
  out.sort((a, b) => a.slot - b.slot);
  return out;
}

/** The ammo panel for the active weapon (CTFHudWeaponAmmo::OnThink). */
export function adaptAmmo(player: NetRecord, weapon: NetRecord | null, cls: number): HudAmmo {
  const a = emptyAmmo();
  if (!weapon) return a;
  const script = scriptOf(num(weapon, 'defindex', -1), cls);
  // CTFHudWeaponAmmo::ShouldDraw: nothing for a weapon without primary ammo, one that spends metal or
  // ÜberCharge, or an energy weapon (its charge is a meter of its own).
  if (!script || !script.primaryAmmo || script.primaryAmmo === 'metal') return a;
  if (ENERGY_WEAPONS.has(script.scriptName)) return a;
  const spec = specOf(num(weapon, 'defindex', -1), cls);
  if (weaponAttribute(spec, 'ubercharge_ammo', 0) > 0) return a;
  const ammoType: AmmoType = script.primaryAmmo;
  a.reserve = num(player, `ammo${TF_AMMO[ammoType]}`);
  a.maxReserve = maxAmmoOf(player, weapon, cls, ammoType);
  a.reloading = bool(weapon, 'inReload');
  const maxClip = spec?.stats?.maxClip ?? script.clipSize;
  if (maxClip > 0) {
    a.kind = 'clip';
    a.clip = Math.max(0, num(weapon, 'clip'));
    a.maxClip = maxClip;
  } else {
    a.kind = 'reserve-only';
  }
  return a;
}

/** Energy_* weapons (CTFWeaponBase::IsEnergyWeapon). */
const ENERGY_WEAPONS: ReadonlySet<string> = new Set([
  'tf_weapon_raygun',
  'tf_weapon_drg_pomson',
  'tf_weapon_particle_cannon',
]);

/** CTFPlayer::GetMaxAmmo, with what the active weapon and the worn items add (`mult_maxammo_*`). */
function maxAmmoOf(player: NetRecord, weapon: NetRecord, cls: number, type: AmmoType): number {
  const attr = `mult_maxammo_${type}`;
  let max = CLASS_DATA[cls]?.maxAmmo[type] ?? 0;
  max = weaponAttribute(specOf(num(weapon, 'defindex', -1), cls), attr, max);
  for (const w of wornItems(player, cls)) max = w.apply(attr, max);
  return hookInt(max);
}

/** Meters from the loadout's weapons and the player record (CHudMedicChargeMeter, CHudItemEffectMeter…). */
export function adaptMeters(
  player: NetRecord,
  weapons: ReadonlyArray<{
    slot: number;
    record: NetRecord;
  }>,
  cls: number,
  curtime: number,
  activeSlot: number,
): HudMeters {
  const m = emptyMeters();
  for (const w of weapons) {
    const rec = w.record;
    const script = scriptOf(num(rec, 'defindex', -1), cls);
    if (!script) continue;
    const active = num(rec, 'slot', w.slot) === activeSlot;
    const spec = specOf(num(rec, 'defindex', -1), cls);
    // An unlock that refines a stock weapon (the Kritzkrieg, the Scottish Resistance) reads as that weapon.
    const scriptName: string | undefined = isOwnClassScript(script.scriptName) ? script.scriptName : implementingScript(script.scriptName);
    switch (scriptName) {
      case 'tf_weapon_medigun':
        m.uber = clamp01(num(rec, 'aux0'));
        m.uberDeployed = (num(rec, 'aux1') & MEDIGUN_RELEASE_BIT) !== 0;
        m.healTarget = num(rec, 'aux2', -1);
        m.medigunType = weaponAttribute(spec, 'set_charge_type', 0);
        break;
      case 'tf_weapon_sniperrifle':
        m.sniperCharge = clamp01(num(rec, 'aux0') / SNIPER_RIFLE.maxDamage);
        break;
      case 'tf_weapon_pipebomblauncher': {
        const begin = num(rec, 'aux0');
        m.stickyCount = Math.max(0, Math.round(num(rec, 'aux1')));
        m.stickyMax = STICKYBOMB.maxActive + weaponAttribute(spec, 'add_max_pipebombs', 0);
        const maxCharge = weaponAttribute(spec, 'stickybomb_charge_rate', STICKYBOMB.maxChargeTime);
        m.stickyCharge = active && begin > 0 && maxCharge > 0 ? clamp01((curtime - begin) / maxCharge) : 0;
        if (active) m.chargeUp = m.stickyCharge;
        break;
      }
      case 'tf_weapon_cannon': {
        // CTFGrenadeLauncher::GetChargeBeginTime: the fuse, a full bar that runs down once lit.
        const det = num(rec, 'aux0');
        const fuse = weaponAttribute(spec, 'grenade_launcher_mortar_mode', 0);
        if (active && fuse > 0) m.chargeUp = det > 0 ? clamp01((det - curtime) / fuse) : 1;
        break;
      }
      case 'tf_weapon_minigun': {
        const state = num(rec, 'aux0');
        if (state === AC_STATE_IDLE) m.minigunSpin = 0;
        else if (state === AC_STATE_STARTFIRING) {
          const since = curtime - num(rec, 'aux2');
          m.minigunSpin = clamp01(since / MINIGUN.spinUpTime);
        } else m.minigunSpin = 1;
        break;
      }
      case 'tf_weapon_invis':
        m.cloak = clamp01(num(player, 'cloak') / 100);
        break;
      default:
        break;
    }
  }
  adaptItemMeters(player, weapons, cls, curtime, m.items);
  m.shieldEquipped = shieldEquipped(player, cls);
  return m;
}

/** The engineer's building panel from the buildings he owns (CHudBuildingStatusContainer_Engineer). */
export function adaptEngineer(player: NetRecord, entities: ReadonlyArray<HudEntity>, localId: number): HudEngineer {
  const e = emptyEngineer();
  e.metal = num(player, `ammo${TF_AMMO.metal}`);
  e.maxMetal = CLASS_DATA[TF_CLASS_ENGINEER]?.maxAmmo.metal ?? 200;
  for (const ent of entities) {
    const r = ent.record;
    // A blueprint is not a building yet; one being carried is.
    if (num(r, 'owner', -1) !== localId || (bool(r, 'placing') && !bool(r, 'carried'))) continue;
    let b: HudBuilding | null = null;
    if (ent.type === 'sentrygun') b = e.sentry;
    else if (ent.type === 'dispenser') b = e.dispenser;
    else if (ent.type === 'teleporter') b = num(r, 'objectMode') === 1 ? e.exit : e.entrance;
    if (!b) continue;
    b.exists = true;
    b.level = num(r, 'level', 1);
    b.health = Math.max(0, Math.ceil(num(r, 'health')));
    b.maxHealth = num(r, 'maxHealth');
    b.building = bool(r, 'building');
    b.buildProgress = b.building ? clamp01(num(r, 'buildProgress')) : 1;
    b.upgradeMetal = num(r, 'upgradeMetal');
    b.upgradeMetalRequired = num(r, 'upgradeMetalRequired', 200);
    b.sapped = bool(r, 'sapped');
    b.disabled = bool(r, 'disabled');
    b.carried = bool(r, 'carried');
    b.kills = num(r, 'kills');
    b.assists = num(r, 'assists');
    b.timesUsed = num(r, 'timesUsed');
    b.recharging = ent.type === 'teleporter' && num(r, 'teleState') === TELEPORTER_STATE_RECHARGING;
    if (ent.type === 'sentrygun') {
      b.shells = num(r, 'shells');
      b.maxShells = num(r, 'maxShells');
      b.rockets = num(r, 'rockets');
      b.maxRockets = num(r, 'maxRockets');
    } else if (ent.type === 'dispenser') {
      b.metal = num(r, 'metal');
    } else {
      b.charge = clamp01(num(r, 'charge'));
      b.ready = num(r, 'teleState') === TELEPORTER_STATE_READY;
      b.linked = num(r, 'matchId', -1) >= 0;
    }
  }
  return e;
}

/** What the Spy's last sapper is on (CHudBuildingStatusContainer_Spy). */
export function adaptSapper(entities: ReadonlyArray<HudEntity>, localId: number): HudSapper | null {
  for (const ent of entities) {
    if (ent.type !== 'sapper' || num(ent.record, 'owner', -1) !== localId) continue;
    const on = entities.find((e) => e.id === num(ent.record, 'target', -1));
    if (!on) continue;
    return {
      kind:
        on.type === 'sentrygun'
          ? 'sentry'
          : on.type === 'dispenser'
            ? 'dispenser'
            : num(on.record, 'objectMode') === 1
              ? 'exit'
              : 'entrance',
      level: num(on.record, 'level', 1),
      health: Math.max(0, num(on.record, 'health')),
      maxHealth: num(on.record, 'maxHealth', 1),
      own: clamp01(num(ent.record, 'health') / Math.max(1, num(ent.record, 'maxHealth', 1))),
    };
  }
  return null;
}

export function adaptLocalPlayer(src: HudSource): HudLocalPlayer | null {
  const r = src.localPlayer;
  if (!r || src.localEntity < 0) return null;
  const cls = num(r, 'cls');
  const health = Math.max(0, Math.round(num(r, 'health')));
  const maxHealth = Math.max(1, num(r, 'maxHealth', CLASS_DATA[cls]?.maxHealth ?? 125));
  const alive = num(r, 'lifeState', -1) === LIFE_ALIVE;
  const activeSlot = num(r, 'activeSlot', -1);
  const slots = adaptWeaponSlots(src.localWeapons, activeSlot);
  for (const s of slots) {
    const w = src.localWeapons.find((x) => num(x.record, 'slot', x.slot) === s.slot);
    const a = w && adaptAmmo(r, w.record, num(r, 'cls'));
    if (a && a.kind !== 'none' && a.reserve <= 0 && !(a.kind === 'clip' && a.clip > 0)) s.empty = true;
  }
  const activeRec = src.localWeapons.find((w) => num(w.record, 'slot', w.slot) === activeSlot)?.record ?? null;
  const respawnAt = num(r, 'respawnAt');
  const conditions = adaptConditions(r, health, maxHealth);
  if (conditions.disguised) conditions.disguise = adaptDisguise(src, r);
  let spectating = null;
  const obsTarget = num(r, 'observerTarget', -1);
  if (!alive && obsTarget > 0 && obsTarget !== src.localEntity) {
    const t = src.entities.find((e) => e.id === obsTarget && isPlayerType(e.type));
    if (t) {
      spectating = {
        id: obsTarget,
        name: src.names.get(obsTarget)?.name ?? '',
        team: num(t.record, 'team'),
        cls: num(t.record, 'cls'),
        health: Math.max(0, Math.round(num(t.record, 'health'))),
        maxHealth: num(t.record, 'maxHealth', 1),
        inEye: num(r, 'observerMode') === OBS_MODE_IN_EYE,
      };
    }
  }
  return {
    id: src.localEntity,
    name: src.names.get(src.localEntity)?.name ?? '',
    team: num(r, 'team'),
    cls,
    alive,
    health: alive ? health : 0,
    maxHealth,
    maxBuffedHealth: maxBuffedHealth(maxHealth),
    ammo: adaptAmmo(r, activeRec, cls),
    activeSlot,
    activeWeapon: slots.find((s) => s.active) ?? null,
    slots,
    meters: adaptMeters(r, src.localWeapons, cls, src.curtime, activeSlot),
    conditions,
    engineer: cls === TF_CLASS_ENGINEER ? adaptEngineer(r, src.entities, src.localEntity) : null,
    sapper: cls === TF_CLASS_SPY ? adaptSapper(src.entities, src.localEntity) : null,
    capArea: num(r, 'capArea', -1),
    desiredCls: num(r, 'desiredClass') || num(r, 'cls'),
    respawnIn: !alive && respawnAt > 0 ? Math.max(0, respawnAt - src.curtime) : null,
    spectating,
    items: typeof r.items === 'string' ? r.items : '',
    loadoutPending: r.loadoutPending === true,
    inSpawnRoom: r.inSpawnRoom === true,
  };
}

// ─── Match ─────────────────────────────────────────────────────────────────

export function roundStateOf(state: number): HudRoundState {
  switch (state) {
    case GR_STATE_PREGAME:
    case GR_STATE_STARTGAME:
      return 'pregame';
    case GR_STATE_PREROUND:
      return 'preround';
    case GR_STATE_RND_RUNNING:
      return 'running';
    case GR_STATE_TEAM_WIN:
      return 'team_win';
    case GR_STATE_STALEMATE:
      return 'stalemate';
    case GR_STATE_GAME_OVER:
      return 'game_over';
    default:
      return 'other';
  }
}

const MODES: readonly HudMode[] = ['ctf', 'cp', 'cp_ad', 'koth', 'pl', 'arena'];
const asMode = (s: string): HudMode => {
  const m = s.toLowerCase();
  if ((MODES as readonly string[]).includes(m)) return m as HudMode;
  if (m.startsWith('payload') || m === 'escort') return 'pl';
  return '';
};

/** Seconds left on a team_round_timer record (DT_TeamRoundTimer: paused ? timeRemaining : endTime − curtime). */
export function timerRemaining(r: NetRecord, curtime: number): number {
  return Math.max(0, bool(r, 'paused') ? num(r, 'timeRemaining') : num(r, 'endTime') - curtime);
}

/** The picture of the flag its carrier's HUD shows: the enemy's, or his own team's where flags are his to deliver. */
function carriedIcon(flag: NetRecord, localTeam: number): string {
  const own = OWN_FLAG_TYPES.has(num(flag, 'flagType'));
  const blue = own === (localTeam === TF_TEAM_BLUE);
  return `${str(flag, 'hudIcon') || '../hud/objectives_flagpanel_carried'}_${blue ? 'blue' : 'red'}`;
}
/** TF_FLAGTYPE_ATTACK_DEFEND, TERRITORY_CONTROL, INVADE and RESOURCE_CONTROL. */
const OWN_FLAG_TYPES: ReadonlySet<number> = new Set([1, 2, 3, 4]);

/** `roundStart`: everyone's score when the round began, for the win panel's points of this round. */
export function adaptMatch(src: HudSource, roundStart?: ReadonlyMap<number, number>): HudMatch {
  const m = emptyMatch();
  const rules = src.rules;
  m.map = src.map ?? '';
  m.server = src.server;
  m.mapTimeLeft = src.mapEndsAt ? Math.max(0, src.mapEndsAt - src.curtime) : null;
  m.roundState = rules ? roundStateOf(num(rules, 'state')) : 'pregame';
  m.redScore = num(rules, 'redScore');
  m.blueScore = num(rules, 'blueScore');
  const t = src.curtime;

  let objective: NetRecord | null = null;
  const timers = new Map<number, NetRecord>();
  const points: HudControlPoint[] = [];
  const watchers: NetRecord[] = [];
  const players = new Map<number, NetRecord>();
  for (const e of src.entities) {
    switch (e.type) {
      case 'objective_resource':
        objective = e.record;
        break;
      case 'round_timer':
        timers.set(e.id, e.record);
        break;
      case 'control_point': {
        const r = e.record;
        if (r.visible === false) break;
        const capping = num(r, 'cappingTeam');
        const unlock = num(r, 'unlockTime', -1);
        const track = num(r, 'trackDistance', -1);
        points.push({
          index: num(r, 'pointIndex'),
          name: str(r, 'printName'),
          owner: num(r, 'ownerTeam'),
          cappingTeam: capping,
          progress: capping ? clamp01(1 - num(r, 'capPercent', 1)) : 0,
          cappers: capping === TF_TEAM_RED ? num(r, 'numRed') : capping === TF_TEAM_BLUE ? num(r, 'numBlue') : 0,
          requiredCappers:
            capping === TF_TEAM_RED
              ? num(r, 'requiredRed', 1)
              : capping === TF_TEAM_BLUE
                ? num(r, 'requiredBlue', 1)
                : 1,
          locked: bool(r, 'locked'),
          blocked: bool(r, 'blocked'),
          unlocksIn: unlock > 0 && unlock > t ? unlock - t : null,
          trackPosition: track >= 0 ? clamp01(track) : null,
          icon: str(r, 'icon'),
          overlay: str(r, 'overlay'),
          canCapRed: bool(r, 'canCapRed'),
          canCapBlue: bool(r, 'canCapBlue'),
          inMiniRound: r.inMiniRound !== false,
          mayCapRed: r.mayCapRed !== false,
          mayCapBlue: r.mayCapBlue !== false,
          group: num(r, 'group'),
        });
        break;
      }
      case 'flag': {
        const r = e.record;
        if (bool(r, 'disabled')) break;
        const status = num(r, 'status');
        const carrier = num(r, 'carrier', -1);
        const reset = num(r, 'resetTime');
        m.flags.push({
          team: num(r, 'team'),
          status: status === TF_FLAGINFO_STOLEN ? 'stolen' : status === TF_FLAGINFO_DROPPED ? 'dropped' : 'home',
          carrierName: carrier > 0 ? (src.names.get(carrier)?.name ?? '') : '',
          carriedByLocal: status === TF_FLAGINFO_STOLEN && carrier === src.localEntity,
          carrierId: status === TF_FLAGINFO_STOLEN ? carrier : -1,
          icon: carriedIcon(r, num(src.localPlayer, 'team')),
          returnsIn: status === TF_FLAGINFO_DROPPED && reset > t ? reset - t : null,
          ...(src.view ? { bearing: bearingTo(src.view, num(r, 'ox'), num(r, 'oy')) } : {}),
        });
        break;
      }
      case 'train_watcher':
        if (!bool(e.record, 'disabled')) watchers.push(e.record);
        break;
      case 'player':
        players.set(e.id, e.record);
        break;
      default:
        // Another game's player schema (CS:GO's cs_player).
        if (isPlayerType(e.type)) players.set(e.id, e.record);
        break;
    }
  }
  points.sort((a, b) => a.index - b.index);
  m.flags.sort((a, b) => a.team - b.team);

  const mode = asMode(str(objective, 'gameType') || str(rules, 'mode'));
  m.mode = mode;
  m.redFlagCaps = num(objective, 'redFlagCaps');
  m.blueFlagCaps = num(objective, 'blueFlagCaps');
  // 0: the map keeps the teams' scores instead (`tf_flag_caps_per_round 0`).
  m.flagCapLimit = num(objective, 'flagCapLimit', 3);
  m.winLimit = num(rules, 'winLimit');
  m.waiting = num(rules, 'state') === GR_STATE_STARTGAME;
  m.capLayout = str(objective, 'capLayout');
  m.playingMiniRounds = bool(objective, 'playingMiniRounds');
  m.goals = {
    red: str(objective, 'redGoal'),
    blue: str(objective, 'blueGoal'),
    redRole: num(objective, 'redRole'),
    blueRole: num(objective, 'blueRole'),
  };
  const side = num(src.localPlayer, 'team') === TF_TEAM_BLUE ? 'blue' : 'red';
  if (src.view && bool(objective, `${side}Zone`))
    m.captureBearing = bearingTo(src.view, num(objective, `${side}ZoneX`), num(objective, `${side}ZoneY`));
  const capAt = num(objective, 'arenaCapEnableAt');
  if (mode === 'arena' && capAt > t) m.arenaCapIn = capAt - t;

  // The HUD's main timer: the objective resource's timerInHud, else any shown, active timer.
  const hudTimerId = num(objective, 'timerInHud', -1);
  let timer = hudTimerId >= 0 ? (timers.get(hudTimerId) ?? null) : null;
  if (!timer) {
    for (const r of timers.values()) {
      if (num(r, 'kothTeam')) continue;
      if (bool(r, 'active') || (bool(r, 'showInHud') && !bool(r, 'disabled'))) {
        timer = r;
        break;
      }
    }
  }
  const begins = num(rules, 'stateEndsAt');
  if (m.waiting && begins > t) {
    // The game's own timer for the wait (`CreateWaitingForPlayersTimer`): shown instead of the map's.
    m.timer = { remaining: begins - t, setup: false, paused: false, overtime: false, length: begins - num(rules, 'stateEnteredAt') };
  } else if (timer && !bool(timer, 'disabled')) {
    const setup = num(timer, 'state') === 0 && num(timer, 'setupLength') > 0;
    m.timer = {
      remaining: timerRemaining(timer, t),
      setup,
      paused: bool(timer, 'paused'),
      overtime: bool(rules, 'inOvertime'),
      length: setup ? num(timer, 'setupLength') : num(timer, 'timerLength') || num(timer, 'initialLength'),
      id: [...timers].find(([, r]) => r === timer)?.[0],
    } satisfies HudTimer;
  }

  if (mode === 'koth') {
    const red = timers.get(num(objective, 'redKothTimer', -1));
    const blue = timers.get(num(objective, 'blueKothTimer', -1));
    if (red || blue) {
      m.koth = {
        red: red ? timerRemaining(red, t) : 0,
        blue: blue ? timerRemaining(blue, t) : 0,
        redLength: red ? num(red, 'timerLength') || num(red, 'initialLength') : 0,
        blueLength: blue ? num(blue, 'timerLength') || num(blue, 'initialLength') : 0,
        overtime: bool(rules, 'inOvertime'),
        active: red && !bool(red, 'paused') ? TF_TEAM_RED : blue && !bool(blue, 'paused') ? TF_TEAM_BLUE : 0,
      };
    }
  }

  const trackPoints = points.filter((p) => p.trackPosition !== null);
  m.controlPoints = mode === 'pl' ? points.filter((p) => p.trackPosition === null) : points;
  if (mode === 'pl') m.trackPoints = trackPoints;
  for (const w of watchers) {
    const team = num(w, 'team') || TF_TEAM_BLUE;
    const cappers = num(w, 'numCappers');
    const p: HudPayload = {
      team,
      progress: clamp01(num(w, 'progress')),
      pushers: Math.max(0, cappers),
      receding: num(w, 'speedLevel') < 0,
      speedLevel: num(w, 'speedLevel'),
      recedeIn: num(w, 'recedeTime') > t ? num(w, 'recedeTime') - t : null,
      alarm: bool(w, 'alarm'),
      blocked: cappers < 0,
      // In a race each cart has its own points (`team_control_point` group: the team's number less two).
      checkpoints: (watchers.length > 1 ? trackPoints.filter((cp) => cp.group === team - 2) : trackPoints).map((cp) => ({
        at: cp.trackPosition as number,
        captured: cp.owner === team,
        owner: cp.owner,
      })),
    };
    m.payloads.push(p);
  }

  if (m.roundState === 'team_win' || m.roundState === 'game_over') {
    const winner = num(rules, 'winningTeam');
    const top = [...players.entries()]
      .map(([id, r]) => ({
        name: src.names.get(id)?.name ?? '',
        team: num(r, 'team'),
        cls: num(r, 'cls'),
        score: (src.scores.get(id)?.score ?? 0) - (roundStart?.get(id) ?? 0),
      }))
      // The winning team's own (everyone in a stalemate), of those who scored this round.
      .filter((p) => (winner ? p.team === winner : p.team === TF_TEAM_RED || p.team === TF_TEAM_BLUE) && p.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 3);
    const ends = num(rules, 'stateEndsAt');
    m.win = {
      team: winner,
      reason: num(rules, 'winReason'),
      redScore: m.redScore,
      blueScore: m.blueScore,
      redScoreBefore: Math.max(0, m.redScore - (bool(rules, 'scoreAdded') && winner === TF_TEAM_RED ? 1 : 0)),
      blueScoreBefore: Math.max(0, m.blueScore - (bool(rules, 'scoreAdded') && winner === TF_TEAM_BLUE ? 1 : 0)),
      roundComplete: rules?.roundComplete !== false,
      roundsRemaining: num(rules, 'roundsRemaining'),
      since: Math.max(0, t - num(rules, 'stateEnteredAt', t)),
      top,
      nextRoundIn: ends > t ? ends - t : null,
    };
  }
  return m;
}

// ─── Scoreboard ────────────────────────────────────────────────────────────

export function adaptScoreboard(
  src: HudSource,
  dominated: ReadonlySet<number>,
  nemeses: ReadonlySet<number>,
): HudScoreRow[] {
  const rows: HudScoreRow[] = [];
  const seen = new Set<number>();
  for (const e of src.entities) {
    if (!isPlayerType(e.type)) continue;
    seen.add(e.id);
    rows.push(scoreRow(src, e.id, e.record, dominated, nemeses));
  }
  // The local player is always on the board, even when its own record is the owner view.
  if (!seen.has(src.localEntity) && src.localPlayer) {
    rows.push(scoreRow(src, src.localEntity, src.localPlayer, dominated, nemeses));
  }
  rows.sort((a, b) => b.score - a.score || b.kills - a.kills || a.id - b.id);
  return rows;
}

function scoreRow(
  src: HudSource,
  id: number,
  r: NetRecord,
  dominated: ReadonlySet<number>,
  nemeses: ReadonlySet<number>,
): HudScoreRow {
  const s = src.scores.get(id);
  const info = src.names.get(id);
  return {
    id,
    name: info?.name ?? '',
    team: num(r, 'team'),
    cls: num(r, 'cls'),
    score: s?.score ?? 0,
    kills: s?.kills ?? 0,
    deaths: s?.deaths ?? 0,
    assists: s?.assists ?? 0,
    ping: s?.pingMs ?? 0,
    dead: num(r, 'lifeState', LIFE_ALIVE) !== LIFE_ALIVE,
    health: Math.max(0, num(r, 'health')),
    maxHealth: num(r, 'maxHealth'),
    respawnIn: num(r, 'respawnAt') > src.curtime ? num(r, 'respawnAt') - src.curtime : null,
    feigning: recordHasCond(r, TF_COND.FEIGN_DEATH),
    bot: info?.bot ?? false,
    isLocal: id === src.localEntity,
    dominated: dominated.has(id),
    nemesis: nemeses.has(id),
    dominating: s?.dominating ?? 0,
    ...(s?.stats ? { stats: Object.fromEntries(SCORE_STATS.map((k, i) => [k, s.stats?.[i] ?? 0])) } : {}),
  };
}

// ─── Event history ─────────────────────────────────────────────────────────

/** How the log resolves a player id to what the HUD shows. */
export interface HudPlayerLookup {
  (id: number): {
    name: string;
    team: number;
    cls: number;
    health: number;
    maxHealth: number;
  } | null;
}

export interface HudEventContext {
  /** Client clock seconds. */
  now: number;
  localEntity: number;
  lookup: HudPlayerLookup;
  /** Where a player stands, for what the HUD draws over him; the eye it is seen from, and whether it is in sight. */
  positionOf?: (id: number) => Vec3 | null;
  eye?: Vec3;
  sees?: (p: Vec3) => boolean;
}

/** The building's name in the kill feed, by object type (`szLocalizedObjectNames`). */
const OBJECT_TOKEN: readonly string[] = ['#TF_Object_Dispenser', '#TF_Object_Tele', '#TF_Object_Sentry', '#TF_object_Sapper'];

/** What the feed says of a flag event; a dropped or returned flag gets no row (`teamplay_flag_event`). */
const FLAG_INFO: Readonly<Record<string, string>> = {
  pickup: '#Msg_PickedUpFlag',
  captured: '#Msg_CapturedFlag',
  defended: '#Msg_DefendedFlag',
};

/** Warnings the game shows in its notification strip, by the key the simulation sends. */
const NOTE_KEYS: Readonly<Record<string, string>> = {
  '#TF_CTF_Wrong_Goal': 'notify_touching_enemy_ctf_cap',
  '#TF_NoTeleWithFlag': 'notify_no_tele_with_flag',
};
const NOTE_TEXT: Readonly<Record<string, string>> = {
  '#TF_CTF_Wrong_Goal': 'Take the ENEMY INTELLIGENCE back to YOUR BASE.',
  '#TF_NoTeleWithFlag': 'You cannot TELEPORT with the INTELLIGENCE!',
};

/** The voice commands' tokens (`scripts/voicecommands.txt`), by the line the server sends. */
export const VOICE_TOKENS: Readonly<Record<string, string>> = {
  'Medic!': 'Voice_Menu_Medic',
  'Thanks!': 'Voice_Menu_Thanks',
  'Go! Go! Go!': 'Voice_Menu_Go',
  'Move Up!': 'Voice_Menu_MoveUp',
  'Go Left': 'Voice_Menu_Left',
  'Go Right': 'Voice_Menu_Right',
  Yes: 'Voice_Menu_Yes',
  No: 'Voice_Menu_No',
  Incoming: 'Voice_Menu_Incoming',
  'Spy!': 'Voice_Menu_CloakedSpy',
  'Sentry Ahead!': 'Voice_Menu_SentryAhead',
  'Teleporter Here': 'Voice_Menu_TeleporterHere',
  'Dispenser Here': 'Voice_Menu_DispenserHere',
  'Sentry Here': 'Voice_Menu_SentryHere',
  'Activate Charge!': 'Voice_Menu_ActivateCharge',
  'MEDIC: ÜberCharge Ready': 'Voice_Menu_ChargeReady',
  'Help!': 'Voice_Menu_Help',
  'Battle Cry': 'Voice_Menu_BattleCry',
  Cheers: 'Voice_Menu_Cheers',
  Jeers: 'Voice_Menu_Jeers',
  Positive: 'Voice_Menu_Positive',
  Negative: 'Voice_Menu_Negative',
  'Nice Shot': 'Voice_Menu_NiceShot',
  'Good Job': 'Voice_Menu_GoodJob',
};

/** Display limits and lifetimes (hud_deathnotice_time 6, the chat's 10 s fade, CDamageAccountPanel's 1.5 s numbers). */
export const HUD_LIMITS = {
  /** hudlayout.res `MaxDeathNotices`. */
  killfeedMax: 4,
  killfeedTime: 6,
  /** Rows the local player is in stay twice as long (`DeathNoticeItem::GetExpiryTime`). */
  killfeedLocalTime: 12,
  chatMax: 100,
  /** tf_hud_notification_duration. */
  notificationTime: 3,
  damageNumberTime: 1.5,
  damageNumbersMax: 24,
  /** The death cam goes first (TF_DEATH_ANIMATION_TIME), then the freeze cam: spec_freeze_time and its travel. */
  freezecamDelay: 2,
  freezecamTime: 6.4,
  centerMax: 3,
  captionsMax: 5,
} as const;

/**
 * The HUD's event-driven half. Feed it every SimEvent and chat message as
 * they arrive; `apply(state, now)` copies the live entries into a HudState.
 */
export class HudEventLog {
  readonly killfeed: HudKillEntry[] = [];
  readonly chat: HudChatLine[] = [];
  notification: HudNotification | null = null;
  /** A Capture the Flag map: its flags are announced. */
  private ctf = false;
  readonly damageNumbers: HudDamageNumber[] = [];
  readonly hurts: HudHurt[] = [];
  /** Calls for a Medic, the newest of each player. */
  readonly calls: { player: number; at: number }[] = [];
  private readonly metalDeltas: HudAccountDelta[] = [];
  private lastMetal: number | null = null;
  readonly center: HudCenterMessage[] = [];
  readonly captions: HudCaption[] = [];
  /** Players the local player dominates / who dominate the local player. */
  readonly dominated = new Set<number>();
  readonly nemeses = new Set<number>();
  /** The last death, from the moment of it. */
  freezecam: HudFreezeCam | null = null;
  /** The panel as it came up: the killer's health and state are read then, and stay. */
  private freezeShown: HudFreezeCam | null = null;
  private freezeShownAt = 0;
  /** The last answer to an equip (`loadout` event). */
  loadout: HudLoadoutAnswer | null = null;
  hitSeq = 0;
  killSeq = 0;
  lastHitCrit = false;
  private nextId = 1;
  /** Everyone's score when the round began (or when first seen in it). */
  readonly roundStart = new Map<number, number>();
  /** Who made the last capture of a point or flag, and why the last stalemate began: the win and stalemate panels' words. */
  private lastCappers: string[] = [];
  private stalemateReason = 0;

  /** Before a round is won the scores of newcomers count from when they came. */
  trackScores(src: HudSource): void {
    for (const [id, s] of src.scores) if (!this.roundStart.has(id)) this.roundStart.set(id, s.score);
    for (const id of this.roundStart.keys()) if (!src.scores.has(id)) this.roundStart.delete(id);
  }

  private party(id: number, ctx: HudEventContext): HudKillParty | null {
    if (id <= 0) return null;
    const p = ctx.lookup(id);
    return {
      id,
      name: p?.name ?? '',
      team: p?.team ?? 0,
    };
  }

  onEvent(ev: SimEvent, ctx: HudEventContext): void {
    const local = ctx.localEntity;
    switch (ev.type) {
      case 'death': {
        const victim = this.party(ev.victim, ctx) ?? {
          id: ev.victim,
          name: '',
          team: 0,
        };
        const attacker = ev.attacker && ev.attacker !== ev.victim ? this.party(ev.attacker, ctx) : null;
        const assister = this.party(ev.assister, ctx);
        const domination = (ev.deathFlags & (TF_DEATH_DOMINATION | TF_DEATH_ASSISTER_DOMINATION)) !== 0;
        const revenge = (ev.deathFlags & (TF_DEATH_REVENGE | TF_DEATH_ASSISTER_REVENGE)) !== 0;
        const involves = ev.victim === local || ev.attacker === local || ev.assister === local;
        const credit = { weapon: ev.weapon, weaponDefIndex: ev.weaponDefIndex, customKill: ev.customKill, damageType: ev.damageType, selfInflicted: !attacker };
        this.pushKill({
          id: this.nextId++,
          at: ctx.now,
          attacker,
          assister,
          victim,
          icon: ev.weapon,
          weaponName: STOCK_WEAPONS[ev.weaponDefIndex]?.displayName ?? '',
          crit: ev.crit,
          customKill: ev.customKill,
          domination,
          revenge,
          involvesLocal: involves,
          deathIcon: killIconName(credit),
          info: killInfoToken({ ...credit, assisted: !!assister }),
          selfInflicted: !attacker,
        });
        // A row of its own for each domination and revenge (CTFHudDeathNotice::AddAdditionalMsg).
        for (const [bit, by, info] of [
          [TF_DEATH_DOMINATION, attacker, '#Msg_Dominating'],
          [TF_DEATH_ASSISTER_DOMINATION, assister, '#Msg_Dominating'],
          [TF_DEATH_REVENGE, attacker, '#Msg_Revenge'],
          [TF_DEATH_ASSISTER_REVENGE, assister, '#Msg_Revenge'],
        ] as const)
          if (ev.deathFlags & bit && by) this.pushRow(by, info, 'leaderboard_dominated', ctx, { victim, involvesLocal: by.id === local || ev.victim === local });
        // Dominations (CTFPlayer::Event_Killed's TF_DEATH_* bits, from each side).
        if (ev.attacker === local && ev.victim !== local) {
          if (ev.deathFlags & TF_DEATH_DOMINATION) this.dominated.add(ev.victim);
          if (ev.deathFlags & TF_DEATH_REVENGE) this.nemeses.delete(ev.victim);
        } else if (ev.assister === local) {
          if (ev.deathFlags & TF_DEATH_ASSISTER_DOMINATION) this.dominated.add(ev.victim);
          if (ev.deathFlags & TF_DEATH_ASSISTER_REVENGE) this.nemeses.delete(ev.victim);
        }
        if (ev.victim === local) {
          if (ev.attacker > 0 && ev.deathFlags & TF_DEATH_DOMINATION) this.nemeses.add(ev.attacker);
          if (ev.attacker > 0 && ev.deathFlags & TF_DEATH_REVENGE) this.dominated.delete(ev.attacker);
          const killer = ev.attacker > 0 && ev.attacker !== local ? ctx.lookup(ev.attacker) : null;
          this.freezecam = {
            killerName: killer?.name ?? '',
            killerTeam: killer?.team ?? 0,
            killerCls: killer?.cls ?? 0,
            killerHealth: killer?.health ?? 0,
            killerMaxHealth: killer?.maxHealth ?? 0,
            kind:
              ev.attacker === local || (ev.attacker <= 0 && ev.customKill === 6)
                ? 'suicide'
                : ev.attacker <= 0
                  ? 'world'
                  : ev.weapon.startsWith('obj_')
                    ? 'object'
                    : 'player',
            dominated: (ev.deathFlags & TF_DEATH_DOMINATION) !== 0,
            revenge: (ev.deathFlags & TF_DEATH_REVENGE) !== 0,
            at: ctx.now,
            killerId: ev.attacker > 0 ? ev.attacker : undefined,
          };
          this.freezeShown = null;
        }
        if (ev.attacker === local && ev.victim !== local) this.killSeq++;
        break;
      }
      case 'object':
        if (ev.kind === 'destroyed' && ev.attacker) {
          const owner = this.party(ev.owner, ctx);
          const credit = { weapon: ev.weapon ?? '', weaponDefIndex: -1, customKill: 0, damageType: 0, selfInflicted: ev.attacker === ev.owner };
          this.pushKill({
            id: this.nextId++,
            at: ctx.now,
            attacker: this.party(ev.attacker, ctx),
            assister: ev.assister ? this.party(ev.assister, ctx) : null,
            victim: owner ?? {
              id: ev.owner,
              name: '',
              team: 0,
            },
            icon: ev.weapon ?? '',
            weaponName: '',
            crit: 0,
            customKill: 0,
            domination: false,
            revenge: false,
            involvesLocal: ev.owner === local || ev.attacker === local || (!!ev.assister && ev.assister === local),
            object: true,
            deathIcon: killIconName(credit),
            selfInflicted: credit.selfInflicted,
            subject: OBJECT_TOKEN[ev.objectType] ?? '',
          });
        }
        break;
      case 'capture': {
        if (ev.kind !== 'captured' && ev.kind !== 'blocked') break;
        // "teamplay_point_captured" names every capper; "teamplay_capture_blocked" the one who stopped it.
        const who = (ev.kind === 'captured' ? ev.cappers : ev.cappers.slice(0, 1)).flatMap((id) => this.party(id, ctx) ?? []);
        if (!who.length) break;
        const icon = `${ev.team === TF_TEAM_BLUE ? 'blue' : 'red'}${ev.kind === 'captured' ? 'capture' : 'defend'}`;
        if (ev.kind === 'captured') this.lastCappers = who.map((p) => p.name);
        this.pushRow({ ...who[0], team: ev.team }, ev.kind === 'blocked' ? '#Msg_Defended' : who.length > 1 ? '#Msg_Captured_Multiple' : '#Msg_Captured', icon, ctx, {
          involvesLocal: who.some((p) => p.id === local),
          cappers: who.map((p) => p.name),
          subject: ev.pointName,
        });
        break;
      }
      case 'flag': {
        this.flagNotice(ev, ctx);
        const by = this.party(ev.player, ctx);
        const info = by && FLAG_INFO[ev.kind];
        if (!by || !info) break;
        if (ev.kind === 'captured') this.lastCappers = [by.name];
        this.pushRow(by, info, `${by.team === TF_TEAM_BLUE ? 'blue' : 'red'}${ev.kind === 'defended' ? 'defend' : 'capture'}`, ctx, {
          involvesLocal: ev.player === local,
        });
        break;
      }
      case 'damage':
        if (ev.victim === local && ev.amount > 0) this.pushHurt(ev, ctx);
        if (ev.attacker === local && ev.victim !== local && ev.amount > 0) {
          const victim = ctx.positionOf?.(ev.victim) ?? null;
          // A victim behind a wall gives no number (it would show where he is).
          const seen = !victim || !ctx.sees || ctx.sees({ x: victim.x, y: victim.y, z: victim.z + 41 });
          this.hitSeq++;
          this.lastHitCrit = ev.crit === 2;
          if (!seen) break;
          this.damageNumbers.push({
            id: this.nextId++,
            at: ctx.now,
            amount: Math.round(ev.amount),
            crit: ev.crit,
            screen: null,
            world: victim
              ? numberOrigin(victim, ctx.positionOf?.(local) ?? victim)
              : {
                  x: ev.pos.x,
                  y: ev.pos.y,
                  z: ev.pos.z,
                },
          });
          while (this.damageNumbers.length > HUD_LIMITS.damageNumbersMax) this.damageNumbers.shift();
        }
        break;
      case 'chat': {
        const p = ctx.lookup(ev.from);
        this.pushChat(
          {
            name: p?.name ?? '',
            team: p?.team ?? 0,
            text: ev.text,
            teamOnly: ev.team !== undefined,
            dead: (p?.health ?? 1) <= 0,
            system: ev.from <= 0,
          },
          ctx.now,
        );
        break;
      }
      case 'hud':
        this.hudMessage(ev, ctx);
        break;
      case 'voice': {
        // A subtitle in the chat, for the speaker's own team (`CMultiplayRules::ShouldShowVoiceSubtitleToEnemy`).
        const by = this.party(ev.player, ctx);
        const mine = this.party(local, ctx)?.team ?? 0;
        if (ev.line === 'Medic!' && ev.player !== local) {
          filterInPlace(this.calls, (c) => c.player !== ev.player);
          this.calls.push({ player: ev.player, at: ctx.now });
        }
        if (by && (by.id === local || by.team === mine || mine < 2))
          this.pushChat({ name: by.name, team: by.team, text: ev.line, teamOnly: true, dead: false, system: false, voice: VOICE_TOKENS[ev.line] ?? ev.line }, ctx.now);
        break;
      }
      case 'loadout':
        if (ev.player === local)
          this.loadout = {
            cls: ev.cls,
            status: ev.status,
            reason: ev.reason,
            at: ctx.now,
          };
        break;
      case 'spawn':
        if (ev.player === local) this.freezecam = null;
        break;
      case 'round':
        if (ev.kind === 'start') {
          this.freezecam = null;
          // A part of a map keeps the round's points (`statsCurrentRound` resets with a full round).
          if (ev.fullRound !== false) this.roundStart.clear();
          this.lastCappers = [];
        }
        if (ev.kind === 'stalemate') this.stalemateReason = ev.reason ?? 0;
        break;
      default:
        break;
    }
  }

  /** A chat message from the hub (`tf2:chat`). */
  onChat(msg: ChatMessage, now: number, dead = false): void {
    this.pushChat(
      {
        name: msg.name,
        team: msg.team,
        text: msg.text,
        teamOnly: msg.teamOnly,
        dead,
        system: msg.from <= 0,
      },
      now,
    );
  }

  /**
   * A new row for the kill feed. Over the limit the oldest rows without the local player go first — never the
   * newest, or a feed full of our own kills would show nobody else's — then the oldest (`RetireExpiredDeathNotices`).
   */
  private pushKill(entry: HudKillEntry): void {
    const feed = this.killfeed;
    feed.push(entry);
    for (let i = 0; i < feed.length - 1 && feed.length > HUD_LIMITS.killfeedMax; ) {
      if (feed[i].involvesLocal) i++;
      else feed.splice(i, 1);
    }
    while (feed.length > HUD_LIMITS.killfeedMax) feed.shift();
  }

  /** A message for the player: a warning in the notification strip, or words in the middle of the screen. */
  private hudMessage(ev: Extract<SimEvent, { type: 'hud' }>, ctx: HudEventContext): void {
    const team = this.party(ctx.localEntity, ctx)?.team ?? 0;
    const file = NOTE_KEYS[ev.key];
    if (file) this.notify({ file, team, fallback: NOTE_TEXT[ev.key] }, ctx.now);
    else if (ev.kind === 'announce') this.notify({ text: ev.key, icon: ev.params?.[0], team: ev.team ?? team }, ctx.now);
    else this.pushCenter(ev.key, ev.kind, ev.holdTime ?? (ev.kind === 'center' ? 2 : 5), ctx.now);
  }

  /** "Your team TOOK the ENEMY INTELLIGENCE!" and the rest, on Capture the Flag maps (`CCaptureFlag`). */
  private flagNotice(ev: Extract<SimEvent, { type: 'flag' }>, ctx: HudEventContext): void {
    const what = ({ pickup: 'taken', dropped: 'dropped', returned: 'returned', captured: 'captured' } as Record<string, string>)[ev.kind];
    const team = this.party(ctx.localEntity, ctx)?.team ?? 0;
    if (!what || !this.ctf || team < 2 || ev.team < 2) return;
    // The one who took it knows.
    if (ev.kind === 'pickup' && ev.player === ctx.localEntity) return;
    this.notify({ file: `notify_${ev.team === team ? 'your' : 'enemy'}_flag_${what}`, team }, ctx.now);
  }

  notify(n: Omit<HudNotification, 'id' | 'at'>, now: number): void {
    this.notification = { ...n, id: this.nextId++, at: now };
  }

  /** A row that is not a death: a domination, a capture, the intelligence. */
  private pushRow(by: HudKillParty, info: string, deathIcon: string, ctx: HudEventContext, more: Partial<HudKillEntry>): void {
    this.pushKill({
      id: this.nextId++,
      at: ctx.now,
      attacker: by,
      assister: null,
      victim: { id: 0, name: '', team: 0 },
      icon: '',
      weaponName: '',
      crit: 0,
      customKill: 0,
      domination: false,
      revenge: false,
      involvesLocal: false,
      deathIcon,
      info,
      ...more,
    });
  }

  pushChat(line: Omit<HudChatLine, 'id' | 'at'>, now: number): void {
    this.chat.push({
      ...line,
      id: this.nextId++,
      at: now,
    });
    while (this.chat.length > HUD_LIMITS.chatMax) this.chat.shift();
  }

  pushCenter(text: string, kind: HudCenterMessage['kind'], duration: number, now: number): void {
    this.center.push({
      id: this.nextId++,
      at: now,
      duration,
      text,
      kind,
    });
    while (this.center.length > HUD_LIMITS.centerMax) this.center.shift();
  }

  /** A close caption (HL2/Portal sound or scene line already resolved through the CaptionTable). */
  pushCaption(caption: Omit<HudCaption, 'id' | 'at'>, now: number): void {
    this.captions.push({
      ...caption,
      id: this.nextId++,
      at: now,
    });
    while (this.captions.length > HUD_LIMITS.captionsMax) this.captions.shift();
  }

  /** `CHudDamageIndicator::MsgFunc_Damage`: the direction with a tenth of noise. */
  private pushHurt(ev: { attacker: number; amount: number; pos: Vec3 }, ctx: HudEventContext): void {
    const eye = ctx.eye ?? ctx.positionOf?.(ctx.localEntity);
    if (!eye) return;
    const from = (ev.attacker > 0 && ev.attacker !== ctx.localEntity ? ctx.positionOf?.(ev.attacker) : null) ?? ev.pos;
    const d = { x: from.x - eye.x, y: from.y - eye.y, z: from.z - eye.z };
    const len = Math.hypot(d.x, d.y, d.z) || 1;
    const noise = () => (Math.random() - 0.5) * 0.2;
    this.hurts.push({
      id: this.nextId++,
      at: ctx.now,
      amount: Math.min(100, Math.round(ev.amount)),
      dir: { x: d.x / len + noise(), y: d.y / len + noise() },
      angle: 0,
    });
    while (this.hurts.length > HUD_LIMITS.damageNumbersMax) this.hurts.shift();
  }

  /** `CHudAccountPanel`: each change of the Engineer's metal floats up. */
  private trackMetal(metal: number | null, now: number): void {
    if (metal !== null && this.lastMetal !== null && metal !== this.lastMetal)
      this.metalDeltas.push({ id: this.nextId++, at: now, amount: metal - this.lastMetal });
    if (metal === null) this.metalDeltas.length = 0;
    this.lastMetal = metal;
  }

  /** Drops expired entries. */
  prune(now: number): void {
    filterInPlace(this.hurts, (h) => now - h.at < 1 + h.amount / 100);
    filterInPlace(this.calls, (c) => now - c.at <= CALLER_SECONDS);
    dropWhile(this.metalDeltas, (d) => now - d.at > HUD_LIMITS.damageNumberTime);
    // Every expired row goes, also from under a longer-lived one of ours.
    filterInPlace(
      this.killfeed,
      (k) => now - k.at <= (k.involvesLocal ? HUD_LIMITS.killfeedLocalTime : HUD_LIMITS.killfeedTime),
    );
    dropWhile(this.damageNumbers, (d) => now - d.at > HUD_LIMITS.damageNumberTime);
    if (this.notification && now - this.notification.at > HUD_LIMITS.notificationTime) this.notification = null;
    filterInPlace(this.center, (c) => now - c.at <= c.duration);
    filterInPlace(this.captions, (c) => now - c.at <= c.duration);
    if (this.freezecam && now - this.freezecam.at > HUD_LIMITS.freezecamTime) this.freezecam = null;
  }

  /** Copies the live history into `state` (arrays are copied, so React sees new references). */
  apply(state: HudState, now: number): void {
    this.trackMetal(state.local?.alive ? (state.local.engineer?.metal ?? null) : null, now);
    this.prune(now);
    if (state.local && !state.local.alive) this.hurts.length = 0;
    if (this.hurts.length) state.hurts = this.hurts.slice();
    if (this.metalDeltas.length) state.metalDeltas = this.metalDeltas.slice();
    state.loadout = this.loadout;
    state.killfeed = this.killfeed.slice();
    state.chat = this.chat.slice();
    state.damageNumbers = this.damageNumbers.slice();
    this.ctf = state.match.mode === 'ctf';
    state.notification = this.notification;
    state.center = this.center.slice();
    state.captions = this.captions.slice();
    state.freezecam = this.freezeShown;
    if (state.match.win) state.match.win.cappers = this.lastCappers.slice();
    state.match.stalemateReason = this.stalemateReason;
    state.cues = {
      hitSeq: this.hitSeq,
      killSeq: this.killSeq,
      lastHitCrit: this.lastHitCrit,
    };
  }

  /** "show_freezepanel": up once the death cam is over, only for a killer (`CalcFreezeCamView`), away with the win panel. */
  freeze(src: HudSource, state: HudState): void {
    const fc = this.freezecam;
    const wonAt = state.match.win ? state.now - (state.match.win.since ?? 0) : -Infinity;
    if (!fc || (fc.kind !== 'player' && fc.kind !== 'object') || state.now - fc.at < HUD_LIMITS.freezecamDelay) {
      this.freezeShown = null;
    } else if (this.freezeShown && wonAt > this.freezeShownAt) {
      this.freezecam = this.freezeShown = null;
    } else if (!this.freezeShown) {
      const by = playerLookup(src)(fc.killerId ?? -1);
      const sentry = fc.kind === 'object' ? src.entities.find((e) => e.type === 'sentrygun' && num(e.record, 'owner') === fc.killerId)?.record : undefined;
      const dead = !by || by.health <= 0;
      this.freezeShown = {
        ...fc,
        killerHealth: fc.kind === 'object' ? num(sentry, 'health') : (by?.health ?? 0),
        killerMaxHealth: (fc.kind === 'object' ? num(sentry, 'maxHealth') : by?.maxHealth) || fc.killerMaxHealth,
        killerDead: dead,
        nemesis: this.nemeses.has(fc.killerId ?? -1),
        raised: state.match.roundState === 'team_win',
      };
      this.freezeShownAt = state.now;
    }
    state.freezecam = this.freezeShown;
  }

  /** New match / new player. */
  reset(): void {
    this.killfeed.length = 0;
    this.chat.length = 0;
    this.damageNumbers.length = 0;
    this.hurts.length = 0;
    this.calls.length = 0;
    this.metalDeltas.length = 0;
    this.lastMetal = null;
    this.center.length = 0;
    this.notification = null;
    this.captions.length = 0;
    this.dominated.clear();
    this.nemeses.clear();
    this.freezecam = null;
    this.roundStart.clear();
    this.lastCappers = [];
    this.stalemateReason = 0;
  }
}

/** A lookup over a HudSource's player records and roster. */
export function playerLookup(src: HudSource): HudPlayerLookup {
  const records = new Map<number, NetRecord>();
  for (const e of src.entities) if (isPlayerType(e.type)) records.set(e.id, e.record);
  if (src.localPlayer) records.set(src.localEntity, src.localPlayer);
  return (id) => {
    const r = records.get(id);
    const info = src.names.get(id);
    if (!r && !info) return null;
    return {
      name: info?.name ?? '',
      team: num(r, 'team'),
      cls: num(r, 'cls'),
      health: Math.max(0, Math.round(num(r, 'health'))),
      maxHealth: num(r, 'maxHealth', 1),
    };
  };
}

export interface BuildHudOptions {
  game?: HudGame;
  /** Client clock seconds (the log's clock). */
  now: number;
  connected?: boolean;
  fps?: number;
}

/** The whole TF2 HUD state for one frame. */
export function buildHudState(src: HudSource, log: HudEventLog, opts: BuildHudOptions): HudState {
  const state = emptyHudState(opts.game ?? 'tf2');
  state.now = opts.now;
  state.connected = opts.connected ?? true;
  state.fps = opts.fps ?? 0;
  state.local = adaptLocalPlayer(src);
  log.trackScores(src);
  state.match = adaptMatch(src, log.roundStart);
  state.scoreboard = adaptScoreboard(src, log.dominated, log.nemeses);
  log.apply(state, opts.now);
  log.freeze(src, state);
  return state;
}

// ─── Half-Life 2 / Portal ──────────────────────────────────────────────────

/**
 * The HL2 suit panel from the single-player player's fields. TODO(sp-game):
 * the single-player world (lib/sp-game) does not expose a player record yet;
 * this takes the plain numbers so its loop can call it once it does.
 */
export function adaptHl2Suit(p: {
  hasSuit: boolean;
  health: number;
  armor: number;
  suitPower: number;
  sprinting: boolean;
  flashlightOn: boolean;
  underwater: boolean;
  weaponName: string;
  clip: number;
  reserve: number;
  altAmmo: number;
}): NonNullable<HudState['hl2']> {
  return {
    hasSuit: p.hasSuit,
    health: Math.max(0, Math.round(p.health)),
    armor: Math.max(0, Math.round(p.armor)),
    aux: clamp01(p.suitPower / 100),
    auxSprint: p.sprinting,
    auxFlashlight: p.flashlightOn,
    auxOxygen: p.underwater,
    flashlightOn: p.flashlightOn,
    weaponName: p.weaponName,
    clip: p.clip,
    reserve: p.reserve,
    altAmmo: p.altAmmo,
    pickups: [],
    damageDirections: [],
  };
}

/**
 * The portal gun's state for the crosshair. TODO(sp-game): portals are not
 * simulated yet; the loop passes the gun's upgrade level (0 none, 1 blue only
 * as in testchmb_a_00…, 2 both) and which portals exist.
 */
export function adaptPortalGun(p: {
  gunLevel: 0 | 1 | 2;
  bluePlaced: boolean;
  orangePlaced: boolean;
  lastFired: 'blue' | 'orange' | null;
  health: number;
}): NonNullable<HudState['portal']> {
  return {
    hasGun: p.gunLevel > 0,
    canFireBlue: p.gunLevel >= 1,
    canFireOrange: p.gunLevel >= 2,
    bluePlaced: p.bluePlaced,
    orangePlaced: p.orangePlaced,
    lastFired: p.lastFired,
    health: p.health,
  };
}

/** `<clr:r,g,b>` from a raw caption → CSS colour; plus whether it is an `<sfx>` caption. */
export function captionStyle(raw: string): {
  color: string | null;
  sfx: boolean;
} {
  const m = /<clr:(\d{1,3}),(\d{1,3}),(\d{1,3})>/i.exec(raw);
  return {
    color: m ? `rgb(${m[1]} ${m[2]} ${m[3]})` : null,
    sfx: /<sfx>/i.test(raw),
  };
}

// ─── Utilities ─────────────────────────────────────────────────────────────

function dropWhile<T>(arr: T[], pred: (v: T) => boolean): void {
  let i = 0;
  while (i < arr.length && pred(arr[i])) i++;
  if (i) arr.splice(0, i);
}

function filterInPlace<T>(arr: T[], keep: (v: T) => boolean): void {
  let w = 0;
  for (let r = 0; r < arr.length; r++) if (keep(arr[r])) arr[w++] = arr[r];
  arr.length = w;
}

/** Re-exported for HUD components that need the empty pieces. */
export { emptyBuilding };
