/**
 * RMHbox — Cursor Curling host settings and round tuning.
 */

import type { GameSettingsSchema } from '../types';

export const CC_DEFAULT_ENDS = 3;
export const CC_MIN_ENDS = 2;
export const CC_MAX_ENDS = 3;
/** With this many players or more a round plays two ends, so it stays under three minutes. */
export const CC_LONG_TABLE = 7;
export const CC_LONG_TABLE_ENDS = 2;

export const CC_DEFAULT_AIM_SECONDS = 15;
export const CC_MIN_AIM_SECONDS = 10;
export const CC_MAX_AIM_SECONDS = 20;

/** The end's number is shown this long before the first throw. */
export const CC_END_START_SECONDS = 2;
/** The rink stays as it is this long after a stone (and anything it knocked) stops. */
export const CC_SETTLE_MS = 1200;
/** An end's scores stay on screen this long. */
export const CC_END_SUMMARY_SECONDS = 5;
/** A thrower who has dropped out is passed for after this long, unless they come back. */
export const CC_DISCONNECT_GRACE_MS = 4000;

/** The two action names the client sends through the game input event. */
export const CC_ACTION_THROW = 'THROW_STONE';
export const CC_ACTION_SWEEP = 'SWEEP';

/** Socket rate-limit keys (`SOCKET_RATE_LIMITS`), by action. */
export const CC_RATE_LIMIT_KEYS: Readonly<Record<string, string>> = {
  [CC_ACTION_THROW]: 'cc:throw',
  [CC_ACTION_SWEEP]: 'cc:sweep',
};

/** The rate-limit bucket a game input counts against: its own when the action has one, else the shared input one. */
export function gameInputLimitKey(rawPayload: unknown): string {
  const action =
    typeof rawPayload === 'object' && rawPayload !== null ? (rawPayload as { action?: unknown }).action : null;
  if (typeof action === 'string' && Object.hasOwn(CC_RATE_LIMIT_KEYS, action)) return CC_RATE_LIMIT_KEYS[action]!;
  return 'rmhbox:game:input';
}

export const CURSOR_CURLING_SETTINGS: GameSettingsSchema = [
  {
    key: 'ends',
    type: 'integer',
    label: 'Number of Ends',
    description: 'Each end, every player slides one stone (two ends with seven or more players)',
    default: CC_DEFAULT_ENDS,
    min: CC_MIN_ENDS,
    max: CC_MAX_ENDS,
    step: 1,
  },
  {
    key: 'aimSeconds',
    type: 'integer',
    label: 'Aim Time (seconds)',
    description: 'How long a player has to aim and throw before the stone is passed',
    default: CC_DEFAULT_AIM_SECONDS,
    min: CC_MIN_AIM_SECONDS,
    max: CC_MAX_AIM_SECONDS,
    step: 5,
  },
];
