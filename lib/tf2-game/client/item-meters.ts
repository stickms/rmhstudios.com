/**
 * The unlock items' HUD meters (`CHudItemEffectMeter::CreateHudElementsForClass` and its kin: hudbowcharge,
 * huddemomancharge, the shield's bar) from the owner's private player record and weapon records — what each
 * meter's IsEnabled / GetLabelText / GetProgress / GetCount / ShouldFlash would answer:
 *
 *   - the effect bar (jars, the cleaver, the drinks, the ball; CTFWeaponBase::GetEffectBarProgress) from
 *     the weapon's effectBarRegenTime and the ammo it refills;
 *   - the item charge meter (meters[3]: the Sandvich family, the Gas Passer, the Razorback);
 *   - rage (meters[1]: banners, the Phlogistinator, the Hitman's Heatmaker), hype (the Soda Popper,
 *     Baby Face's Blaster), the shield's charge (meters[0]), heads and revenge crits (the packed
 *     unlockState), the bow's draw, the energy weapons' charge, the Spy's cloak.
 *
 * The Dragon's Fury has none (`CTFWeaponFlameBall::ShouldDrawMeter` is false: the needle is on the gun).
 *
 * Environment-agnostic.
 */

import { TF_CLASS_DEMOMAN, TF_CLASS_SNIPER } from '../core/constants';
import { TF_COND } from '../sim/conditions';
import { weaponScript } from '../sim/items/scripts';
import { applyAttributeOp, type AttributeSet } from '../sim/items/attributes';
import { decodeItemsCached, wornAttributesOf } from '../sim/items/loadout';
import { weaponSpecFor } from '../sim/loadout';
import type { NetRecord } from '../sim/net-schema';
import type { WeaponSpec } from '../sim/weapon-api';
import type { HudItemMeter } from './hud-state';
import { clamp01 } from '@/lib/core/math';

const n = (r: NetRecord, k: string, d = 0): number => (typeof r[k] === 'number' ? (r[k] as number) : d);
const hasCond = (r: NetRecord, cond: number): boolean => ((n(r, `cond${cond >>> 5}`) >>> 0) & (1 << (cond & 31))) !== 0;

/** An item attribute of a weapon (CALL_ATTRIB_HOOK on the weapon alone). */
export function weaponAttribute(spec: WeaponSpec | null, cls: string, value: number): number {
  for (const a of spec?.attributes ?? []) {
    if (a[0] === cls && typeof a[1] === 'number') value = applyAttributeOp(value, a[2], a[1]);
  }
  return value;
}

/** The effect bar recharge times by script (InternalGetEffectBarRechargeTime). */
const EFFECT_BAR: Readonly<
  Record<
    string,
    {
      time: number;
      kind: string;
      label: string;
    }
  >
> = {
  tf_weapon_jar: {
    time: 20.1,
    kind: 'jarate',
    label: '#TF_JAR',
  },
  tf_weapon_jar_milk: {
    time: 20.1,
    kind: 'bonk',
    label: '#TF_JAR',
  },
  tf_weapon_cleaver: {
    time: 5.1,
    kind: 'cleaver',
    label: '#TF_CLEAVER',
  },
  tf_weapon_lunchbox_drink: {
    time: 30,
    kind: 'bonk',
    label: '#TF_ENERGYDRINK',
  },
  tf_weapon_bat_wood: {
    time: 10,
    kind: 'ball',
    label: '#TF_BALL',
  },
  tf_weapon_bat_giftwrap: {
    time: 10,
    kind: 'ball',
    label: '#TF_BALL',
  },
};

/** The bow's GetChargeMaxTime (the stock draw, ignoring fire-rate attributes). */
const BOW_DRAW_TIME = 1;
/** CTFWeaponBase::Energy_GetMaxEnergy (20 units of 5 a shot). */
const MAX_ENERGY = 20;
const RED = '255 0 0 255';

/** `CTFWeaponInvis` by `set_weapon_mode`: the Dead Ringer, the Cloak and Dagger, any other watch. */
const WATCH_LABEL: Readonly<Record<number, string>> = { 1: '#TF_Feign', 2: '#TF_CloakDagger' };

let wornKey = '';
let wornSets: AttributeSet[] = [];
/** The worn weapon-slot items (shields, the Razorback …) of a player record. */
export function wornItems(player: NetRecord, cls: number): readonly AttributeSet[] {
  const items = typeof player.items === 'string' ? player.items : '';
  const key = `${cls}:${items}`;
  if (key !== wornKey) {
    wornKey = key;
    wornSets = items ? wornAttributesOf(decodeItemsCached(items), cls) : [];
  }
  return wornSets;
}

/** Item meters for the local player's loadout, in the order the game makes them. */
export function adaptItemMeters(
  player: NetRecord,
  weapons: ReadonlyArray<{
    slot: number;
    record: NetRecord;
  }>,
  cls: number,
  curtime: number,
  out: HudItemMeter[],
): HudItemMeter[] {
  out.length = 0;
  const unlock = n(player, 'unlockState');
  const heads = unlock & 0xff;
  const crits = (unlock >>> 8) & 0x3f;
  const rageDraining = (unlock & (1 << 18)) !== 0;
  const rage = clamp01(n(player, 'meter1') / 100);
  const rageFlash = rage >= 1 || rageDraining;
  const activeSlot = n(player, 'activeSlot', -1);
  let killstreak = false;
  for (const w of weapons) {
    const rec = w.record;
    const spec = weaponSpecFor(n(rec, 'defindex', -1), cls);
    const script = spec ? weaponScript(spec.classname) : undefined;
    if (!spec || !script) continue;
    const active = n(rec, 'slot', w.slot) === activeSlot;
    if (weaponAttribute(spec, 'killstreak_tier', 0) > 0) killstreak = true;
    const name: string = script.scriptName;
    const bar = EFFECT_BAR[name];
    if (bar) {
      const ammoKey = `ammo${slotAmmo(script.primaryAmmo)}`;
      const ammo = n(player, ammoKey);
      const regen = n(rec, 'effectBarRegenTime');
      const time = weaponAttribute(spec, 'effectbar_recharge_rate', bar.time);
      // The ball itself is not simulated: a bat that owes no recharge has it in hand.
      const full = regen <= 0 && (ammo > 0 || bar.kind === 'ball');
      out.push({
        kind: bar.kind,
        label: bar.label,
        value: full ? 1 : regen > 0 && time > 0 ? clamp01((time - (regen - curtime)) / time) : 0,
        beep: true,
      });
      continue;
    }
    switch (name) {
      case 'tf_weapon_lunchbox':
        out.push({
          kind: 'sandvich',
          label: '#TF_Sandwich',
          value: clamp01(n(player, 'meter3') / 100),
          beep: true,
        });
        break;
      case 'tf_weapon_jar_gas':
        out.push({
          kind: 'gas-passer',
          label: '#TF_Gas',
          value: clamp01(n(player, 'meter3') / 100),
          beep: true,
        });
        break;
      case 'tf_weapon_buff_item':
        // CTFBuffItem's ShouldDraw: not the parachute (EParachute).
        if (weaponAttribute(spec, 'set_buff_type', 0) !== 4)
          out.push({ kind: 'buff-banner', label: '#TF_RAGE', value: rage, flash: rageFlash, beep: true });
        break;
      case 'tf_weapon_flamethrower':
        if (weaponAttribute(spec, 'set_buff_type', 0) > 0)
          out.push({ kind: 'phlog', label: '#TF_PYRORAGE', value: rage, flash: rageFlash, beep: true });
        break;
      case 'tf_weapon_sniperrifle':
      case 'tf_weapon_sniperrifle_classic':
        if (weaponAttribute(spec, 'set_buff_type', 0) > 0)
          out.push({ kind: 'focus', label: '#TF_SNIPERRAGE', value: rage, flash: rageFlash, beep: true });
        break;
      case 'tf_weapon_sniperrifle_decap':
        out.push({ kind: 'bazaar', label: '#TF_BERZERK', value: 0, count: heads });
        break;
      case 'tf_weapon_charged_smg':
        // The Cleaner's Carbine's charge is not simulated (sim/items/support.ts 'crikey'): its bar is empty.
        out.push({ kind: 'crikey', label: '#TF_SmgCharge', value: 0 });
        break;
      case 'tf_weapon_soda_popper':
      case 'tf_weapon_pep_brawler_blaster': {
        const popper = name === 'tf_weapon_soda_popper';
        const hype = clamp01(n(player, 'mv_scoutHype') / 100);
        out.push({
          kind: 'sodapopper',
          label: popper ? '#TF_HYPE' : '#TF_Boost',
          value: hype,
          beep: true,
          // Only the Soda Popper's meter has a ShouldFlash of its own.
          ...(popper ? { flash: hype >= 1 } : {}),
        });
        break;
      }
      case 'tf_weapon_compound_bow': {
        const begin = n(rec, 'aux0');
        // CHudBowChargeMeter: only while the bow is out.
        if (active)
          out.push({
            kind: 'huntsman',
            label: '',
            value: begin > 0 ? clamp01((curtime - begin) / BOW_DRAW_TIME) : 0,
          });
        break;
      }
      case 'tf_weapon_drg_pomson':
      case 'tf_weapon_raygun':
        out.push({
          kind: name === 'tf_weapon_drg_pomson' ? 'pomson' : 'raygun',
          label: name === 'tf_weapon_drg_pomson' ? '#TF_POMSON_HUD' : '#TF_BISON',
          value: clamp01(n(rec, 'clip') / MAX_ENERGY),
        });
        break;
      case 'tf_weapon_particle_cannon': {
        const value = clamp01(n(rec, 'clip') / MAX_ENERGY);
        // Red until a charged shot is possible (CanChargeFire: a full tank).
        out.push({ kind: 'mangler', label: '#TF_MANGLER', value, ...(value < 1 ? { color: RED } : {}) });
        break;
      }
      case 'tf_weapon_rocketlauncher_airstrike':
        out.push({ kind: 'airstrike', label: '#TF_KILLS', value: 0, count: heads });
        break;
      case 'tf_weapon_sentry_revenge':
        out.push({ kind: 'crits', label: '#TF_REVENGE', value: 0, count: crits });
        break;
      case 'tf_weapon_flaregun_revenge':
        if (active) out.push({ kind: 'crits', label: '#TF_CRITS', value: 0, count: crits });
        break;
      case 'tf_weapon_revolver':
        if (weaponAttribute(spec, 'sapper_kills_collect_crits', 0) > 0)
          out.push({ kind: 'revolver', label: '#TF_CRITS', value: 0, count: crits });
        else if (weaponAttribute(spec, 'extra_damage_on_hit', 0) > 0)
          out.push({ kind: 'revolver', label: '#TF_BONUS', value: 0, count: 0, percent: true });
        break;
      case 'tf_weapon_knife':
        // CTFKnife::GetKnifeType KNIFE_ICICLE: the Spy-cicle's regrowth (melting is not simulated).
        if (weaponAttribute(spec, 'melts_in_fire', 0) > 0)
          out.push({ kind: 'spycicle', label: '#TF_KNIFE', value: 1, beep: true });
        break;
      case 'tf_weapon_bonesaw':
        if (weaponAttribute(spec, 'ubercharge_preserved_on_spawn_max', 0) > 0)
          out.push({ kind: 'organs', label: '#TF_ORGANS', value: 0, count: heads });
        break;
      case 'tf_weapon_sword':
        // CTFSword::CanDecapitate (the Persian Persuader and the Claidheamh Mor cannot).
        if (cls === TF_CLASS_DEMOMAN && weaponAttribute(spec, 'decapitate_type', 0) > 0)
          out.push({
            kind: 'eyelander',
            label: '#TF_BERZERK',
            value: 0,
            count: heads,
          });
        break;
      case 'tf_weapon_invis':
        out.push({
          kind: 'cloak',
          label: WATCH_LABEL[weaponAttribute(spec, 'set_weapon_mode', 0)] ?? '#TF_CLOAK',
          value: clamp01(n(player, 'cloak') / 100),
          beep: true,
        });
        break;
      default:
        break;
    }
  }
  if (killstreak) out.push({ kind: 'killstreak', label: '#TF_KillStreak', value: 0, count: 0 });
  for (const worn of wornItems(player, cls)) {
    if (worn.itemClass === 'tf_wearable_razorback' && cls === TF_CLASS_SNIPER)
      out.push({ kind: 'razorback', label: '#TF_Razorback', value: clamp01(n(player, 'meter3') / 100), beep: true });
  }
  if (shieldEquipped(player, cls)) out.push(shieldMeter(player));
  return out;
}

/** `CTFPlayerShared::IsShieldEquipped`. */
export const shieldEquipped = (player: NetRecord, cls: number): boolean =>
  cls === TF_CLASS_DEMOMAN && wornItems(player, cls).some((w) => w.itemClass === 'tf_wearable_demoshield');

/** `CHudDemomanPipes::OnTick` in charge mode: white, or by how much is left while charging. */
function shieldMeter(player: NetRecord): HudItemMeter {
  const value = clamp01(n(player, 'meter0') / 100);
  const charging = hasCond(player, TF_COND.SHIELD_CHARGE);
  return {
    kind: 'shield',
    label: '#TF_Charge',
    value,
    // The sound waits for the charge to end (it plays from the not-charging branch).
    beep: !charging,
    ...(charging ? { color: value <= 0.33 ? RED : value <= 0.75 ? '255 178 0 255' : '153 255 153 255' } : {}),
  };
}

/**
 * The "recharged" sound: `CHudItemEffectMeter::Update` and the shield's bar play it as a meter that beeps
 * goes from not full to full. One per local player; `update` returns the sounds to play now.
 */
export class MeterBeeps {
  private last = new Map<string, number>();
  private player = -1;

  update(playerId: number, alive: boolean, items: readonly HudItemMeter[]): string[] {
    const out: string[] = [];
    const now = new Map<string, number>();
    for (const m of items) {
      const before = this.player === playerId ? this.last.get(m.kind) : undefined;
      const rose = before !== undefined && before < 1 && m.value >= 1;
      // A shield still charging keeps the old value, so the sound comes when the charge is over.
      now.set(m.kind, m.kind === 'shield' && !m.beep && before !== undefined ? before : m.value);
      if (rose && alive && m.beep) out.push(m.kind === 'focus' ? 'Weapon_Bison.SingleCrit' : 'TFPlayer.ReCharged');
    }
    this.last = now;
    this.player = playerId;
    return out;
  }
}

const AMMO_INDEX: Readonly<Record<string, number>> = {
  primary: 1,
  secondary: 2,
  metal: 3,
  grenades1: 4,
  grenades2: 5,
  grenades3: 6,
};
const slotAmmo = (t: string | null | undefined): number => (t ? (AMMO_INDEX[t] ?? 0) : 0);
