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
