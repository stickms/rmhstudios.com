/**
 * What the game's code sets on the player's own panels: the health cross with its pulse image and status
 * icons (SDK tf_hud_playerstatus.cpp), the class portrait, the Spy's disguise panel
 * (tf_hud_disguise_status.cpp), the Medic's charge (tf_hud_mediccharge.cpp) and the low-ammo plate
 * (tf_hud_ammostatus.cpp). The panel files give the pieces; which show, how big and in what colour is here.
 */

import type { Props } from '@/lib/tf2-hud/kv/props';
import { FILL_KEY } from '@/lib/tf2-hud/scene/build';
import { TF_COND } from '../../sim/conditions';
import { TF_CLASS_MEDIC, TF_CLASS_SPY, TF_TEAM_BLUE } from '../../core/constants';
import type { HudAmmo, HudLocalPlayer, HudState } from '../hud-state';
import { fileProps, moveLeft } from './item-meter-panels';
import type { SceneSource } from './scene';

type Over = Readonly<Record<string, string>>;

const ui = (name: string) => `resource/ui/${name}.res`;
export const MEDIC_FILE = ui('hudmediccharge');
export const DISGUISE_FILE = ui('disguisestatuspanel');
const HEALTH_FILE = ui('hudplayerhealth');
const CLASS_FILE = ui('hudplayerclass');
const AMMO_FILE = ui('hudammoweapons');

/** `hud_lowammowarning_threshold` and `hud_lowammowarning_maxposadjust`. */
const LOW_AMMO = 0.4;
const LOW_AMMO_GROW = 5;

/** The ammo below which the plate turns red, in the clip and the reserve together; 0 without ammo to run out of. */
export function lowAmmoLimit(a: HudAmmo): number {
  if (a.kind === 'none') return 0;
  return (a.maxReserve + (a.kind === 'clip' ? a.maxClip : 0)) * LOW_AMMO;
}
const ammoTotal = (a: HudAmmo) => a.reserve + (a.kind === 'clip' ? Math.max(0, a.clip) : 0);
export const isLowAmmo = (a: HudAmmo): boolean => a.kind !== 'none' && ammoTotal(a) < Math.round(lowAmmoLimit(a));

/** How a health panel stands: its numbers, and the block that holds its settings. */
export interface HealthReading {
  health: number;
  maxHealth: number;
  maxBuffed: number;
  building?: boolean;
}

/** `CTFHudPlayerHealth::SetHealth`: the plate behind the cross, white and growing with overheal, red below 49 %. */
export function bonusImage(
  h: HealthReading,
  image: Props | undefined,
  block: Props | undefined,
  scale: number,
): Over | undefined {
  const death = block?.num('healthdeathwarning', 0.49) ?? 0.49;
  let grow: number;
  let color: string;
  if (h.health <= 0) return undefined;
  if (h.health > h.maxHealth) {
    grow = Math.min((h.health - h.maxHealth) / Math.max(1, h.maxBuffed - h.maxHealth), 1);
    color = '255 255 255 255';
  } else if (h.health < h.maxHealth * death) {
    const at = h.maxHealth * death;
    grow = (at - h.health) / at;
    color = block?.get('healthdeathwarningcolor') ?? 'HUDDeathWarning';
  } else return undefined;
  if (!image) return { drawcolor: color };
  // The game grows it in real pixels, whatever the resolution.
  const by = Math.round(grow * (block?.num('healthbonusposadj', 25) ?? 25)) / scale;
  return {
    drawcolor: color,
    xpos: moveLeft(image.get('xpos') ?? '0', by),
    ypos: moveLeft(image.get('ypos') ?? '0', by),
    wide: String(image.num('wide', 0) + 2 * by),
    tall: String(image.num('tall', 0) + 2 * by),
  };
}

const crossOf = (h: HealthReading, block: Props | undefined): Over => {
  if (h.health <= 0) return { image: '../hud/health_dead', scaleimage: '1' };
  const low = h.health < h.maxHealth * (block?.num('healthdeathwarning', 0.49) ?? 0.49);
  return {
    image: '../hud/health_color',
    scaleimage: '1',
    [FILL_KEY]: String(Math.max(0, Math.min(1, h.health / Math.max(1, h.maxHealth)))),
    ...(low ? { drawcolor: block?.get('healthdeathwarningcolor') ?? 'HUDDeathWarning' } : {}),
  };
};

/** What the code sets on the parts of a health panel. */
export function healthPanel(
  h: HealthReading,
  block: Props | undefined,
  n: string,
  bonus: Props | undefined,
  screen: { w: number; h: number } | undefined,
): Over | undefined {
  if (n === 'playerstatushealthimage') return crossOf(h, block);
  if (n === 'playerstatushealthvalue') return { labeltext: h.health > 0 ? String(h.health) : '' };
  if (n === 'playerstatushealthbonusimage') return bonusImage(h, bonus, block, (screen?.h ?? 480) / 480);
  return undefined;
}

/** The buffs above the health cross, in the game's order; of one kind (a resistance) only the first shows. */
const BUFFS: readonly { cond: number; panel: string; kind: string; image: string }[] = [
  { cond: TF_COND.MEDIGUN_UBER_BULLET_RESIST, panel: 'playerstatus_medicuberbulletresistimage', kind: 'bullet', image: '../HUD/defense_buff_bullet_' },
  { cond: TF_COND.MEDIGUN_UBER_BLAST_RESIST, panel: 'playerstatus_medicuberblastresistimage', kind: 'blast', image: '../HUD/defense_buff_explosion_' },
  { cond: TF_COND.MEDIGUN_UBER_FIRE_RESIST, panel: 'playerstatus_medicuberfireresistimage', kind: 'fire', image: '../HUD/defense_buff_fire_' },
  { cond: TF_COND.MEDIGUN_SMALL_BULLET_RESIST, panel: 'playerstatus_medicsmallbulletresistimage', kind: 'bullet', image: '../HUD/defense_buff_bullet_' },
  { cond: TF_COND.MEDIGUN_SMALL_BLAST_RESIST, panel: 'playerstatus_medicsmallblastresistimage', kind: 'blast', image: '../HUD/defense_buff_explosion_' },
  { cond: TF_COND.MEDIGUN_SMALL_FIRE_RESIST, panel: 'playerstatus_medicsmallfireresistimage', kind: 'fire', image: '../HUD/defense_buff_fire_' },
  { cond: TF_COND.OFFENSEBUFF, panel: 'playerstatus_soldieroffensebuff', kind: 'offense', image: '../Effects/soldier_buff_offense_' },
  { cond: TF_COND.DEFENSEBUFF, panel: 'playerstatus_soldierdefensebuff', kind: 'defense', image: '../Effects/soldier_buff_defense_' },
  { cond: TF_COND.REGENONDAMAGEBUFF, panel: 'playerstatus_soldierhealonhitbuff', kind: 'healonhit', image: '../Effects/soldier_buff_healonhit_' },
  { cond: TF_COND.PARACHUTE_ACTIVE, panel: 'playerstatus_parachute', kind: 'parachute', image: '../HUD/hud_parachute_active' },
];

const wrap = (n: number) => n & 255;
/** The debuffs after them, each with its flashing colour. */
const DEBUFFS: readonly { cond: number; panel: string; color: (f: number) => string }[] = [
  { cond: TF_COND.BLEEDING, panel: 'playerstatusbleedimage', color: (f) => `${f} 0 0 255` },
  { cond: TF_COND.MAD_MILK, panel: 'playerstatusmilkimage', color: (f) => `${f} ${f} ${f} 255` },
  { cond: TF_COND.MARKEDFORDEATH, panel: 'playerstatusmarkedfordeathimage', color: (f) => `${255 - f} ${245 - f} ${245 - f} 255` },
  { cond: TF_COND.MARKEDFORDEATH_SILENT, panel: 'playerstatusmarkedfordeathsilentimage', color: (f) => `${wrap(125 - f)} ${255 - f} ${255 - f} 255` },
  { cond: TF_COND.STUNNED, panel: 'playerstatusslowed', color: (f) => `${f} ${f} 0 255` },
  { cond: TF_COND.GAS, panel: 'playerstatusgasimage', color: (f) => `${f} ${f} ${f} 255` },
];

/** The conditions of a state that carries only the plain flags (a test, an older recording). */
function activeOf(local: HudLocalPlayer): readonly number[] {
  const c = local.conditions;
  if (c.active) return c.active;
  const out: number[] = [];
  if (c.bleeding) out.push(TF_COND.BLEEDING);
  if (c.milked) out.push(TF_COND.MAD_MILK);
  if (c.markedForDeath) out.push(TF_COND.MARKEDFORDEATH);
  if (c.stunned) out.push(TF_COND.STUNNED);
  return out;
}

/** The icons showing now, left to right: 100 real pixels apart, from 25 past the cross's own corner. */
export function statusIcons(local: HudLocalPlayer, now: number, still = false): { panel: string; over: Over }[] {
  const on = new Set(activeOf(local));
  if (!on.size) return [];
  const fade = 160 + (still ? 4 : Math.floor(now * 10) % 5) * 10;
  const team = local.team === TF_TEAM_BLUE ? 'blue' : 'red';
  const kinds = new Set<string>();
  const out: { panel: string; over: Over }[] = [];
  for (const b of BUFFS) {
    if (!on.has(b.cond) || kinds.has(b.kind)) continue;
    kinds.add(b.kind);
    out.push({
      panel: b.panel,
      over: { image: b.image.endsWith('_') ? b.image + team : b.image, scaleimage: '1', drawcolor: `255 255 255 ${fade}` },
    });
  }
  for (const d of DEBUFFS) if (on.has(d.cond)) out.push({ panel: d.panel, over: { drawcolor: d.color(fade) } });
  return out;
}

const CLASS_IMAGE: Readonly<Record<number, string>> = {
  1: 'scout',
  2: 'sniper',
  3: 'soldier',
  4: 'demo',
  5: 'medic',
  6: 'heavy',
  7: 'pyro',
  8: 'spy',
  9: 'engi',
};

/** `CTFClassImage::SetClass`: the portrait, a Spy's fading with his cloak and wearing his disguise. */
export function classImage(local: HudLocalPlayer): string | undefined {
  const c = local.conditions;
  if (local.cls !== TF_CLASS_SPY) return undefined;
  const invis = c.invis ?? 0;
  const cloak = invis > 0.9 ? '_cloak' : invis > 0.1 ? '_halfcloak' : '';
  const cls = c.disguised ? c.disguiseClass : local.cls;
  const team = c.disguised ? c.disguiseTeam : local.team;
  if (!c.disguised && !cloak) return undefined;
  return `../hud/class_${CLASS_IMAGE[cls] ?? 'spy'}${team === TF_TEAM_BLUE ? 'blue' : 'red'}${cloak}`;
}

/** Drawn while the Medi Gun or the melee weapon is out; not with the syringe gun. */
export const showsCharge = (local: HudLocalPlayer): boolean => local.cls === TF_CLASS_MEDIC && local.activeSlot !== 0;

const RESIST = ['bullet', 'explosion', 'fire'];

export function playerBindings(state: HudState, source: SceneSource | undefined, screen: { w: number; h: number } | undefined, still = false) {
  const local = state.local;
  const scale = (screen?.h ?? 480) / 480;
  const icons = local?.alive ? statusIcons(local, state.now, still) : [];
  const vaccinator = local?.meters.medigunType === 3;
  const props = (file: string, name: string) => (source ? fileProps(source, file, name) : undefined);

  function own(): HealthReading | undefined {
    if (!local) return undefined;
    return { health: local.alive ? local.health : 0, maxHealth: local.maxHealth, maxBuffed: local.maxBuffedHealth };
  }
  /** Which health a health panel shows, by the file it is loaded into (or the player's own). */
  function health(file: string, host: string): { h: HealthReading; block: Props | undefined } | undefined {
    if (file === HEALTH_FILE) {
      const h = own();
      return h && { h, block: props(HEALTH_FILE, 'HudPlayerHealth') };
    }
    const d = local?.conditions.disguise;
    if (host === DISGUISE_FILE && d)
      return {
        h: { health: d.health, maxHealth: d.maxHealth, maxBuffed: Math.floor((d.maxHealth * 1.5) / 5) * 5 },
        block: props(DISGUISE_FILE, 'SpectatorGUIHealth'),
      };
    return undefined;
  }

  return {
    health,
    gate(file: string, n: string, host = file): boolean | undefined {
      const reading = health(file, host);
      if (reading) {
        const { h, block } = reading;
        if (n === 'playerstatushealthbonusimage') return !!bonusImage(h, undefined, block, scale);
        if (n === 'playerstatushealthimagebg') return h.health > 0;
        if (n === 'buildingstatushealthimagebg') return h.health > 0 && !!h.building;
      }
      if (file === HEALTH_FILE) {
        // The icons are all "visible" in the file; the game shows the ones that apply.
        const icon = n.startsWith('playerstatus') && !n.startsWith('playerstatushealth') && n !== 'playerstatusmaxhealthvalue';
        return icon ? icons.some((i) => i.panel === n) : undefined;
      }
      if (file === CLASS_FILE) {
        const spy = local?.cls === TF_CLASS_SPY;
        if (n === 'playerstatusspyimage') return spy && !!local?.conditions.disguised;
        // Seen only while an animation gives it an alpha.
        if (n === 'playerstatusspyoutlineimage') return spy && !still;
        // The 3D class model is an option (cl_hud_playerclass_use_playermodel), not drawn here; the name of the
        // weapon in hand shows only for one picked up from another player.
        if (n === 'classmodelpanel' || n === 'classmodelpanelbg' || n === 'carryingweapon') return false;
      }
      if (file === AMMO_FILE && n === 'hudweaponlowammoimage') return !!local && isLowAmmo(local.ammo);
      if (file === MEDIC_FILE) {
        if (n === 'chargelabel' || n === 'chargemeter') return !vaccinator;
        if (n === 'individualchargeslabel' || /^chargemeter[1-4]$/.test(n)) return vaccinator;
        if (n === 'resisticon') return vaccinator && local?.activeSlot === 1;
      }
      return undefined;
    },
    progress(file: string, n: string): number | undefined {
      if (file !== MEDIC_FILE || !local) return undefined;
      const charge = local.meters.uber ?? 0;
      const chunk = /^chargemeter([1-4])$/.exec(n);
      return chunk ? Math.max(0, Math.min(1, charge * 4 - (Number(chunk[1]) - 1))) : charge;
    },
    overrides(file: string, n: string, host = file): Over | undefined {
      const reading = health(file, host);
      if (reading) {
        const over = healthPanel(reading.h, reading.block, n, props(file, 'PlayerStatusHealthBonusImage'), screen);
        if (over) return over;
      }
      if (file === HEALTH_FILE) {
        const i = icons.findIndex((x) => x.panel === n);
        if (i < 0) return undefined;
        const cross = props(HEALTH_FILE, 'PlayerStatusHealthImage');
        const x = cross && moveLeft(cross.get('xpos') ?? '0', -(25 + 100 * i) / scale);
        return { ...icons[i].over, ...(x ? { xpos: x } : {}) };
      }
      if (file === CLASS_FILE && local) {
        if (n === 'playerstatusclassimage') {
          const image = classImage(local);
          return image ? { controlname: 'ImagePanel', image, scaleimage: '1' } : undefined;
        }
        // Both start clear; the disguise animations fade them in.
        if (!still && (n === 'playerstatusspyimage' || n === 'playerstatusspyoutlineimage')) return { alpha: '0' };
      }
      if (file === DISGUISE_FILE && n === 'disguisestatusbg') {
        // CTFImagePanel::SetBGTeam with the disguise's team.
        const p = props(DISGUISE_FILE, 'DisguiseStatusBG');
        const image = p?.get(`teambg_${local?.conditions.disguiseTeam}`);
        return image ? { image, teambg_2: image, teambg_3: image } : undefined;
      }
      if (file === AMMO_FILE && n === 'hudweaponlowammoimage' && local && isLowAmmo(local.ammo)) {
        const p = props(AMMO_FILE, 'HudWeaponLowAmmoImage');
        if (!p) return undefined;
        const at = lowAmmoLimit(local.ammo);
        const by = Math.round(((at - ammoTotal(local.ammo)) / at) * LOW_AMMO_GROW) / scale;
        return {
          xpos: moveLeft(p.get('xpos') ?? '0', by),
          ypos: moveLeft(p.get('ypos') ?? '0', by),
          wide: String(p.num('wide', 0) + 2 * by),
          tall: String(p.num('tall', 0) + 2 * by),
        };
      }
      if (file === MEDIC_FILE && vaccinator && local) {
        const chunk = /^chargemeter([1-4])$/.exec(n);
        if (chunk) {
          const full = local.meters.uberDeployed || (local.meters.uber ?? 0) * 4 >= Number(chunk[1]);
          const color = full ? '255 255 255 255' : '190 190 190 255';
          return { fgcolor: color, fgcolor_override: color };
        }
        // The game shows a BLU Medic the red shield and the other way round.
        if (n === 'resisticon')
          return {
            xpos: '0',
            ypos: '0',
            image: `../HUD/defense_buff_${RESIST[local.meters.resistType ?? 0] ?? 'bullet'}_${local.team === TF_TEAM_BLUE ? 'red' : 'blue'}`,
          };
      }
      return undefined;
    },
    vars(file: string): ReadonlyMap<string, string> | undefined {
      if (!local) return undefined;
      if (file === HEALTH_FILE) {
        const h = local.alive ? local.health : 0;
        return new Map([
          ['health', h > 0 ? String(h) : ''],
          ['maxhealth', h > 0 && local.maxHealth - h >= 5 ? String(local.maxHealth) : ''],
        ]);
      }
      if (file === MEDIC_FILE) {
        const uber = local.meters.uber ?? 0;
        return new Map([
          ['charge', String(Math.floor(uber * 100 + 1e-6))],
          ['charge_count', String(Math.floor(uber * 4 + 1e-6))],
        ]);
      }
      const d = local.conditions.disguise;
      if (file === DISGUISE_FILE && d)
        return new Map([
          ['disguisename', d.name],
          ['weaponname', d.weaponName],
        ]);
      return undefined;
    },
  };
}
