/**
 * What a panel file says about the 3D model in one of its panels (`CModelPanel::ParseModelInfo`,
 * `CBaseModelPanel::ApplySettings` and `ParseModelResInfo`). Plain data: the game's client draws it.
 */

import { activeEntries, propsOf, type PropOptions, type Props } from '../kv/props';
import type { KvNode } from '../kv/types';
import type { ModelSpec } from './types';

/** The panels that draw a model from a `model` block. */
export const MODEL_PANEL = /^(cmodelpanel|cbasemodelpanel|cmodelimagepanel|ctfplayermodelpanel)$/i;

/** `m_nFOV` of a `CModelPanel` whose file names none. */
const DEFAULT_FOV = 54;
/** A `CBaseModelPanel`'s camera (`CPotteryWheelPanel`). */
const DEFAULT_WIDE_FOV = 30;

const child = (e: KvNode, key: string, opts: PropOptions): KvNode | undefined =>
  activeEntries(e, opts.env).find((c) => c.children && c.key.text.toLowerCase() === key);

const triple = (text: string | undefined): [number, number, number] => {
  const [x, y, z] = (text ?? '').trim().split(/\s+/).map(Number);
  return [x || 0, y || 0, z || 0];
};

export function modelSpecOf(
  entry: KvNode,
  control: string,
  panel: Props,
  opts: PropOptions & { conditions?: ReadonlySet<string> },
): ModelSpec | undefined {
  const block = child(entry, 'model', opts);
  if (!block) return undefined;
  const own = propsOf(block, opts);
  const applied = activeEntries(block, opts.env)
    .filter((c) => c.children && opts.conditions?.has(c.key.text.toLowerCase()))
    .map((c) => propsOf(c, opts));
  const num = (key: string, fallback: number): number =>
    (applied.findLast((p) => p.has(key)) ?? own).num(key, fallback);
  const wideFov = control.toLowerCase() !== 'cmodelpanel';
  const animations = activeEntries(block, opts.env)
    .filter((c) => c.children && c.key.text.toLowerCase() === 'animation')
    .map((c) => propsOf(c, opts));
  const sequences: Record<string, string> = {};
  for (const a of animations) {
    const sequence = a.get('sequence');
    if (sequence) sequences[(a.get('name') ?? sequence).toLowerCase()] = sequence.toLowerCase();
  }
  const lights = child(entry, 'lights', opts);
  const light = lights
    ? activeEntries(lights, opts.env)
        .filter((c) => c.children)
        .map((c) => propsOf(c, opts))
        .find((p) => p.get('name')?.toLowerCase() === 'directional')
    : undefined;
  return {
    // A key the game's code sets on the panel (`modelname`, `skin`) wins, as it does over the file's.
    model: (panel.get('modelname') ?? own.get('modelname') ?? '').toLowerCase().replace(/\\/g, '/'),
    fov: panel.num('fov', wideFov ? DEFAULT_WIDE_FOV : DEFAULT_FOV),
    wideFov,
    origin: [num('origin_x', 110), num('origin_y', 5), num('origin_z', 5)],
    angles: [num('angles_x', 0), num('angles_y', 0), num('angles_z', 0)],
    skin: Math.max(0, panel.num('skin', num('skin', 0))),
    spotlight: num('spotlight', 0) === 1,
    ...(light ? { light: { direction: triple(light.get('direction')), color: triple(light.get('color')) } } : {}),
    sequences,
    plays: (animations.find((a) => a.bool('default')) ?? animations[0])?.get('sequence')?.toLowerCase(),
  };
}
