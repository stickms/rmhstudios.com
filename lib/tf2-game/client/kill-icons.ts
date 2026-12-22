/**
 * Which kill-feed icon a death gets: the name `player_death` carries (`CTFGameRules::GetKillingWeaponName`)
 * and what the feed changes it to (`CTFHudDeathNotice::OnGameEvent`). Names are those of
 * `scripts/mod_textures.txt` without their `d_` / `dneg_` prefix.
 */

import { DMG, TF_DMG_CUSTOM as C } from '../data/damage';

/** The feed's icon when a name has none of its own (`d_skull_tf`). */
export const SKULL_ICON = 'skull_tf';

/** The projectile's own name, for launchers: the inflictor is the rocket or the bomb, not the weapon. */
const BY_SCRIPT: Readonly<Record<string, string>> = {
  rocketlauncher: 'tf_projectile_rocket',
  grenadelauncher: 'tf_projectile_pipe',
  pipebomblauncher: 'tf_projectile_pipe_remote',
  shotgun: 'shotgun_primary',
  obj_minisentrygun: 'obj_minisentry',
};

/** `item_iconname` of the unlocks that have an icon of their own, by item definition. */
const BY_ITEM: Readonly<Record<number, string>> = {
  36: 'blutsauger',
  37: 'ubersaw',
  38: 'axtinguisher',
  39: 'flaregun',
  40: 'backburner',
  41: 'natascha',
  43: 'gloves',
  44: 'sandman',
  45: 'force_a_nature',
  56: 'huntsman',
  61: 'ambassador',
  127: 'rocketlauncher_directhit',
  128: 'pickaxe',
  130: 'sticky_resistance',
  131: 'demoshield',
  132: 'sword',
  141: 'frontier_kill',
  142: 'robot_arm_kill',
  153: 'sledgehammer',
  154: 'paintrain',
  155: 'southern_comfort_kill',
  171: 'tribalkukri',
  172: 'battleaxe',
  173: 'battleneedle',
  214: 'powerjack',
  215: 'degreaser',
  220: 'shortstop',
  221: 'holymackerel',
  224: 'letranger',
  225: 'eternal_reward',
  228: 'blackbox',
  230: 'sydney_sleeper',
  232: 'bushwacka',
  239: 'gloves_running_urgently',
  264: 'fryingpan',
  266: 'headtaker',
  304: 'amputator',
  305: 'crusaders_crossbow',
  307: 'ullapool_caber',
  308: 'loch_n_load',
  310: 'warrior_spirit',
  312: 'brass_beast',
  317: 'candy_cane',
  325: 'boston_basher',
  326: 'back_scratcher',
  327: 'claidheamohmor',
  329: 'wrench_jag',
  331: 'steel_fists',
  348: 'lava_axe',
  349: 'lava_bat',
  351: 'detonator',
  355: 'warfan',
  356: 'kunai',
  357: 'demokatana',
  401: 'shahanshah',
  402: 'bazaar_bargain',
  404: 'persian_persuader',
  406: 'splendid_screen',
  412: 'proto_syringe',
  413: 'solemn_vow',
  414: 'liberty_launcher',
  415: 'reserve_shooter',
  416: 'market_gardener',
  423: 'saxxy',
  424: 'tomislav',
  425: 'family_business',
  426: 'eviction_notice',
  441: 'cow_mangler',
  442: 'righteous_bison',
  444: 'mantreads',
  447: 'disciplinary_action',
  448: 'soda_popper',
  449: 'the_winger',
  450: 'atomizer',
  452: 'scout_sword',
  457: 'mailbox',
  460: 'enforcer',
  461: 'big_earner',
  466: 'the_maul',
  474: 'nonnonviolent_protest',
  482: 'nessieclub',
  513: 'quake_rl',
  525: 'diamondback',
  526: 'machina',
  527: 'widowmaker',
  528: 'short_circuit',
  572: 'unarmed_combat',
  574: 'voodoo_pin',
  587: 'apocofists',
  588: 'pomson',
  589: 'eureka_effect',
  593: 'thirddegree',
  594: 'phlogistinator',
  595: 'manmelter',
  609: 'scotland_shard',
  638: 'sharp_dresser',
  648: 'wrap_assassin',
  649: 'spy_cicle',
  656: 'holiday_punch',
  727: 'black_rose',
  730: 'dumpster_device',
  739: 'lollichop',
  740: 'scorch_shot',
  741: 'rainblower',
  751: 'pro_smg',
  752: 'pro_rifle',
  772: 'pep_brawlerblaster',
  773: 'pep_pistol',
  811: 'long_heatmaker',
  812: 'guillotine',
  813: 'annihilator',
  880: 'freedom_staff',
  954: 'memory_maker',
  996: 'loose_cannon_explosion',
  997: 'rescue_ranger',
  1013: 'ham_shank',
  1071: 'golden_fryingpan',
  1098: 'the_classic',
  1099: 'tide_turner',
  1100: 'bread_bite',
  1103: 'back_scatter',
  1104: 'airstrike',
  1123: 'necro_smasher',
  1127: 'crossing_guard',
  1150: 'quickiebomb_launcher',
  1151: 'iron_bomber',
  1153: 'panic_attack',
  1178: 'dragons_fury',
  1181: 'hot_hand',
};

/** `GetKillingWeaponName`'s kills that name something other than the weapon. */
const BY_CUSTOM: Readonly<Record<number, string>> = {
  [C.TF_DMG_CUSTOM_TAUNTATK_HADOUKEN]: 'taunt_pyro',
  [C.TF_DMG_CUSTOM_TAUNTATK_HIGH_NOON]: 'taunt_heavy',
  [C.TF_DMG_CUSTOM_TAUNTATK_GRAND_SLAM]: 'taunt_scout',
  [C.TF_DMG_CUSTOM_TAUNTATK_FENCING]: 'taunt_spy',
  [C.TF_DMG_CUSTOM_TAUNTATK_ARROW_STAB]: 'taunt_sniper',
  [C.TF_DMG_CUSTOM_TAUNTATK_GRENADE]: 'taunt_soldier',
  [C.TF_DMG_CUSTOM_TAUNTATK_BARBARIAN_SWING]: 'taunt_demoman',
  [C.TF_DMG_CUSTOM_TAUNTATK_UBERSLICE]: 'taunt_medic',
  [C.TF_DMG_CUSTOM_TAUNTATK_ENGINEER_GUITAR_SMASH]: 'taunt_guitar_kill',
  [C.TF_DMG_CUSTOM_TAUNTATK_ENGINEER_ARM_KILL]: 'robot_arm_blender_kill',
  [C.TF_DMG_CUSTOM_TAUNTATK_ARMAGEDDON]: 'armageddon',
  [C.TF_DMG_CUSTOM_TAUNTATK_GASBLAST]: 'gas_blast',
  [C.TF_DMG_CUSTOM_COMBO_PUNCH]: 'robot_arm_combo_kill',
  [C.TF_DMG_CUSTOM_TELEFRAG]: 'telefrag',
  [C.TF_DMG_CUSTOM_BASEBALL]: 'ball',
  [C.TF_DMG_CUSTOM_BLEEDING]: 'bleed_kill',
  [C.TF_DMG_CUSTOM_PICKAXE]: 'pickaxe',
  [C.TF_DMG_CUSTOM_CARRIED_BUILDING]: 'building_carried_destroyed',
  [C.TF_DMG_CUSTOM_PLAYER_SENTRY]: 'wrangler_kill',
  [C.TF_DMG_CUSTOM_BOOTS_STOMP]: 'mantreads',
  [C.TF_DMG_CUSTOM_STICKBOMB_EXPLOSION]: 'ullapool_caber_explosion',
  [C.TF_DMG_CUSTOM_CANNONBALL_PUSH]: 'loose_cannon_impact',
  [C.TF_DMG_CUSTOM_DRAGONS_FURY_BONUS_BURNING]: 'dragons_fury_bonus',
};

export interface KillIconInput {
  /** The death event's `weapon`. */
  weapon: string;
  weaponDefIndex: number;
  customKill: number;
  damageType: number;
  /** Nobody else is credited. */
  selfInflicted: boolean;
}

export function killIconName(k: KillIconInput): string {
  const script = k.weapon.toLowerCase().replace(/^(?:tf_weapon_|npc_|func_)/, '');
  const building = script.startsWith('obj_');
  let icon =
    BY_CUSTOM[k.customKill] ?? (building ? undefined : BY_ITEM[k.weaponDefIndex]) ?? BY_SCRIPT[script] ?? script;
  if (k.selfInflicted && k.damageType & DMG.DMG_VEHICLE && !(k.damageType & DMG.DMG_FALL)) icon = 'vehicle';
  if (k.selfInflicted && script === 'tracktrain') icon = 'vehicle';
  switch (k.customKill) {
    case C.TF_DMG_CUSTOM_BACKSTAB:
      icon = icon === 'sharp_dresser' ? 'sharp_dresser_backstab' : 'backstab';
      break;
    case C.TF_DMG_CUSTOM_HEADSHOT:
    case C.TF_DMG_CUSTOM_HEADSHOT_DECAPITATION:
      icon = icon === 'ambassador' || icon === 'huntsman' ? `${icon}_headshot` : 'headshot';
      break;
    case C.TF_DMG_CUSTOM_BURNING:
      if (k.selfInflicted) icon = 'firedeath';
      break;
    case C.TF_DMG_CUSTOM_BURNING_ARROW:
      icon = 'huntsman_burning';
      break;
    case C.TF_DMG_CUSTOM_FLYINGBURN:
      icon = 'huntsman_flyingburn';
      break;
    case C.TF_DMG_CUSTOM_PUMPKIN_BOMB:
      icon = 'pumpkindeath';
      break;
    default:
      break;
  }
  if (k.damageType & DMG.DMG_NERVEGAS) icon = 'saw_kill';
  return icon || 'world';
}

/** The words a death puts beside its icon, as a `#Token`, or none. */
export function killInfoToken(k: KillIconInput & { assisted: boolean }): string | undefined {
  if (k.customKill === C.TF_DMG_CUSTOM_SUICIDE)
    return k.selfInflicted
      ? '#DeathMsg_Suicide'
      : k.assisted
        ? '#DeathMsg_AssistedSuicide_Multiple'
        : '#DeathMsg_AssistedSuicide';
  if (k.selfInflicted && k.damageType & DMG.DMG_FALL && k.customKill !== C.TF_DMG_CUSTOM_BURNING)
    return '#DeathMsg_Fall';
  return undefined;
}
