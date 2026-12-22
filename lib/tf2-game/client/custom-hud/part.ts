/**
 * One piece of the round's HUD (the match bar, the control points, the win panel …) as what it changes in the
 * panel files: `bindings.ts` asks each part in turn. A part is made from the state every time the HUD is
 * built, so it holds no state of its own; when something began comes from `HudMoments`.
 */

import type { SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { HudState } from '../hud-state';
import type { Drawing } from './draw';
import type { HudMoments } from './moments';
import type { SceneSource } from './scene';

export interface PartContext {
  state: HudState;
  moments: HudMoments;
  strings: ReadonlyMap<string, string>;
  source: SceneSource;
  /** A text's width in virtual units, in one of the scheme's fonts. */
  measure: (text: string, font: string | undefined) => number;
  /** Still motion: things go to where they end up, and what only flashes does not. */
  still: boolean;
}

export interface HudPart {
  /** Panel files it has on screen. */
  files?: readonly string[];
  conditions?: readonly string[];
  /** The `if_…` blocks of one file only. */
  conditionsFor?: (file: string) => readonly string[] | undefined;
  vars?: ReadonlyMap<string, string>;
  /** Names are lower case. */
  gate?: (file: string, name: string) => boolean | undefined;
  /** How full a bar is, 0…1. */
  progress?: (file: string, name: string) => number | undefined;
  overrides?: (file: string, name: string, parent: string) => Overrides | undefined;
  embeds?: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  draw?: (file: string, name: string) => Drawing | undefined;
}

export type Overrides = Readonly<Record<string, string>>;

export const ui = (name: string): string => `resource/ui/${name}.res`;
export const shown = (yes: boolean) => ({ visible: yes ? '1' : '0' });

/** How far something that began `at` and takes `seconds` has come, 0…1; done at once with Still motion. */
export function since(ctx: Pick<PartContext, 'state' | 'still'>, at: number | null | undefined, seconds: number): number {
  if (at === null || at === undefined || ctx.still) return 1;
  return Math.max(0, Math.min(1, (ctx.state.now - at) / seconds));
}

/** Drawn again in steps of a hundredth, not for every digit of a fraction. */
export const step = (v: number): number => Math.round(v * 100) / 100;
