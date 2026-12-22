/**
 * The HUD's per-frame snapshot: everything the in-game UI of the three games
 * draws, as plain data. The client loop builds one of these (from the
 * snapshot client and the event stream for TF2, from the single-player world
 * for Half-Life 2 and Portal — `hud-adapter.ts`) and hands it to the HUD
 * store (`hud-store.ts`); the React HUD in `components/tf2-game/` only reads it.
 *
 * Nothing here knows about React, the DOM or the network, so the adapters are
 * unit-tested against synthetic records and the HUD preview renders sample
 * states without a running game.
 *
 * Conventions: times are seconds; `*At` fields are client clock seconds
 * (`HudState.now` is the same clock), `*In` fields are seconds remaining;
 * fractions are 0…1; teams are TEAM_* numbers (core/constants.ts: 2 RED,
 * 3 BLU); classes are ETFClass (1 Scout … 9 Engineer).
 */

import type { ScoreStat } from '../net/protocol';

export type HudGame = 'tf2' | 'hl2' | 'portal' | 'csgo';

/** Which ammo display a weapon uses (CTFHudWeaponAmmo). */
export type HudAmmoKind = 'clip' | 'reserve-only' | 'none';

export interface HudWeaponSlot {
  /** Loadout slot (0 primary, 1 secondary, 2 melee, 3/4 PDAs, 5 building). */
  slot: number;
  defindex: number;
  /** English item name from the game data (the HUD may localize by defindex). */
  name: string;
  active: boolean;
  /** Nothing left to fire (`!CanBeSelected`). */
  empty?: boolean;
}

/** `CHudWeaponSelection`: the row of weapons while one is being chosen. */
export interface HudWeaponSelection {
  /** Loadout slot (0-based) of the marked one. */
  selected: number;
  weapons: HudWeaponSlot[];
  /** Running through the row by itself after a change of class: no numbers. */
  demo: boolean;
}

export interface HudAmmo {
  kind: HudAmmoKind;
  /** Rounds in the clip, −1 when the weapon has none. */
  clip: number;
  maxClip: number;
  /** Reserve of the weapon's ammo type. */
  reserve: number;
  maxReserve: number;
  reloading: boolean;
}

/** Charge meters; null when the local player's loadout has no such meter. */
export interface HudMeters {
  /** Medi Gun ÜberCharge 0…1. */
  uber: number | null;
  /** The über is being deployed (draining). */
  uberDeployed: boolean;
  /** Sniper Rifle charge 0…1 (charged damage / 150). */
  sniperCharge: number | null;
  /** Invisibility Watch cloak 0…1. */
  cloak: number | null;
  /** Stickybomb launcher charge 0…1 while holding attack. */
  stickyCharge: number | null;
  /** Stickybombs out, and the cap (8). */
  stickyCount: number | null;
  stickyMax: number;
  /** Minigun spin-up, 0 idle … 1 spinning. */
  minigunSpin: number | null;
  /**
   * Unlock item meters (CHudItemEffectMeter and kin), the loadout's in priority order: the jar /
   * drink / lunch box recharge, rage, hype, the shield charge, heads, revenge crits, the bow's draw …
   */
  items: HudItemMeter[];
  /** A Demoman wears a shield (`IsShieldEquipped`): the pipes panel shows its charge. */
  shieldEquipped?: boolean;
  /** The active weapon's charge-up (`ITFChargeUpWeapon`: the stickybomb launcher, the Loose Cannon), 0…1; absent with any other. */
  chargeUp?: number | null;
  /** The medigun's charge type (`set_charge_type`: 0 stock, 1 Kritzkrieg, 2 Quick-Fix, 3 Vaccinator). */
  medigunType?: number;
  /** The Vaccinator's selected resistance (0 bullet, 1 blast, 2 fire). */
  resistType?: number;
  /** The entity a medigun heals, -1 for none. */
  healTarget?: number;
}

/** One unlock item meter. */
export interface HudItemMeter {
  /**
   * What it measures; `client/custom-hud/item-meter-panels.ts` picks the panel file by it: cloak, ball, jarate,
   * bonk (the drinks, Mad Milk), cleaver, sandvich, razorback, gas-passer, buff-banner, phlog, focus, crikey,
   * sodapopper, eyelander, airstrike, bazaar, organs, spycicle, crits, revolver, mangler, raygun, pomson,
   * killstreak, rocketpack; and with panels of their own, huntsman (the bow) and shield.
   */
  kind: string;
  /** The SDK's label token (GetEffectLabelText). */
  label: string;
  /** 0…1 (full: ready). */
  value: number;
  /** A count instead of / as well as the bar (heads, crits). */
  count?: number;
  /** The count reads as a percentage (`ShowPercentSymbol`). */
  percent?: boolean;
  /** The bar flashes red (`ShouldFlash`: rage, hype or focus full or draining). */
  flash?: boolean;
  /** Fully recharged plays a sound (`ShouldBeep`). */
  beep?: boolean;
  /** `GetProgressBarColor` when it is not white, "r g b a". */
  color?: string;
}

export interface HudConditions {
  burning: boolean;
  bleeding: boolean;
  ubered: boolean;
  critBoosted: boolean;
  miniCritBoosted: boolean;
  cloaked: boolean;
  disguised: boolean;
  disguising: boolean;
  /** TEAM_* and ETFClass of the disguise (0 when not disguised). */
  disguiseTeam: number;
  disguiseClass: number;
  zoomed: boolean;
  taunting: boolean;
  jarated: boolean;
  milked: boolean;
  markedForDeath: boolean;
  overhealed: boolean;
  stunned: boolean;
  /** The TF_COND_* in effect, of those the HUD shows (status icons, screen overlays). */
  active?: readonly number[];
  /** How invisible the Spy is, 0…1 (`GetPercentInvisible`). */
  invis?: number;
  /** Who a disguised Spy reads as (the disguise panel). */
  disguise?: HudDisguise | null;
}

/** `CDisguiseStatus`: the disguise's name, health and weapon. */
export interface HudDisguise {
  name: string;
  health: number;
  maxHealth: number;
  weaponName: string;
}

export type HudBuildingKind = 'sentry' | 'dispenser' | 'entrance' | 'exit';

export interface HudBuilding {
  kind: HudBuildingKind;
  exists: boolean;
  level: number;
  health: number;
  maxHealth: number;
  /** Construction 0…1 (1 when built). */
  buildProgress: number;
  building: boolean;
  /** Upgrade metal so far / needed (200 per level). */
  upgradeMetal: number;
  upgradeMetalRequired: number;
  sapped: boolean;
  disabled: boolean;
  carried: boolean;
  /** Sentry. */
  shells: number;
  maxShells: number;
  rockets: number;
  maxRockets: number;
  kills: number;
  /** Dispenser metal. */
  metal: number;
  /** Teleporter recharge 0…1, ready, linked. */
  charge: number;
  ready: boolean;
  linked: boolean;
  /** Teleporter: TELEPORTER_STATE_RECHARGING, and how often it was used. */
  recharging?: boolean;
  timesUsed?: number;
  /** Sentry assists (the kills are `kills`). */
  assists?: number;
  /** `IsMiniBuilding`: no level badge. */
  mini?: boolean;
}

/** The Spy's sapper panel: the building it sits on, and its own health (0…1). */
export interface HudSapper {
  kind: HudBuildingKind;
  level: number;
  health: number;
  maxHealth: number;
  own: number;
}

export interface HudEngineer {
  metal: number;
  maxMetal: number;
  sentry: HudBuilding;
  dispenser: HudBuilding;
  entrance: HudBuilding;
  exit: HudBuilding;
}

/** Who the camera follows while dead or spectating. */
export interface HudSpectatorTarget {
  /** Through his eyes, not from behind. */
  inEye?: boolean;
  id: number;
  name: string;
  team: number;
  cls: number;
  health: number;
  maxHealth: number;
}

/** Who the crosshair is on (TF2's `CMainTargetID`). */
export interface HudTarget extends HudSpectatorTarget {
  /** A Medic's ÜberCharge, 0…1; null for anyone else. */
  uber: number | null;
  /** Overheal cap (1.5 × max when left out). */
  maxBuffed?: number;
  /** A disguised friendly Spy: what he is disguised as. */
  disguisedAs?: { cls: number; enemy: boolean };
  /** A building instead of a player (`name` is its builder). */
  object?: HudTargetObject;
  /** Why the second target ID is up: the player heals them, or they heal the player. */
  heals?: 'target' | 'healer';
  /** Where the health icon over the target's head is, 0…1 across and down; null off screen. */
  head?: { x: number; y: number } | null;
}

export interface HudTargetObject {
  kind: HudBuildingKind;
  level: number;
  upgradeMetal: number;
  upgradeMetalRequired: number;
}

/** One robot type of a wave (the wave bar's icons, `CWaveStatusPanel`). */
export interface HudMvmEnemy {
  /** `hud/leaderboard_class_<icon>`. */
  icon: string;
  count: number;
  kind: 'normal' | 'miniboss' | 'support' | 'mission';
  /** Always crits: the icon has the crit background. */
  crit?: boolean;
  /** Support that runs out: its icon stays up during the wave while some of it is alive (`active`). */
  limited?: boolean;
  active?: boolean;
}

/** Between waves, a wave under way, and the summary after it. */
export type HudMvmPhase = 'setup' | 'wave' | 'tank' | 'complete';

/** Mann vs. Machine's part of the HUD. */
export interface HudMvm {
  phase: HudMvmPhase;
  /** 1-based, and how many the mission has. */
  wave: number;
  waves: number;
  enemies: HudMvmEnemy[];
  /** Robots left in the wave and at its start, without support. */
  remaining: number;
  total: number;
  /** The player's credits, and the credits lying about. */
  credits: number;
  worldCredits: number;
  /** Seconds until the wave starts, or null while one runs. */
  startsIn: number | null;
  /** Tanks in play: health 0…1. */
  bosses: { icon: string; health: number }[];
  /** Where the bomb is while a wave runs, like a flag's `bearing`. */
  bombBearing?: number;
  /** False while it lies on the ground; true when not said. */
  bombCarried?: boolean;
  /** It is close to the hatch (`GetMannVsMachineAlarmStatus`). */
  bombAlarm?: boolean;
  /** The carrier's upgrades: how many it has, and the way to the next, 0…1. */
  bombLevel?: number;
  bombUpgrade?: number;
  /** Credits of this wave that were left to disappear. */
  missed?: number;
  /** Seconds since Spies came in, for the light that warns of them. */
  spiesAge?: number | null;
  /** The wave-complete card; `age` is seconds since it came up. */
  summary: { collected: number; missed: number; bonus: number; age: number } | null;
}

export interface HudLocalPlayer {
  id: number;
  name: string;
  team: number;
  /** 0 before a class is picked. */
  cls: number;
  /** The class picked for the next spawn. */
  desiredCls?: number;
  alive: boolean;
  health: number;
  maxHealth: number;
  /** Overheal cap (1.5 × max, rounded down to 5). */
  maxBuffedHealth: number;
  ammo: HudAmmo;
  activeSlot: number;
  activeWeapon: HudWeaponSlot | null;
  slots: HudWeaponSlot[];
  meters: HudMeters;
  conditions: HudConditions;
  engineer: HudEngineer | null;
  /** The Spy's sapper while one of his is placed. */
  sapper?: HudSapper | null;
  /** Seconds until respawn while dead, null when alive or not scheduled. */
  respawnIn: number | null;
  spectating: HudSpectatorTarget | null;
  /** What is equipped (sim/items/loadout.ts encodeItems; '' before the first spawn). */
  items?: string;
  /** A loadout chosen for this class waits for the next respawn or resupply. */
  loadoutPending?: boolean;
  /** The control point whose capture area he stands in, -1 for none. */
  capArea?: number;
  /** In the team's own respawn room: a new loadout goes on at once. */
  inSpawnRoom?: boolean;
}

/** The answer to the last loadout the player equipped (a `loadout` event). */
export interface HudLoadoutAnswer {
  /** TF_CLASS_* it was for. */
  cls: number;
  status: 'applied' | 'pending' | 'refused';
  reason?: string;
  /** Client clock time it arrived. */
  at: number;
}

export type HudMode = 'ctf' | 'cp' | 'cp_ad' | 'koth' | 'pl' | 'arena' | '';

export type HudRoundState = 'pregame' | 'preround' | 'running' | 'team_win' | 'stalemate' | 'game_over' | 'other';

export interface HudTimer {
  /** Seconds left (never negative). */
  remaining: number;
  setup: boolean;
  paused: boolean;
  overtime: boolean;
  /** Seconds the timer counts from, for the progress ring (0 when unknown). */
  length: number;
  /** Which timer entity it is: another one's time is not time added. */
  id?: number;
}

export interface HudKothTimers {
  red: number;
  blue: number;
  /** The team whose clock is running (0 for none). */
  active: number;
  redLength?: number;
  blueLength?: number;
  overtime?: boolean;
}

export interface HudControlPoint {
  index: number;
  name: string;
  owner: number;
  /** Team currently capturing (0 for none). */
  cappingTeam: number;
  /** Capture progress of `cappingTeam`, 0…1. */
  progress: number;
  /** Players of the capping team on the point. */
  cappers: number;
  requiredCappers: number;
  locked: boolean;
  blocked: boolean;
  /** Seconds until it unlocks (null when not counting). */
  unlocksIn: number | null;
  /** Payload: place along the track, 0…1; null for ordinary points. */
  trackPosition: number | null;
  /** The owner's icon and the letter over it, as material paths (`team_icon_*`, `team_overlay_*`). */
  icon?: string;
  overlay?: string;
  /** Teams that may ever take it (`TeamCanCapPoint`). */
  canCapRed?: boolean;
  canCapBlue?: boolean;
  /** Teams that have the points before it (`TeamMayCapturePoint`); they may when not said. */
  mayCapRed?: boolean;
  mayCapBlue?: boolean;
  /** Payload races: whose track it is on, 0 RED's, 1 BLU's. */
  group?: number;
  /** Part of the stage being played (`IsInMiniRound`). */
  inMiniRound?: boolean;
}

export type HudFlagStatus = 'home' | 'stolen' | 'dropped';

export interface HudFlag {
  /** The team that owns the flag (RED's intelligence is team 2). */
  team: number;
  status: HudFlagStatus;
  carrierName: string;
  /** The local player is carrying it. */
  carriedByLocal: boolean;
  /** What its carrier sees (`CCaptureFlag::GetHudIcon`), a path as in the panel files. */
  icon?: string;
  /** The entity carrying it, -1 for none. */
  carrierId?: number;
  /** Seconds until a dropped flag returns. */
  returnsIn: number | null;
  /** Where it is from the player's view, in degrees clockwise from straight ahead (the flag panel's compass). */
  bearing?: number;
}

export interface HudPayload {
  /** The pushing team. */
  team: number;
  progress: number;
  /** Players pushing (0–3+ speed levels show as cappers). */
  pushers: number;
  /** Rolling back toward the last checkpoint. */
  receding: boolean;
  /** -1 rolling back, 0 standing, 1–3 pushed. */
  speedLevel?: number;
  /** Seconds until it starts rolling back, null when it will not. */
  recedeIn?: number | null;
  /** Close to the end (`CTeamTrainWatcher`'s alarm, two-cart maps). */
  alarm?: boolean;
  /** Pushers present but an enemy is contesting. */
  blocked: boolean;
  /** Checkpoint positions along the track, 0…1, and whether passed. */
  checkpoints: Array<{
    at: number;
    captured: boolean;
    owner?: number;
  }>;
}

export interface HudWinPanel {
  /** 0 for a stalemate. */
  team: number;
  /** WINREASON_* (rules.ts). */
  reason: number;
  redScore: number;
  blueScore: number;
  /** The scores the panel opens with, before the win's point is added two seconds in. */
  redScoreBefore?: number;
  blueScoreBefore?: number;
  /** False when only one part of the map was won. */
  roundComplete?: boolean;
  roundsRemaining?: number;
  /** Seconds since the round was won. */
  since?: number;
  /** Whoever made the winning capture. */
  cappers?: string[];
  /** The winning team's best players this round (up to 3), without those who scored nothing. */
  top: Array<{
    name: string;
    team: number;
    cls: number;
    score: number;
  }>;
  /** Seconds until the next round. */
  nextRoundIn: number | null;
}

export interface HudMatch {
  mode: HudMode;
  roundState: HudRoundState;
  /** The main round timer, null when the map shows none. */
  timer: HudTimer | null;
  koth: HudKothTimers | null;
  redScore: number;
  blueScore: number;
  redFlagCaps: number;
  blueFlagCaps: number;
  flagCapLimit: number;
  controlPoints: HudControlPoint[];
  flags: HudFlag[];
  payloads: HudPayload[];
  /** Payload: the points along the tracks. */
  trackPoints?: HudControlPoint[];
  win: HudWinPanel | null;
  map: string;
  /** mp_winlimit, 0 for none. */
  winLimit?: number;
  /** Waiting for players (GR_STATE_STARTGAME). */
  waiting?: boolean;
  /** `team_control_point_master`'s caplayout: the points' rows. */
  capLayout?: string;
  playingMiniRounds?: boolean;
  /** What each team is to do (`#Token`), and its role: 0 none, 1 defenders, 2 attackers. */
  goals?: { red: string; blue: string; redRole: number; blueRole: number };
  /** Where the local team's capture zone is, like a flag's `bearing`. */
  captureBearing?: number;
  /** Arena: seconds until the point can be taken. */
  arenaCapIn?: number;
  /** The server's name. */
  server?: string;
  /** Seconds to the map's time limit; null without one. */
  mapTimeLeft?: number | null;
  /** WINREASON_* the stalemate was called for. */
  stalemateReason?: number;
}

export interface HudScoreRow {
  id: number;
  name: string;
  team: number;
  cls: number;
  score: number;
  kills: number;
  deaths: number;
  assists: number;
  ping: number;
  /**
   * Peer-to-peer matches: how this human reaches the host (the host itself, directly, through a TURN
   * server, or through the hub's relay).
   */
  link?: 'host' | 'direct' | 'turn' | 'relayed';
  /** Peer-to-peer matches: share of this human's packets lost on the way to the host (0…1). */
  loss?: number;
  dead: boolean;
  /** For the match bar's portraits. */
  health?: number;
  maxHealth?: number;
  respawnIn?: number | null;
  /** A Spy playing dead: everyone else's HUD takes him for dead. */
  feigning?: boolean;
  bot: boolean;
  isLocal: boolean;
  /** The local player dominates this player. */
  dominated: boolean;
  /** This player dominates the local player. */
  nemesis: boolean;
  /** How many players this one dominates now. */
  dominating?: number;
  /** The local player's own numbers, by the scoreboard's variable. */
  stats?: Readonly<Partial<Record<ScoreStat, number>>>;
}

export interface HudKillParty {
  id: number;
  name: string;
  team: number;
}

export interface HudKillEntry {
  id: number;
  at: number;
  attacker: HudKillParty | null;
  assister: HudKillParty | null;
  victim: HudKillParty;
  /** Kill-icon name ("tf_projectile_rocket", "sniperrifle"…). */
  icon: string;
  /** English weapon name for the text fallback. */
  weaponName: string;
  crit: 0 | 1 | 2;
  /** TF_DMG_CUSTOM_* (headshot 1, backstab 2, burning 3…). */
  customKill: number;
  domination: boolean;
  revenge: boolean;
  /** The local player is the attacker, assister or victim (drawn highlighted). */
  involvesLocal: boolean;
  /** An object (building) kill rather than a player death. */
  object?: boolean;
  /** The feed's icon (kill-icons.ts; `scripts/mod_textures.txt` without the `d_`), or none for a row with only words. */
  deathIcon?: string;
  /** Words beside the icon, as a `#Token`: "captured", "is DOMINATING", "bid farewell, cruel world!". */
  info?: string;
  /** Nobody else is credited: the words follow the name instead of coming before it. */
  selfInflicted?: boolean;
  /** Whoever captured a point, when the row has no killer. */
  cappers?: string[];
  /** Stands in the victim's place (a point's name, a `#Token` for a building, with its owner in brackets), or `''` for nothing. */
  subject?: string;
}

export interface HudChatLine {
  id: number;
  at: number;
  name: string;
  team: number;
  text: string;
  teamOnly: boolean;
  dead: boolean;
  /** Server / game messages without a speaker. */
  system: boolean;
  /** A voice command's subtitle: its `#Token` without the `#` (`text` is the English). */
  voice?: string;
}

/** The strip of `NotificationPanel`: one at a time, the newest. */
export interface HudNotification {
  id: number;
  at: number;
  /** A prebuilt one: its file under `resource/ui/notifications/` without the team (`notify_your_flag_taken`). */
  file?: string;
  /** Words (or a `#Token`) of one the map or the game made up. */
  text?: string;
  /** What to say when no language file has its token. */
  fallback?: string;
  icon?: string;
  /** Whose colours the strip wears; a black strip without one. */
  team?: number;
}

export interface HudDamageNumber {
  id: number;
  at: number;
  amount: number;
  crit: 0 | 1 | 2;
  /** Screen position 0…1 when the renderer projected the victim; null → beside the crosshair. */
  screen: {
    x: number;
    y: number;
  } | null;
  /** World position of the hit, for the renderer to project. */
  world: {
    x: number;
    y: number;
    z: number;
  } | null;
}

/** A hit on the player, for the wedge that points at where it came from. */
export interface HudHurt {
  id: number;
  at: number;
  amount: number;
  /** Towards the damage, in the world (level, a little noisy as in TF2). */
  dir: { x: number; y: number };
  /** Degrees clockwise from straight ahead, as the player looks now. */
  angle: number;
}

/** A teammate who called for a Medic and is out of the player's sight. */
export interface HudCaller {
  id: number;
  /** 0…1 across and down when he is in front but behind something; null when off the screen. */
  screen: { x: number; y: number } | null;
  /** Degrees clockwise from straight ahead. */
  angle: number;
  /** 1 near, 0.5 from 2000 units on. */
  scale: number;
  /** Health lost, 0…1. */
  hurt: number;
  burning: boolean;
  bleeding: boolean;
}

/** Metal gained or spent (`CHudAccountPanel`'s rising numbers). */
export interface HudAccountDelta {
  id: number;
  at: number;
  amount: number;
}

/** Monotonic counters the audio layer watches to play the hit / kill sounds. */
export interface HudCues {
  hitSeq: number;
  killSeq: number;
  /** The last hit was a crit (a different hitsound pitch). */
  lastHitCrit: boolean;
}

export interface HudFreezeCam {
  killerName: string;
  killerTeam: number;
  killerCls: number;
  killerHealth: number;
  killerMaxHealth: number;
  /** Killed by a building (sentry), the world, or self. */
  kind: 'player' | 'object' | 'world' | 'suicide';
  dominated: boolean;
  revenge: boolean;
  at: number;
  killerId?: number;
  /** The killer dominates the player. */
  nemesis?: boolean;
  /** The killer (or the building's owner) is dead himself. */
  killerDead?: boolean;
  /** A round is won: the panel makes room for the win panel. */
  raised?: boolean;
}

export interface HudCaption {
  id: number;
  at: number;
  /** Seconds to keep it. */
  duration: number;
  text: string;
  /** `<clr:r,g,b>` from the caption file, as CSS `rgb(...)`. */
  color: string | null;
  /** A sound effect caption (drawn bracketed and dimmer). */
  sfx: boolean;
  speaker?: string;
}

export interface HudCenterMessage {
  id: number;
  at: number;
  duration: number;
  text: string;
  kind: 'center' | 'announce' | 'alert' | 'training' | 'text';
}

/** Half-Life 2's suit. */
export interface HudHl2 {
  hasSuit: boolean;
  health: number;
  armor: number;
  /** Aux power 0…1, and what is draining it. */
  aux: number;
  auxSprint: boolean;
  auxFlashlight: boolean;
  auxOxygen: boolean;
  flashlightOn: boolean;
  weaponName: string;
  /** −1 for no clip. */
  clip: number;
  reserve: number;
  /** Alt-fire ammo (SMG grenades, AR2 balls), −1 for none. */
  altAmmo: number;
  /** Recent pickups (top-right list). */
  pickups: Array<{
    id: number;
    at: number;
    label: string;
    amount: number;
  }>;
  /** Damage direction indicators, degrees relative to the view (0 = ahead). */
  damageDirections: Array<{
    id: number;
    at: number;
    angle: number;
  }>;
}

export interface HudPortal {
  hasGun: boolean;
  canFireBlue: boolean;
  canFireOrange: boolean;
  bluePlaced: boolean;
  orangePlaced: boolean;
  /** Last portal fired, for the crosshair's highlight. */
  lastFired: 'blue' | 'orange' | null;
  health: number;
}

/** env_fade / death fade over the whole view. */
export interface HudFade {
  /** CSS colour. */
  color: string;
  alpha: number;
}

export interface HudState {
  game: HudGame;
  /** Client clock seconds; every `at` field is on this clock. */
  now: number;
  connected: boolean;
  local: HudLocalPlayer | null;
  match: HudMatch;
  scoreboard: HudScoreRow[];
  killfeed: HudKillEntry[];
  chat: HudChatLine[];
  damageNumbers: HudDamageNumber[];
  hurts?: HudHurt[];
  weaponSelection?: HudWeaponSelection | null;
  callers?: HudCaller[];
  metalDeltas?: HudAccountDelta[];
  cues: HudCues;
  freezecam: HudFreezeCam | null;
  center: HudCenterMessage[];
  notification?: HudNotification | null;
  captions: HudCaption[];
  hl2: HudHl2 | null;
  portal: HudPortal | null;
  fade: HudFade | null;
  /** Frames per second (shown when the setting is on). */
  fps: number;
  /** The last loadout answer (TF2), null before one. */
  loadout?: HudLoadoutAnswer | null;
  /** Network notices (host migration, hosting) — rendered with their own words by the HUD. */
  notices?: HudNotice[];
  /** The room's administration when this player runs it (offline, or the peer-to-peer host). */
  admin?: HudAdmin | null;
  /** CS:GO's part of the HUD (money, the round, the bomb); absent in the other games. */
  cs?: HudCs | null;
  /** The player under the crosshair whose name TF2 shows, or null. */
  target?: HudTarget | null;
  /** `CSecondaryTargetID`: whom the Medic heals, or who heals the player. */
  target2?: HudTarget | null;
  /** Mann vs. Machine's part of the HUD (a HUD test's scripted mission). */
  mvm?: HudMvm | null;
}

/** One weapon in a CS:GO player's inventory, for the HUD's slots and the buy menu. */
export interface HudCsWeapon {
  slot: number;
  /** `weapon_ak47`; the short name (`ak47`) keys the localisation and icons. */
  name: string;
  short: string;
  clip: number;
  reserve: number;
  active: boolean;
}

/** CS:GO's HUD state (lib/csgo-game/client/hud.ts). Times are seconds left on the server clock. */
export interface HudCs {
  mode: 'de' | 'dm';
  money: number;
  armor: number;
  helmet: boolean;
  defuser: boolean;
  hasC4: boolean;
  /** Buying is open for us now: in a buy zone, inside the buy time (deathmatch: always). */
  canBuy: boolean;
  buyTimeLeft: number;
  /** The round's phase and the clock the HUD shows for it. */
  phase: 'freeze' | 'live' | 'planted' | 'over' | 'gameover';
  timeLeft: number | null;
  round: number;
  bomb: {
    timeLeft: number;
    defusing: boolean;
    defuseLeft: number | null;
  } | null;
  /** The round's end: who won and why (CS_WIN_*). */
  roundWinner: number;
  winReason: number;
  /** Flash blindness 0…1 (the white-out's opacity now). */
  flash: number;
  planting: boolean;
  defusing: boolean;
  /** Deathmatch: seconds until respawn (null while alive), and spawn protection. */
  respawnIn: number | null;
  protected: boolean;
  weapons: HudCsWeapon[];
}

/** A network notice. `name`: the account it concerns (the new host). */
export interface HudNotice {
  id: number;
  at: number;
  kind: 'host-migrated' | 'migrating' | 'hosting' | 'you-host' | 'transfer-failed';
  name?: string;
}

/** One player in the administration view (humans only). */
export interface HudAdminPlayer {
  /** The room's player id (what kick / make-owner take). */
  id: number;
  name: string;
  self: boolean;
  /** Peer-to-peer: how they reach this host; a held seat (reconnecting) has none. */
  connection?: 'direct' | 'turn' | 'relayed' | null;
  pingMs?: number | null;
  loss?: number;
  /** Peer-to-peer: may take the match over (Make host). */
  canHost?: boolean;
  /** Peer-to-peer: the current successor (takes over if the host leaves). */
  successor?: boolean;
  /** A seat held while they reconnect. */
  held?: boolean;
}

export interface HudAdmin {
  /** This browser runs the match (offline or peer-to-peer). */
  role: 'host';
  /** Peer-to-peer (kick / lock / password / say apply); offline has no one to admin. */
  online: boolean;
  players: HudAdminPlayer[];
  map: string;
  locked: boolean;
  passworded: boolean;
}

// ─── Factories ─────────────────────────────────────────────────────────────

export const emptyMeters = (): HudMeters => ({
  uber: null,
  uberDeployed: false,
  sniperCharge: null,
  cloak: null,
  stickyCharge: null,
  stickyCount: null,
  stickyMax: 8,
  minigunSpin: null,
  items: [],
});

export const emptyConditions = (): HudConditions => ({
  burning: false,
  bleeding: false,
  ubered: false,
  critBoosted: false,
  miniCritBoosted: false,
  cloaked: false,
  disguised: false,
  disguising: false,
  disguiseTeam: 0,
  disguiseClass: 0,
  zoomed: false,
  taunting: false,
  jarated: false,
  milked: false,
  markedForDeath: false,
  overhealed: false,
  stunned: false,
});

export const emptyAmmo = (): HudAmmo => ({
  kind: 'none',
  clip: -1,
  maxClip: 0,
  reserve: 0,
  maxReserve: 0,
  reloading: false,
});

export const emptyBuilding = (kind: HudBuildingKind): HudBuilding => ({
  kind,
  exists: false,
  level: 0,
  health: 0,
  maxHealth: 0,
  buildProgress: 0,
  building: false,
  upgradeMetal: 0,
  upgradeMetalRequired: 0,
  sapped: false,
  disabled: false,
  carried: false,
  shells: 0,
  maxShells: 0,
  rockets: 0,
  maxRockets: 0,
  kills: 0,
  metal: 0,
  charge: 0,
  ready: false,
  linked: false,
});

export const emptyEngineer = (): HudEngineer => ({
  metal: 0,
  maxMetal: 200,
  sentry: emptyBuilding('sentry'),
  dispenser: emptyBuilding('dispenser'),
  entrance: emptyBuilding('entrance'),
  exit: emptyBuilding('exit'),
});

export const emptyMatch = (): HudMatch => ({
  mode: '',
  roundState: 'pregame',
  timer: null,
  koth: null,
  redScore: 0,
  blueScore: 0,
  redFlagCaps: 0,
  blueFlagCaps: 0,
  flagCapLimit: 3,
  controlPoints: [],
  flags: [],
  payloads: [],
  win: null,
  map: '',
});

export const emptyHudState = (game: HudGame = 'tf2'): HudState => ({
  game,
  now: 0,
  connected: false,
  local: null,
  match: emptyMatch(),
  scoreboard: [],
  killfeed: [],
  chat: [],
  damageNumbers: [],
  cues: {
    hitSeq: 0,
    killSeq: 0,
    lastHitCrit: false,
  },
  freezecam: null,
  center: [],
  captions: [],
  hl2: null,
  portal: null,
  fade: null,
  fps: 0,
});

// ─── Small shared helpers ──────────────────────────────────────────────────

/** "m:ss" for a timer (TF2's CTFHudTimeStatus format; hours roll into minutes). */
export function formatClock(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${r < 10 ? '0' : ''}${r}`;
}

/** TF2's overheal cap: 1.5 × max health, rounded down to a multiple of 5 (CTFPlayerShared::GetMaxBuffedHealth). */
export function maxBuffedHealth(maxHealth: number): number {
  return Math.floor((maxHealth * 1.5) / 5) * 5;
}

/** The health cross's low-health warning threshold (HudPlayerHealth "HealthDeathWarning" 0.49). */
export const HEALTH_DEATH_WARNING = 0.49;

export const isLowHealth = (health: number, maxHealth: number): boolean =>
  maxHealth > 0 && health > 0 && health / maxHealth <= HEALTH_DEATH_WARNING;
