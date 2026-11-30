/**
 * Every number the enemy AI uses (plan H2.2). `brain.ts`, `nav.ts`, `cover.ts`, `npc.ts` and
 * `meridian.ts` read only this file. Units: Source inches, seconds, degrees; the tick is 0.015 s.
 */

// ─── Body ───────────────────────────────────────────────────────────────────────────────────

/** Half-width of the hull (the model's body is narrower; its bounds are 32 wide). */
export const NPC_HULL_HALF_WIDTH = 14;
export const NPC_HULL_HEIGHT = 72;
/** Height of the eyes above the feet (the model's `eyes` attachment). */
export const NPC_EYE_HEIGHT = 66;
/** Height of the muzzle above the feet and how far in front of the origin. */
export const NPC_MUZZLE_HEIGHT = 50;
export const NPC_MUZZLE_FORWARD = 22;
/** Seconds a hurt flinch lasts (the `hurt` clip) and the pause between flinches. */
export const FLINCH_TIME = 0.4;
export const FLINCH_COOLDOWN = 1.2;
/** A hit must do at least this much to flinch. */
export const FLINCH_MIN_DAMAGE = 6;

// ─── Movement ───────────────────────────────────────────────────────────────────────────────

export const NPC_WALK_SPEED = 70;
export const NPC_RUN_SPEED = 170;
/** Degrees per second the body turns. */
export const NPC_TURN_RATE = 240;
/** Highest step the body climbs, and the longest drop it walks down (it never walks off a ledge). */
export const NPC_STEP_HEIGHT = 18;
export const NPC_MAX_DROP = 36;
/** Gravity while falling (units/s^2). */
export const NPC_GRAVITY = 600;
/** A waypoint counts as reached within this horizontal distance. */
export const NPC_WAYPOINT_RADIUS = 18;
/** Ticks of no progress before a move is abandoned (~1 s). */
export const NPC_STUCK_TICKS = 66;
/** The body keeps this far from the player's hull when moving. */
export const NPC_PLAYER_CLEARANCE = 8;
/** Seconds between path recomputations toward a moving goal. */
export const NPC_REPATH_INTERVAL = 0.6;

// ─── Navigation ─────────────────────────────────────────────────────────────────────────────

/** Nodes further apart than this are never linked. */
export const NAV_LINK_RANGE = 640;
/** Horizontal step of the walk probe that decides whether two nodes link. */
export const NAV_PROBE_STEP = 24;
/** A probe ends this close (horizontally) to the far node, within `NAV_PROBE_Z` vertically. */
export const NAV_PROBE_ARRIVE = 20;
export const NAV_PROBE_Z = 28;
/** The farthest a position may be from the node it snaps to. */
export const NAV_SNAP_RANGE = 480;

// ─── Perception ─────────────────────────────────────────────────────────────────────────────

/** Half-angle of the view cone. */
export const VIEW_HALF_ANGLE = 65;
export const SIGHT_RANGE = 2400;
/** Inside this the player is noticed from any side (if there is a line of sight). */
export const SENSE_RADIUS = 96;
/** Seconds between perception updates (offset by entity id). */
export const PERCEPTION_INTERVAL = 0.09;
/** A player gunshot is heard within this radius, through walls. */
export const HEARING_GUNSHOT_RADIUS = 1400;
/** A melee swing is heard this far. */
export const HEARING_MELEE_RADIUS = 300;
/** Height above the player's feet that is aimed at and sampled for line of sight. */
export const TARGET_CENTER_HEIGHT = 40;

// ─── Brain ──────────────────────────────────────────────────────────────────────────────────

/** Time from first sighting to the first shot, plus up to the jitter (seeded by the entity id). */
export const REACTION_DELAY = 0.5;
export const REACTION_JITTER = 0.25;
/** Delay before firing again after popping out of cover. */
export const COVER_REACTION = 0.25;
/** Alert with no sight and no new information gives up and searches after this. */
export const ALERT_TIMEOUT = 2.5;
/** Engaged without sight for this long, it searches. */
export const LOSE_SIGHT_TIME = 3.5;
/** Seconds spent searching at the last known position before returning. */
export const SEARCH_TIME = 7;
/** Degrees per second the body sweeps while searching. */
export const SEARCH_SWEEP_RATE = 50;
/** Return to post: arrive within this of home. */
export const RETURN_ARRIVE_RADIUS = 24;
/** Damage taken within the window sends a cover-seeking NPC behind cover. */
export const COVER_HURT_THRESHOLD = 14;
export const COVER_HURT_WINDOW = 2;
/** ... and so does firing this many bursts in the open. */
export const COVER_AFTER_BURSTS = 3;
/** Seconds hiding behind cover (the NPC reloads) before it looks out. */
export const COVER_HIDE_TIME = 2.2;
/** Cover search radius around the NPC. */
export const COVER_SEARCH_RADIUS = 720;
/** A cover node must be at least this far from the threat. */
export const COVER_MIN_THREAT_DIST = 160;
/** Weight of the threat distance when scoring cover (nearer to the NPC is better). */
export const COVER_THREAT_WEIGHT = 0.15;
/** Within this of the cover node counts as arrived. */
export const COVER_ARRIVE_RADIUS = 24;
/** Max time travelling to cover before giving up. */
export const COVER_TRAVEL_TIMEOUT = 5;
/** Aim tolerance: fires only when the facing is within this many degrees of the target. */
export const AIM_TOLERANCE = 12;

// ─── Squad ──────────────────────────────────────────────────────────────────────────────────

/** At most this many members fire at once. */
export const SQUAD_MAX_SHOOTERS = 2;
/** A shooter's token is kept this long past its last round, so bursts do not hand over mid-volley. */
export const SQUAD_SHOOTER_HOLD = 0.4;
/** A member hears of the sighting from the squad within this distance. */
export const SQUAD_SHARE_RADIUS = 3000;

// ─── Enemy weapons ──────────────────────────────────────────────────────────────────────────

export interface EnemyWeaponDef {
  /** Damage per round that lands. */
  damage: number;
  /** Rounds in a burst and seconds between them. */
  burst: number;
  burstInterval: number;
  /** Seconds between the end of a burst and the next. */
  burstCooldown: number;
  clip: number;
  reloadTime: number;
  range: number;
  /** Spread half-angle (degrees): base + perThousand per 1000 units of distance. */
  baseSpread: number;
  spreadPer1000: number;
  /** Multiplier on spread while the shooter is moving. */
  moveSpread: number;
  /** Accuracy ramp: the spread starts at this multiple and settles to 1 over `rampTime`. */
  rampStart: number;
  rampTime: number;
  sound: 'coil.fire' | 'pulse.fire';
  soundRate: number;
}

export interface EnemyProfile {
  model: string;
  health: number;
  weapon: EnemyWeaponDef;
  /** Seeks cover when hurt / after bursts. */
  usesCover: boolean;
  /** Moves toward the player until within `holdRange`. */
  advances: boolean;
  /** Stays put wherever it is posted (sniper). */
  stationary: boolean;
  /** Distance it holds at (troopers close in beyond it; the shield-bearer walks up to it). */
  holdRange: number;
  walkSpeed: number;
  runSpeed: number;
  sightRange: number;
}

export const TROOPER_WEAPON: EnemyWeaponDef = {
  damage: 5,
  burst: 3,
  burstInterval: 0.12,
  burstCooldown: 1.1,
  clip: 18,
  reloadTime: 1.8,
  range: 2200,
  baseSpread: 1.4,
  spreadPer1000: 2.6,
  moveSpread: 2,
  rampStart: 3.2,
  rampTime: 2.5,
  sound: 'coil.fire',
  soundRate: 1,
};

export const SHIELD_WEAPON: EnemyWeaponDef = {
  damage: 4,
  burst: 2,
  burstInterval: 0.16,
  burstCooldown: 1.8,
  clip: 14,
  reloadTime: 2.2,
  range: 900,
  baseSpread: 2,
  spreadPer1000: 3,
  moveSpread: 1.4,
  rampStart: 2.5,
  rampTime: 2,
  sound: 'pulse.fire',
  soundRate: 0.9,
};

export const SNIPER_WEAPON: EnemyWeaponDef = {
  damage: 45,
  burst: 1,
  burstInterval: 0,
  burstCooldown: 4,
  clip: 5,
  reloadTime: 2.6,
  range: 4000,
  baseSpread: 0.12,
  spreadPer1000: 0.1,
  moveSpread: 1,
  rampStart: 1,
  rampTime: 1,
  sound: 'coil.fire',
  soundRate: 0.55,
};

export const TROOPER: EnemyProfile = {
  model: 'models/harmonic/meridian_trooper.mdl',
  health: 40,
  weapon: TROOPER_WEAPON,
  usesCover: true,
  advances: false,
  stationary: false,
  holdRange: 700,
  walkSpeed: NPC_WALK_SPEED,
  runSpeed: NPC_RUN_SPEED,
  sightRange: SIGHT_RANGE,
};

export const SHIELD: EnemyProfile = {
  model: 'models/harmonic/meridian_shield.mdl',
  health: 90,
  weapon: SHIELD_WEAPON,
  usesCover: false,
  advances: true,
  stationary: false,
  holdRange: 120,
  walkSpeed: 52,
  runSpeed: 52,
  sightRange: 1800,
};

export const SNIPER: EnemyProfile = {
  model: 'models/harmonic/meridian_trooper.mdl',
  health: 30,
  weapon: SNIPER_WEAPON,
  usesCover: false,
  advances: false,
  stationary: true,
  holdRange: 0,
  walkSpeed: NPC_WALK_SPEED,
  runSpeed: NPC_RUN_SPEED,
  sightRange: 4000,
};

// ─── Shield-bearer ──────────────────────────────────────────────────────────────────────────

/** A hit travelling against the facing within this half-angle lands on the shield. */
export const SHIELD_ARC = 60;
/** Fraction of frontal bullet damage that gets through; melee and rear hits are unreduced. */
export const SHIELD_FRONT_PASS = 0.15;
/** The bash when the player is this close: damage, seconds between bashes, and wind-up. */
export const SHIELD_BASH_RANGE = 56;
export const SHIELD_BASH_DAMAGE = 12;
export const SHIELD_BASH_COOLDOWN = 1.6;
export const SHIELD_BASH_WINDUP = 0.35;

// ─── Sniper ─────────────────────────────────────────────────────────────────────────────────

/** Seconds between the laser appearing and the shot. */
export const SNIPER_TELEGRAPH_TIME = 1.3;
/** The laser tracks the player until this long before the shot, then locks. */
export const SNIPER_LOCK_TIME = 0.4;
/** The telegraph is aborted when the line of sight stays blocked this long. */
export const SNIPER_ABORT_BLOCKED = 0.3;
/** Length of one laser segment entity (the `laser_segment` model) and how many at most. */
export const SNIPER_BEAM_SEGMENT = 128;
export const SNIPER_BEAM_MAX_SEGMENTS = 40;
export const SNIPER_BEAM_MODEL = 'models/harmonic/laser_segment.mdl';

// ─── The Unstrung (H2.3) ────────────────────────────────────────────────────────────────────
// The rest of the 1971 crew, smeared across the string: people out of phase, hostile because
// every touch of the present hurts them. All Unstrung numbers live here.

export const UNSTRUNG_MODEL = 'models/harmonic/unstrung_drifter.mdl';
/** Seed of the flicker schedule and the voice timing (mixed with the entity id and a counter). */
export const UNSTRUNG_SEED = 0x75a5ed;

/** The layer an Unstrung starts in when its `layer` key is absent. */
export const UNSTRUNG_HOME_LAYER = 'past' as const;

/**
 * Flicker schedule: seconds spent in the player's layer (hittable, hostile) and out of it (a
 * ghost, immune), each drawn from [min, max] by `flickerDwell`.
 */
export const FLICKER_IN_DWELL: readonly [number, number] = [4, 7];
export const FLICKER_OUT_DWELL: readonly [number, number] = [2, 3.5];
/** Seconds before every layer change during which the body strobes and fades. */
export const FLICKER_TELEGRAPH = 0.9;
/** Strobe rate (Hz) of the telegraph. */
export const FLICKER_STROBE_HZ = 7;
/** A layer change into the player's layer waits while the player is this close (horizontal). */
export const FLICKER_ENTER_CLEARANCE = 56;
/** Seconds a blocked change waits before trying again. */
export const FLICKER_RETRY = 0.25;
/** A Tuner pull keeps the Unstrung in the player's layer this long (the schedule is frozen). */
export const UNSTRUNG_PULL_HOLD = 7;

/** Draw alpha (0-255) in the player's layer: faded, never fully solid. */
export const UNSTRUNG_ALPHA = 215;
/** The lowest alpha of a telegraph fade. */
export const UNSTRUNG_ALPHA_LOW = 40;
/** Alpha of an out-of-layer Unstrung while the player listens (the cold ghost); 0 otherwise. */
export const UNSTRUNG_GHOST_ALPHA = 130;
/** Alpha of a chorus echo while the player listens (the real one stays at `UNSTRUNG_ALPHA`). */
export const CHORUS_ECHO_LISTEN_ALPHA = 55;

/** Seconds a dying Unstrung takes to resolve: a fade-out, no gore. */
export const RESOLVE_TIME = 2.2;
/** Seconds between murmurs while hunting [min, max]; the alert voice plays at `VOICE_RATE`. */
export const VOICE_INTERVAL: readonly [number, number] = [5, 9];
export const VOICE_RATE = 0.8;
export const VOICE_VOLUME = 0.7;
/** A hit on a chorus echo answers softly at most this often (seconds). */
export const ECHO_HIT_COOLDOWN = 0.9;
/** Seconds between re-asserting where the player is to a relentless hunter. */
export const RELENTLESS_REFRESH = 1;

/** A grab: the melee that hurts and slows. */
export interface GrabDef {
  /** Horizontal reach from the origin (and `GRAB_REACH_Z` vertically). */
  range: number;
  damage: number;
  /** Seconds from the start of the reach to the touch (the player's chance to step back). */
  windup: number;
  cooldown: number;
  /** Player speed multiplier for `slowTime` seconds (1 = no slow). */
  slowScale: number;
  slowTime: number;
}
export const GRAB_REACH_Z = 60;
/** A grab still lands if the player stepped back by no more than this factor of the range. */
export const GRAB_FORGIVENESS = 1.25;

const UNSTRUNG_WEAPON: EnemyWeaponDef = {
  damage: 0,
  burst: 1,
  burstInterval: 0,
  burstCooldown: 1,
  clip: 1,
  reloadTime: 1,
  range: 0,
  baseSpread: 0,
  spreadPer1000: 0,
  moveSpread: 1,
  rampStart: 1,
  rampTime: 1,
  sound: 'pulse.fire',
  soundRate: 1,
};

/** The Drifter: slow, persistent, grabs. */
export const DRIFTER_GRAB: GrabDef = {
  range: 52,
  damage: 9,
  windup: 0.55,
  cooldown: 1.6,
  slowScale: 0.5,
  slowTime: 2.5,
};
export const DRIFTER: EnemyProfile = {
  model: UNSTRUNG_MODEL,
  health: 70,
  weapon: UNSTRUNG_WEAPON,
  usesCover: false,
  advances: true,
  stationary: false,
  holdRange: 28,
  walkSpeed: 46,
  runSpeed: 46,
  sightRange: 2400,
};

/** The Stutter: blinks forward in skips, then pauses. */
export const STUTTER_GRAB: GrabDef = {
  range: 56,
  damage: 12,
  windup: 0.4,
  cooldown: 1.2,
  slowScale: 1,
  slowTime: 0,
};
export const STUTTER: EnemyProfile = {
  model: UNSTRUNG_MODEL,
  health: 45,
  weapon: UNSTRUNG_WEAPON,
  usesCover: false,
  advances: false,
  stationary: true,
  holdRange: 0,
  walkSpeed: 0,
  runSpeed: 0,
  sightRange: 2400,
};
/** How far one skip carries it along the nav path. */
export const STUTTER_SKIP_DISTANCE = 168;
/** It never skips to within this of the player (the next move is a grab). */
export const STUTTER_STOP_RANGE = 70;
/** Seconds of stillness after a skip, plus up to the jitter: the window to hit it. */
export const STUTTER_PAUSE = 0.9;
export const STUTTER_PAUSE_JITTER = 0.3;
/** Seconds of smearing before a skip; the body cannot be hurt while it blurs. */
export const STUTTER_WINDUP = 0.3;

/** The Chorus: several echoes of one person, one is real. */
export const CHORUS_GRAB: GrabDef = {
  range: 52,
  damage: 8,
  windup: 0.6,
  cooldown: 1.8,
  slowScale: 0.65,
  slowTime: 1.8,
};
export const CHORUS: EnemyProfile = {
  model: UNSTRUNG_MODEL,
  health: 80,
  weapon: UNSTRUNG_WEAPON,
  usesCover: false,
  advances: true,
  stationary: false,
  holdRange: 28,
  walkSpeed: 50,
  runSpeed: 50,
  sightRange: 2400,
};
/** People in a chorus, the real one included (key `count`). */
export const CHORUS_COUNT = 3;
/** Distance of the echoes from the real one at spawn. */
export const CHORUS_SPREAD = 60;
/** Echoes deal this fraction of the damage and slow for this fraction of the time. */
export const ECHO_DAMAGE_SCALE = 0.5;
export const ECHO_SLOW_SCALE = 0.5;

// ─── Tuned troopers and Voss (plan H4.6) ────────────────────────────────────────────────────

/** A tuned trooper: a rifle trooper with a phase lamp on the shoulder. */
export const TUNED: EnemyProfile = {
  model: 'models/harmonic/meridian_trooper.mdl',
  health: 55,
  weapon: TROOPER_WEAPON,
  usesCover: true,
  advances: false,
  stationary: false,
  holdRange: 640,
  walkSpeed: NPC_WALK_SPEED,
  runSpeed: NPC_RUN_SPEED,
  sightRange: SIGHT_RANGE,
};
/** Seconds after waking before the first pull, and between pulls. */
export const LAMP_FIRST_DELAY = 2.5;
export const LAMP_PERIOD = 7;
/** How far the lamp reaches, in units. */
export const LAMP_RANGE = 1100;
/** Seconds the beam is painted on a drifter before it is dragged over (the player's warning). */
export const LAMP_TELEGRAPH = 0.9;
/** Seconds the beam stays after the pull lands. */
export const LAMP_BEAM_AFTER = 0.35;
/** Most people one pull drags over. */
export const LAMP_MAX_PULLS = 2;
/** Height of the lamp above the feet (the shoulder) and of the beam's far end on its target. */
export const LAMP_BEAM_MODEL = 'models/harmonic/lamp_beam.mdl';
export const LAMP_HEIGHT = 58;
export const LAMP_TARGET_HEIGHT = 40;

/** Commander Teo Voss: a pistol, plenty of health, and he gives up at a quarter of it. */
export const VOSS_WEAPON: EnemyWeaponDef = {
  damage: 7,
  burst: 2,
  burstInterval: 0.2,
  burstCooldown: 0.9,
  clip: 12,
  reloadTime: 1.6,
  range: 1800,
  baseSpread: 0.9,
  spreadPer1000: 2,
  moveSpread: 1.6,
  rampStart: 2.2,
  rampTime: 1.5,
  sound: 'pulse.fire',
  soundRate: 1.15,
};
export const VOSS: EnemyProfile = {
  model: 'models/harmonic/meridian_trooper.mdl',
  health: 160,
  weapon: VOSS_WEAPON,
  usesCover: true,
  advances: false,
  stationary: false,
  holdRange: 520,
  walkSpeed: NPC_WALK_SPEED,
  runSpeed: NPC_RUN_SPEED,
  sightRange: SIGHT_RANGE,
};
/** He surrenders when his health falls to this fraction of the maximum, and never dies before. */
export const VOSS_SURRENDER_FRACTION = 0.25;
/** His armour plate takes this fraction off any hit he takes standing. */
export const VOSS_ARMOUR = 0.2;
