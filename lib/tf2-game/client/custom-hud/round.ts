/**
 * The round's HUD as one set of answers for `bindings.ts`: the match bar, the clocks, the flags, the payload
 * track, the win panel and the notices, each a `HudPart` of its own. The first part with an answer for a
 * panel gives it.
 */

import { EMPTY_SCHEME } from '@/lib/tf2-hud/scheme/scheme';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import type { HudState } from '../hud-state';
import { CONTROL_POINT_FILES, controlPoints } from './control-points';
import type { ElementEnv, HudElement } from './elements';
import { MATCH_FILE, matchBar, ROUND_COUNTER_FILE } from './match-bar';
import { HudMoments } from './moments';
import { clocks, FLAG_FILE, flags, KOTH_FILE, OBJECTIVE_EMBEDDED_FILES } from './objective';
import type { HudPart, PartContext } from './part';
import { cartSwoops, ESCORT_FILE, payload, RACE_FILE } from './payload';
import { arena, NOTICE_FILES, stalemate, teamGoal } from './round-notices';
import type { SceneSource } from './scene';
import { WIN_FILE, winPanel } from './win-panel';

/** Files with a frame of their own. */
export const ROUND_FILES: readonly string[] = [MATCH_FILE, KOTH_FILE, FLAG_FILE, ESCORT_FILE, WIN_FILE, ...NOTICE_FILES];
/** Files loaded into others, or only read for where things go. */
export const ROUND_EMBEDDED_FILES: readonly string[] = [
  ...OBJECTIVE_EMBEDDED_FILES,
  ROUND_COUNTER_FILE,
  RACE_FILE,
  ...CONTROL_POINT_FILES,
];

/** What the parts read besides the state; a caller that only asks which files are on screen gives none of it. */
export interface RoundInputs {
  strings?: ReadonlyMap<string, string>;
  source?: SceneSource;
  moments?: HudMoments;
  measure?: PartContext['measure'];
  still?: boolean;
}

const NO_STRINGS: ReadonlyMap<string, string> = new Map();
const NO_SOURCE: SceneSource = { readText: () => undefined, scheme: EMPTY_SCHEME, env: PC_ENV, minmode: false, strings: NO_STRINGS };
/** Nothing happened yet. */
const NO_MOMENTS = new HudMoments();

export type RoundHud = Required<Omit<HudPart, 'vars'>> & { vars: ReadonlyMap<string, string> };

export function roundHud(state: HudState, inputs: RoundInputs = {}): RoundHud {
  const ctx: PartContext = {
    state,
    strings: inputs.strings ?? NO_STRINGS,
    source: inputs.source ?? NO_SOURCE,
    moments: inputs.moments ?? NO_MOMENTS,
    measure: inputs.measure ?? ((text) => text.length * 5),
    still: !!inputs.still,
  };
  const parts = [matchBar, clocks, flags, payload, winPanel, teamGoal, stalemate, arena].map((part) => part(ctx));
  const first = <T>(ask: (p: HudPart) => T | undefined): T | undefined => {
    for (const p of parts) {
      const answer = ask(p);
      if (answer !== undefined) return answer;
    }
    return undefined;
  };
  return {
    files: [...new Set(parts.flatMap((p) => p.files ?? []))],
    conditions: parts.flatMap((p) => p.conditions ?? []),
    conditionsFor: (file) => first((p) => p.conditionsFor?.(file)),
    vars: new Map(parts.flatMap((p) => [...(p.vars ?? [])])),
    gate: (file, name) => first((p) => p.gate?.(file, name)),
    progress: (file, name) => first((p) => p.progress?.(file, name)),
    overrides: (file, name, parent) => first((p) => p.overrides?.(file, name, parent)),
    embeds: (file, name) => first((p) => p.embeds?.(file, name)),
    draw: (file, name) => first((p) => p.draw?.(file, name)),
  };
}

/** What the round puts on screen with no panel file: the control points, the light on a cart that moves. */
export const roundElements = (env: ElementEnv, moments: HudMoments): HudElement[] => [...controlPoints(env, moments), ...cartSwoops(env, moments)];
