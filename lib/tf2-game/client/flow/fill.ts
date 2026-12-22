/** What a screen's code sets on the panels of the HUD's files (flow-scene.ts builds the scene from it). Pure. */

import type { SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { Screen } from '@/lib/tf2-hud/layout/geometry';
import { localize } from '../custom-hud/menus';
import type { SceneSource } from '../custom-hud/scene';

export interface Common {
  source: SceneSource;
  screen: Screen;
  /** The button under the pointer or with focus (its target id). */
  hover?: string | null;
}

/** The English of the game's tokens these screens add at run time, under its localisation. */
export const text = (s: SceneSource, token: string, fallback: string, ...args: (string | number)[]) =>
  localize(s.strings, token, fallback, ...args);

export type Runtime = Readonly<Record<string, string>>;

/** What the code sets on a panel, by file and lower-case name. */
export interface Fill {
  gate: Map<string, boolean>;
  /** By name (`at(file, 'SubButton')`), or by path where a name repeats (`at(file, 'QuestLogButton/SubButton')`). */
  set: Map<string, Runtime>;
  embeds: Map<string, readonly SceneEmbed[]>;
  vars: Map<string, string>;
  /** How far a progress bar is filled (0–1). */
  progress: Map<string, number>;
  /** The `if_*` blocks that apply (`LoadControlSettings`' conditions). */
  conditions: ReadonlySet<string>;
}
export const newFill = (): Fill => ({
  gate: new Map(),
  set: new Map(),
  embeds: new Map(),
  vars: new Map(),
  progress: new Map(),
  conditions: new Set(),
});
export const at = (file: string, name: string) => `${file}#${name.toLowerCase()}`;
