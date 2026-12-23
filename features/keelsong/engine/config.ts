/** Keelsong tuning. Distances are metres, times are seconds. Shared by the hub and the browser. */

export const WORLD_RADIUS = 900;
export const MAX_CREW = 8;
/** Banked salt that lights the lantern and wins the expedition. */
export const LANTERN_GOAL = 400;

/** The hub steps every room at this rate and sends a snapshot on each step. */
export const TICK_HZ = 15;
/** How often a client reports its own pose. */
export const POSE_HZ = 15;

export const DIVER = {
  sneak: 2.2,
  walk: 5,
  run: 9,
  /** Salt a diver can carry. */
  satchel: 60,
  cutPerSecond: 5,
  reach: 5.5,
  health: 100,
  water: 100,
  respawn: 5,
} as const;

export const MOTH = {
  count: 3,
  speed: 46,
  boost: 66,
  stormSpeed: 82,
  ceiling: 130,
  charge: 100,
  reach: 7,
} as const;

export const RAKE = {
  hopper: 120,
  perSecond: 6,
  /** How near a moth has to hover to hook the rake, and how near a bloom the rake must stand to work. */
  hook: 16,
  bloomReach: 20,
  reach: 9,
  rebuild: 45,
} as const;

export const BUOY = { rings: 26, cost: 10, start: 2, max: 4 } as const;

export const KEELBACK = {
  patrol: 11,
  hunt: 19,
  charge: 27,
  /** Radius swallowed by a breach, and how high the jaws reach. */
  bite: 11,
  biteHeight: 30,
  warn: 2.4,
  breach: 4.2,
  rest: 15,
} as const;

export const SQUALL = { period: 210, first: 120, speed: 15, halfWidth: 110, damage: 4 } as const;

/** One full day. The expedition starts a little after sunrise. */
export const DAY_LENGTH = 600;
export const DAY_START = 0.3;

export type UpgradeId = 'cutter' | 'flask' | 'wings';
export const UPGRADES: Record<UpgradeId, number> = { cutter: 60, flask: 40, wings: 80 };
export const UPGRADE_IDS = Object.keys(UPGRADES) as UpgradeId[];
