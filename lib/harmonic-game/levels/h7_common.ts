/**
 * Shared helpers of the chapter 7 levels (plan H4.7): entity builders and the closing-lines chain
 * every epilogue ends with. Pure data; no DOM.
 */
import type { Vec3 } from '../../tf2-game/core/vec';
import { box, v3, type BrushSource, type EntitySource } from '../compiler';
import { modelPath } from '../assets/models/info';
import { ENDING_SLOTS } from '../narrative/endings';
import type { Ending } from '../narrative/flags';

export const NODRAW = 'harmonic/nodraw';

export const model = (
  name: string,
  x: number,
  y: number,
  z: number,
  yaw: number,
  keys: Record<string, string> = {},
): EntitySource => ({
  classname: 'prop_dynamic',
  origin: v3(x, y, z),
  angles: v3(0, yaw, 0),
  keys: { model: modelPath(name), ...keys },
});

export function volume(
  name: string,
  min: Vec3,
  max: Vec3,
  outputs: string[],
  once = true,
): EntitySource {
  return {
    classname: once ? 'trigger_once' : 'trigger_multiple',
    keys: { targetname: name, spawnflags: '1', ...(once ? {} : { wait: '0.1' }) },
    brushes: [box(min, max, NODRAW)],
    outputs,
  };
}

export const dialogue = (name: string, script: string, outputs: string[] = []): EntitySource => ({
  classname: 'harmonic_dialogue',
  keys: { targetname: name, script },
  outputs,
});

export const hint = (name: string, key: string, text: string, duration = 0): EntitySource => ({
  classname: 'harmonic_hint',
  keys: { targetname: name, hintkey: key, hinttext: text, duration: String(duration) },
});

export const relay = (
  name: string,
  outputs: string[],
  keys: Record<string, string> = {},
): EntitySource => ({
  classname: 'logic_relay',
  keys: { targetname: name, ...keys },
  outputs,
});

/** A use-only panel (`func_button`): `locked` starts it locked until `Unlock`. */
export function panel(
  name: string,
  min: Vec3,
  max: Vec3,
  material: string,
  outputs: string[],
  locked = false,
): EntitySource {
  return {
    classname: 'func_button',
    keys: {
      targetname: name,
      spawnflags: String(1024 + (locked ? 2048 : 0)),
      wait: '-1',
      speed: '60',
      lip: '3',
    },
    brushes: [box(min, max, material)],
    outputs,
  };
}

export function ambient(name: string, sound: string): EntitySource {
  return {
    classname: 'ambient_generic',
    keys: { targetname: name, message: sound, spawnflags: '49', health: '10' },
  };
}

/** The scripts that close an epilogue: base line, then Sana's variant, then Voss's, then the run ends. */
export const CLOSING_START = 'end_base';
/** Seconds between the closing lines, and before the run ends. */
const CLOSING_GAP_S = 1.2;
const END_DELAY_S = 4;

/**
 * `end_base` (Start it) -> `flag_sana` Test -> `end_sana_yes|no` -> `flag_voss` Test ->
 * `end_voss_yes|no` -> `chapter_end` End (no next chapter: the end card).
 */
export function closingChain(ending: Ending, at: Vec3): EntitySource[] {
  const key = (slot: string): string => `ch7.end.${ending}.${slot}`;
  const out: EntitySource[] = [
    dialogue(CLOSING_START, key('base'), [`OnFinished flag_sana,Test,,${CLOSING_GAP_S},1`]),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_sana', flag: 'sanaHelped' },
      outputs: ['OnTrue end_sana_yes,Start,,0,1', 'OnFalse end_sana_no,Start,,0,1'],
    },
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_voss', flag: 'vossSpared' },
      outputs: ['OnTrue end_voss_yes,Start,,0,1', 'OnFalse end_voss_no,Start,,0,1'],
    },
    { classname: 'harmonic_chapter_end', origin: at, keys: { targetname: 'chapter_end' } },
  ];
  for (const slot of ENDING_SLOTS) {
    if (slot === 'base') continue;
    const sana = slot.startsWith('sana');
    out.push(
      dialogue(
        `end_${slot}`,
        key(slot),
        sana
          ? [`OnFinished flag_voss,Test,,${CLOSING_GAP_S},1`]
          : [`OnFinished chapter_end,End,,${END_DELAY_S},1`],
      ),
    );
  }
  return out;
}

/** Solid scenery brushes helper: a labelled collection. */
export type Part = { brushes: BrushSource[]; entities: EntitySource[] };
