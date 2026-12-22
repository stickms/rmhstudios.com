/**
 * The payload track at the bottom of the screen (`CTFHudEscort`, `objectivestatusescort.res`): the cart on its
 * line, the checkpoints along it, how many push, and the teardrop over it for whoever is on it. A payload race
 * has two, the player's own above (`objectivestatusmultipleescort.res`).
 */

import { propsFromMap } from '@/lib/tf2-hud/kv/props';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudPayload, HudState } from '../hud-state';
import { captureToken, captureWords, swoop, SWOOP_SECONDS } from './control-points';
import { Brush, propsAt, type Drawing } from './draw';
import type { ElementEnv, HudElement } from './elements';
import type { HudMoments } from './moments';
import { shown, step, ui, type HudPart, type PartContext } from './part';

export const ESCORT_FILE = ui('objectivestatusescort');
/** The same file for the second track of a race (scene.ts `realFile`). */
export const SECOND_ESCORT_FILE = 'resource/ui/~1/objectivestatusescort.res';
export const RACE_FILE = ui('objectivestatusmultipleescort');
const FRAME = 'ObjectiveStatusEscort';
const NONE = propsFromMap({});

/** `TF_ESCORT_RECEDE_COUNTDOWN`. */
const RECEDE_COUNTDOWN = 20;

interface Track {
  file: string;
  cart: HudPayload;
  /** Its place in the state's list. */
  index: number;
  team: 'red' | 'blue';
  race: boolean;
  /** The upper track of a race. */
  top: boolean;
}

/** The tracks on screen: none until the points have places along it, in the freeze cam or under the win panel. */
export function tracks(state: HudState): Track[] {
  if (state.mvm || state.freezecam || state.match.win || state.match.mode !== 'pl') return [];
  const carts = state.match.payloads;
  const race = carts.length > 1;
  const own = state.local?.team === TF_TEAM_RED ? TF_TEAM_RED : TF_TEAM_BLUE;
  return carts.slice(0, 2).flatMap((cart, index): Track[] => {
    if (!cart.checkpoints.some((c) => c.at > 0)) return [];
    const top = !race || cart.team === own;
    return [{ file: top ? ESCORT_FILE : SECOND_ESCORT_FILE, cart, index, team: cart.team === TF_TEAM_RED ? 'red' : 'blue', race, top }];
  });
}

/** Where the cart's middle is along the bar, in virtual units. */
function cartX(ctx: Pick<PartContext, 'source'>, t: Track): { x: number; y: number } {
  const bar = barOf(ctx, t);
  return { x: bar.x + bar.w * t.cart.progress, y: bar.y + bar.h / 2 };
}

/** The bar's block, with the race's own numbers in a race. */
function barOf({ source }: Pick<PartContext, 'source'>, { race }: Track): { x: number; y: number; w: number; h: number } {
  const p = blockIf(source, race, 'LevelBar');
  return { x: p.num('xpos', 73), y: p.num('ypos', race ? 114 : 123), w: p.num('wide', 254), h: p.num('tall', race ? 12 : 4) };
}

function blockIf(source: PartContext['source'], race: boolean, ...path: string[]) {
  const own = propsAt(source, ESCORT_FILE, ...path) ?? NONE;
  const more = race ? propsAt(source, ESCORT_FILE, ...path, 'if_multiple_trains') : undefined;
  return more ? { num: (k: string, d: number) => (more.has(k) ? more.num(k, d) : own.num(k, d)), get: (k: string) => more.get(k) ?? own.get(k) } : own;
}

/** The track's top left corner on screen, for the light that falls on the cart. */
function frameOf(ctx: Pick<PartContext, 'source'>, brush: Brush, t: Track) {
  const place = t.race ? racePlace(ctx, t) : undefined;
  const p = blockIf(ctx.source, t.race, FRAME);
  const props = propsFromMap({
    xpos: place?.xpos ?? p.get('xpos') ?? 'c-200',
    ypos: place?.ypos ?? p.get('ypos') ?? 'r150',
    wide: p.get('wide') ?? '400',
    tall: p.get('tall') ?? '150',
  });
  return brush.place(props, { x: 0, y: 0, w: brush.screen.w, h: brush.screen.h });
}

/** A race's file places the two panels, the player's own a little higher. */
function racePlace({ source }: Pick<PartContext, 'source'>, t: Track): Record<string, string> {
  const block = t.team === 'red' ? 'RedEscortPanel' : 'BlueEscortPanel';
  const own = propsAt(source, RACE_FILE, block) ?? NONE;
  const over = t.top ? propsAt(source, RACE_FILE, block, `if_${t.team}_is_top`) : undefined;
  return {
    xpos: over?.get('xpos') ?? own.get('xpos') ?? 'c-200',
    ypos: over?.get('ypos') ?? own.get('ypos') ?? (t.top ? 'r176' : 'r160'),
    wide: own.get('wide') ?? '400',
    tall: own.get('tall') ?? '200',
  };
}

export function payload(ctx: PartContext): HudPart {
  const { state } = ctx;
  const on = tracks(state);
  if (!on.length) return {};
  const byFile = new Map(on.map((t) => [t.file, t]));
  return {
    files: on.map((t) => t.file),
    conditionsFor(file) {
      const t = byFile.get(file);
      if (!t) return undefined;
      const race = ['if_multiple_trains', `if_multiple_trains_${t.team}`, `if_multiple_trains_${t.top ? 'top' : 'bottom'}`];
      return [`if_team_${t.team}`, ...(t.race ? race : [])];
    },
    gate(file, name) {
      const t = byFile.get(file);
      if (!t) return undefined;
      const speed = t.cart.speedLevel ?? 0;
      const pushed = speed > 0 && t.cart.pushers > 0;
      switch (name) {
        case 'progressbar':
          return t.race;
        case 'escortitemimage':
          return t.top;
        case 'escortitemimagebottom':
          return !t.top;
        case 'escortitemimagealert':
          return t.race && !!t.cart.alarm;
        case 'speed_backwards':
          return speed < 0;
        case 'capplayerimage':
        case 'capnumplayers':
          return pushed;
        case 'simplecontrolpointtemplate':
          return false;
        case 'escortteardrop':
          return !!standingOn(state, t);
        default:
          return undefined;
      }
    },
    // `draw` paints the line; the builder's own bar stays empty.
    progress: (file, name) => (byFile.has(file) && name === 'progressbar' ? 0 : undefined),
    overrides(file, name, parent) {
      const t = byFile.get(file);
      if (!t) return undefined;
      const speed = t.cart.speedLevel ?? 0;
      const recede = recedeSeconds(t.cart);
      if (name === FRAME.toLowerCase() && t.race) return racePlace(ctx, t);
      if (name === 'escortitempanel') {
        const wide = blockIf(ctx.source, t.race, 'EscortItemPanel').num('wide', t.race ? 52 : 80);
        return { xpos: (cartX(ctx, t).x - wide / 2).toFixed(2) };
      }
      if (name === 'recedetime') return { labeltext: recede === null ? '' : String(recede) };
      if (name === 'capnumplayers') return { labeltext: `x${t.cart.pushers}` };
      if (parent !== 'escortteardrop') return name === 'blocked' ? shown(t.cart.blocked && speed === 0 && recede === null) : undefined;
      // The teardrop: an arrow while the player pushes, else why the cart stands.
      const point = standingOn(state, t);
      const token = point ? captureToken(state, point, true) : '';
      if (name === 'teardrop') return { image: 'progress_bar_pointer', scaleimage: '1', ...shown(false) };
      if (name === 'capping') return shown(token === null);
      if (name === 'blocked') return { image: 'progress_bar_nocap', ...shown(token !== null) };
      if (name === 'progresstext') return { labeltext: token ? captureWords(ctx.strings, token) : '', ...shown(token !== null) };
      return undefined;
    },
    draw(file, name) {
      const t = byFile.get(file);
      if (!t) return undefined;
      if (name === FRAME.toLowerCase()) return checkpoints(ctx, t);
      if (name === 'progressbar') return fill(t);
      if (name === 'escortteardrop') return pointer(ctx, t);
      // The teardrop's icons are set above; the cart has a `Blocked` of its own, which is not one.
      return name === 'blocked' || name === 'teardrop' ? NOTHING : undefined;
    },
  };
}

const NOTHING: Drawing = { key: '', layers: () => [] };

const recedeSeconds = ({ recedeIn }: HudPayload): number | null =>
  recedeIn && recedeIn > 0 && recedeIn <= RECEDE_COUNTDOWN ? Math.trunc(recedeIn) + 1 : null;

/** The point of `t`'s track the player is capturing by standing at the cart; only his own track shows one. */
function standingOn(state: HudState, t: Track) {
  const { local, match } = state;
  if (!local?.alive || match.win || (t.race && !t.top)) return undefined;
  const point = match.trackPoints?.find((p) => p.index === (local.capArea ?? -1));
  return point && (!t.race || point.group === t.cart.team - 2) ? point : undefined;
}

/** The points along the bar, under the cart (`CSimpleControlPoint`). */
function checkpoints(ctx: PartContext, t: Track): Drawing {
  const points = t.cart.checkpoints;
  const image = (owner: number | undefined, captured: boolean) => {
    const team = owner ?? (captured ? t.cart.team : 0);
    const name = team === TF_TEAM_RED ? 'red' : team === TF_TEAM_BLUE ? 'blue' : 'neutral';
    return `../hud/cart_point_${name}`;
  };
  return {
    under: t.race ? 'progressbar' : 'escortitempanel',
    key: points.map((p) => `${p.at}${p.owner ?? p.captured}`).join(),
    layers(at, brush) {
      const box = blockIf(ctx.source, t.race, 'SimpleControlPointTemplate');
      const bar = barOf(ctx, t);
      const size = t.race ? 12 : 28;
      const w = brush.px(box.num('wide', size));
      const h = brush.px(box.num('tall', size));
      const y = at.y + brush.px(box.num('ypos', t.race ? 114 : 111));
      const x = (d: number) => at.x + brush.px(bar.x) + Math.trunc(brush.px(bar.w) * d) - Math.trunc(w / 2);
      return [{ ops: points.map((p) => brush.image(image(p.owner, p.captured), { x: x(p.at), y, w, h })) }];
    },
  };
}

/** A race's line, filled in the cart's colour up to it (`CTFHudEscortProgressBar`). */
function fill(t: Track): Drawing | undefined {
  if (!t.race || t.cart.progress <= 0) return undefined;
  return {
    key: String(step(t.cart.progress)),
    layers(at, brush) {
      const w = Math.trunc(at.w * t.cart.progress);
      return [
        {
          ops: [
            brush.image(`../hud/cart_track_${t.team}_opaque`, { ...at, w }, { tint: { r: 255, g: 255, b: 255, a: 210 } }),
            brush.fill({ x: at.x + w - 1, y: at.y, w: 1, h: at.h }, { r: 245, g: 229, b: 196, a: 210 }),
          ],
        },
      ];
    },
  };
}

/** The teardrop's shape: the top 155 of its sheet's 256 rows (scripts/mod_textures.txt). */
function pointer(ctx: PartContext, t: Track): Drawing {
  return {
    under: 'blocked',
    key: 'pointer',
    layers(at, brush) {
      const shape = brush.place(propsFromMap({ xpos: '0', ypos: '0', ...sizeOf(ctx, t) }), at);
      return [{ ops: [brush.image('progress_bar_pointer', { ...shape, h: (shape.h * 256) / 155 })], clip: shape }];
    },
  };
}

function sizeOf(ctx: PartContext, t: Track): Record<string, string> {
  const p = blockIf(ctx.source, t.race, 'EscortItemPanel', 'EscortTeardrop', 'Teardrop');
  return { wide: p.get('wide') ?? '54', tall: p.get('tall') ?? '65' };
}

/** The light that falls on a cart that starts to move. */
export function cartSwoops(env: ElementEnv, moments: HudMoments): HudElement[] {
  const { state, source, still } = env;
  if (still || !state.local || state.local.team < TF_TEAM_RED) return [];
  const brush = new Brush(source, env.screen);
  return tracks(state).flatMap((t) => {
    const began = moments.carts[t.index];
    const age = began === null || began === undefined ? Infinity : state.now - began;
    if (age >= SWOOP_SECONDS) return [];
    const frame = frameOf({ source }, brush, t);
    const cart = cartX({ source }, t);
    // The middle of the light over the middle of the cart; it ends just under the bar.
    const [w, h, up, right] = t.race ? [20, 70, t.top ? 97 : 61, 2] : source.minmode ? [16, 70, 96, 4] : [24, 100, 138, 0];
    const at = {
      x: frame.x + brush.px(cart.x) - brush.px(12) + brush.px(right),
      y: frame.y + brush.px(cart.y) - brush.px(up),
      w: brush.px(w),
      h: brush.px(h),
    };
    return [swoop(brush, `cart-swoop-${t.index}`, at, age)];
  });
}

