/**
 * The control points at the bottom of the screen (`CHudControlPointIcons`, SDK `hud_controlpointicons.cpp`):
 * a box for each, in the rows of the map's layout, the capturing team's arrow swiping across it, the head
 * count, and the teardrop over the point the player stands on with what keeps him from taking it.
 *
 * The code places the boxes; what is in one comes from `controlpointicon.res`, the teardrop from
 * `controlpointprogressbar.res`, the gaps from `hudlayout.res`.
 */

import { propsFromMap } from '@/lib/tf2-hud/kv/props';
import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import { imagePath } from '@/lib/tf2-hud/scene/build';
import type { DrawOp } from '@/lib/tf2-hud/scene/types';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudControlPoint, HudState } from '../hud-state';
import { BLACK, Brush, layerElement, propsAt, remap, TAN, TEAM_FILL, type Layer } from './draw';
import { layoutBlock, type ElementEnv, type HudElement } from './elements';
import { localize } from './menus';
import type { HudMoments } from './moments';
import { step, ui } from './part';

const ICON_FILE = ui('controlpointicon');
const COUNTDOWN_FILE = ui('controlpointcountdown');
const BAR_FILE = ui('controlpointprogressbar');
export const CONTROL_POINT_FILES: readonly string[] = [ICON_FILE, COUNTDOWN_FILE, BAR_FILE];

const LAYOUT = { xpos: '0', ypos: '0', wide: '640', tall: '480', separator_width: '9', separator_height: '7', height_offset: '0' };
const ICONS = '../sprites/obj_icons/';
const NONE = propsFromMap({});

/** `STARTCAPANIM_ICON_SWITCH`, `FINISHCAPANIM_SWOOP_LENGTH`, the pulse after a capture, the highlight's fall. */
const PULSE_DELAY = 0.15;
const CAPTURE_PULSE = 0.2;
const FLASH_SECONDS = 0.5;
export const SWOOP_SECONDS = 0.4;

/* ───────────────────────── what is where ───────────────────────── */

type Teardrop = 'n' | 'ne' | 'nw';
interface Placed {
  point: HudControlPoint;
  rect: Rect;
  /** More than one row: the arrow goes up instead of across. */
  up: boolean;
  drop: Teardrop;
}

/** The rows of `team_control_point_master`'s layout: `3,1 2` is a pyramid. A point it leaves out is not shown. */
export function layoutRows(points: readonly HudControlPoint[], layout: string | undefined): HudControlPoint[][] {
  if (!layout) return points.length ? [[...points]] : [];
  const rows: HudControlPoint[][] = [];
  for (const line of layout.split(',')) {
    const row = line.split(/\s+/).flatMap((n) => points.find((p) => p.index === (Number.parseInt(n, 10) || 0) && n !== '') ?? []);
    // `PerformLayout` stops at the first empty row.
    if (!row.length) break;
    rows.push(row);
  }
  return rows;
}

function place(env: ElementEnv, brush: Brush, points: readonly HudControlPoint[]): Placed[] {
  const rows = layoutRows(points, env.state.match.capLayout);
  const { props } = layoutBlock(env, 'HudControlPointIcons', LAYOUT);
  const gapX = brush.px(props.num('separator_width', 9));
  const gapY = brush.px(props.num('separator_height', 7));
  const icon = propsAt(env.source, ICON_FILE, 'ControlPointIcon');
  const w = brush.px(icon?.num('wide', 33) ?? 33);
  const h = brush.px(icon?.num('tall', 33) ?? 33);
  const widths = rows.map((r) => gapX + r.length * (w + gapX));
  const widest = Math.max(gapX, ...widths);
  const left = Math.trunc((env.screen.w - widest) * 0.5);
  const top = Math.trunc(env.screen.h - (gapY + rows.length * (h + gapY)) - brush.px(props.num('height_offset', 0)));
  return rows.flatMap((row, line) => {
    const x = left + Math.trunc((widest - widths[line]) * 0.5) + gapX;
    return row.map((point, i): Placed => ({
      point,
      rect: { x: x + i * (w + gapX), y: top + gapY + line * (h + gapY), w, h },
      up: rows.length > 1,
      drop: line === 0 ? 'n' : (i + 1) / row.length > 0.5 ? 'ne' : 'nw',
    }));
  });
}

/* ───────────────────────── what a point says ───────────────────────── */

const mayTake = (p: HudControlPoint, team: number): boolean =>
  (team === TF_TEAM_RED ? p.canCapRed : p.canCapBlue) !== false && (team === TF_TEAM_RED ? p.mayCapRed : p.mayCapBlue) !== false;

/** `CControlPointIcon::IsPointLocked`: nobody who does not have it may take it. */
const lockedOut = (p: HudControlPoint): boolean => p.locked || ![TF_TEAM_RED, TF_TEAM_BLUE].some((t) => t !== p.owner && mayTake(p, t));

/** The seconds over a point that is about to open; null when it is not counting. */
const countdown = (p: HudControlPoint, state: HudState): number | null => {
  const left = p.unlocksIn === null || state.match.waiting ? 0 : Math.trunc(p.unlocksIn);
  return left >= 1 && left <= 5 ? left : null;
};

const capturing = (p: HudControlPoint): boolean => p.cappingTeam !== 0 && p.cappingTeam !== p.owner;

/** `TeamplayGameRules()->PointsMayBeCaptured`. */
const pointsOpen = ({ match: m }: HudState): boolean => !m.waiting && (m.roundState === 'running' || m.roundState === 'stalemate');

/** Why this player cannot take a point though his team may (`CTFGameRules::PlayerMayCapturePoint`). */
function refusal(state: HudState): string | null {
  const c = state.local?.conditions;
  if (!c) return null;
  if (c.cloaked) return 'Cant_cap_stealthed';
  if (c.ubered) return 'Cant_cap_invuln';
  if (c.stunned) return 'Cant_cap_stunned';
  if (c.disguised && c.disguiseTeam !== state.local?.team) return 'Cant_cap_disguised';
  return null;
}

const WORDS: Readonly<Record<string, string>> = {
  Team_Capture_Linear: 'Preceding\npoint\nnot owned!',
  Team_Capture_Blocked: 'Capture\nblocked\nby enemy',
  Team_Progress_Blocked: 'Progress\nblocked\nby enemy',
  Team_Blocking_Capture: 'Blocking\nenemy\ncapture!',
  Team_Reverting_Capture: 'Reverting\ncapture!',
  Team_Waiting_for_teammate: 'Waiting for\nteammate',
  Team_Cannot_Capture: "Your team can't\ncapture this!",
  Team_Capture_OwnPoint: 'Defend\nthis point.',
  Team_Capture_NotNow: 'No capturing\nat this time.',
  Team_Capture_Owned: 'Capture Point\nalready owned.',
  Cant_cap_stealthed: 'Cannot capture point\nwhile invisible.',
  Cant_cap_disguised: 'Cannot capture point\nwhile disguised.',
  Cant_cap_invuln: 'Cannot capture point\nwhile invulnerable.',
  Cant_cap_stunned: 'Cannot capture point\nwhile stunned.',
};

/**
 * What the teardrop says (`CControlPointProgressBar::UpdateBarText`, `CEscortStatusTeardrop::UpdateBarText`),
 * as a token without its `#`; null while the player is taking the point and it shows how far he is.
 */
export function captureToken(state: HudState, p: HudControlPoint, cart: boolean): string | null {
  const team = state.local?.team ?? 0;
  if (!p.blocked && capturing(p) && p.cappingTeam === team) return null;
  if (!pointsOpen(state)) return 'Team_Capture_NotNow';
  if (!cart && p.locked) return 'Team_Capture_NotNow';
  if (p.cappingTeam && p.cappingTeam !== team) {
    if (p.blocked) return 'Team_Blocking_Capture';
    if (!cart && !p.owner) return 'Team_Reverting_Capture';
  }
  if (p.owner === team) {
    const enemyMay = team === TF_TEAM_RED ? p.canCapBlue : p.canCapRed;
    return !cart && enemyMay === false ? 'Team_Capture_Owned' : 'Team_Capture_OwnPoint';
  }
  if (!cart && (team === TF_TEAM_RED ? p.mayCapRed : p.mayCapBlue) === false)
    return state.match.mode === 'arena' ? 'Team_Capture_NotNow' : 'Team_Capture_Linear';
  const why = refusal(state);
  if (why) return why;
  if (cart) return p.cappingTeam === team ? 'Team_Progress_Blocked' : '';
  if (p.cappingTeam === team) return 'Team_Capture_Blocked';
  if ((team === TF_TEAM_RED ? p.canCapRed : p.canCapBlue) === false) return 'Team_Cannot_Capture';
  return 'Team_Waiting_for_teammate';
}

export const captureWords = (strings: ReadonlyMap<string, string>, token: string): string => (token ? localize(strings, token, WORDS[token] ?? '') : '');

/* ───────────────────────── drawing ───────────────────────── */

/** The icon of a point's owner, `_locked` while nobody may take it. */
function baseIcon(p: HudControlPoint, state: HudState): string {
  const team = p.owner === TF_TEAM_RED ? 'red' : p.owner === TF_TEAM_BLUE ? 'blu' : 'neutral';
  const icon = p.icon ? `../${p.icon.replace(/\\/g, '/').replace(/^\/|\.vmt$/gi, '')}` : `${ICONS}icon_obj_${team}`;
  const opening = p.unlocksIn !== null && !state.match.waiting && Math.trunc(p.unlocksIn) < 6;
  return lockedOut(p) && !opening ? `${icon}_locked` : icon;
}

/** Where the arrow's picture is over the box: it enters at one side and has left at the other when the point falls. */
export function swipe(rect: Rect, team: number, up: boolean, progress: number): Rect {
  const body = 48 / 69;
  const head = 15 / 69;
  const mix = (a: number, b: number) => a + (b - a) * progress;
  // Texture coordinates at the box's two edges, then where 0 and 1 fall.
  const span = (from: number, to: number, at: number, size: number): [number, number] => {
    const p0 = at + (-from / (to - from)) * size;
    const p1 = at + ((1 - from) / (to - from)) * size;
    return [Math.min(p0, p1), Math.abs(p1 - p0)];
  };
  if (up) {
    const [y, h] = span(mix(-body - 0.07, head - 0.07), mix(0.07, body - 0.07), rect.y, rect.h);
    return { ...rect, y, h };
  }
  const [x, w] =
    team === TF_TEAM_RED
      ? span(mix(0.9 + body, 1.1 - head), mix(0.9, 0), rect.x, rect.w)
      : span(mix(0.9, 0), mix(0.9 + body, 1.1 - head), rect.x, rect.w);
  return { ...rect, x, w };
}

/** The boxes, and what falls or flashes when one is taken. */
export function controlPoints(env: ElementEnv, moments: HudMoments): HudElement[] {
  const { state, still } = env;
  const m = state.match;
  if (state.mvm || state.freezecam || m.mode === 'pl') return [];
  const points = m.controlPoints.filter((p) => p.inMiniRound !== false);
  if (!points.length) return [];
  const brush = new Brush(env.source, env.screen);
  const boxes = place(env, brush, points);
  const has = (raw: string) => !!env.images?.get(imagePath(raw));
  const age = (at: number | null | undefined) => (at === null || at === undefined ? Infinity : state.now - at);
  const elements = boxes.flatMap((box): HudElement[] => {
    const { point: p, rect } = box;
    const when = moments.points.get(p.index);
    const out: HudElement[] = [];
    const taken = age(when?.capturedAt);
    if (!still && taken < CAPTURE_PULSE) {
      const size = 1 + 2 * (1 - taken / CAPTURE_PULSE);
      const at = { x: rect.x + (rect.w * (1 - size)) / 2, y: rect.y + (rect.h * (1 - size)) / 2, w: rect.w * size, h: rect.h * size };
      out.push(layerElement(`cp-pulse-${p.index}`, -1, `${step(size)}`, brush, () => [{ ops: [brush.image(`${ICONS}icon_obj_white`, at)] }]));
    }
    const enemy = capturing(p) && p.cappingTeam !== state.local?.team && (state.local?.team ?? 0) >= TF_TEAM_RED;
    const flash = still ? 0 : flashOf(p, state.now, when?.cappingSince ?? null, taken, enemy);
    const images = [baseIcon(p, state), swipeImage(p, box.up), ...(p.overlay ? [`../${p.overlay}`] : [])];
    const key = [
      ...images.map((i) => `${i}${has(i)}`),
      p.owner,
      p.cappingTeam,
      Math.round(p.progress * 200),
      p.cappers,
      countdown(p, state),
      step(flash),
      box.up,
      rect.x,
      rect.y,
    ].join();
    out.push(layerElement(`cp-${p.index}`, 0, key, brush, () => drawBox(brush, box, state, flash, has)));
    const fall = age(when?.cappingSince);
    if (enemy && !still && fall < SWOOP_SECONDS) out.push(swoop(brush, `cp-swoop-${p.index}`, highlight(brush, rect), fall));
    return out;
  });
  const here = boxes.find((b) => b.point.index === (state.local?.capArea ?? -1));
  if (here && state.local?.alive && !m.win) elements.push(teardrop(env, brush, here));
  return elements;
}

/** The highlight over a box: three quarters of the screen tall, ending with it. */
function highlight(brush: Brush, icon: Rect): Rect {
  const h = Math.trunc(brush.screen.h * 0.75);
  return { x: icon.x + 2, y: icon.y - h, w: icon.w - 4, h: h + icon.h - 2 };
}

/** A light falling down `at` (`CControlPointIconSwoop`). */
export function swoop(brush: Brush, id: string, at: Rect, age: number): HudElement {
  const y = at.y + Math.trunc((at.h * age) / SWOOP_SECONDS);
  return { ...layerElement(id, 10, `${y},${at.x}`, brush, () => [{ ops: [brush.image(`${ICONS}capture_highlight`, { ...at, y })], clip: at }]), clear: false };
}

const swipeImage = (p: HudControlPoint, up: boolean): string =>
  `${ICONS}icon_obj_cap_${p.cappingTeam === TF_TEAM_BLUE ? 'blu' : 'red'}${up ? '_up' : ''}`;

/** The white over a box, 0…1 (`CControlPointIconPulseable::PaintBackground`). */
function flashOf(p: HudControlPoint, now: number, since: number | null, taken: number, enemy: boolean): number {
  const beat = (t: number, speed: number) => (t > 0 ? Math.abs(Math.sin(t * speed)) : 0);
  if (capturing(p) && since !== null) return beat(now - since - (enemy ? PULSE_DELAY : 0), remap(p.progress, 0, 1, 2, 5, true));
  const t = taken - CAPTURE_PULSE;
  return t < FLASH_SECONDS ? beat(t, 20) : 0;
}

function drawBox(brush: Brush, box: Placed, state: HudState, flash: number, has: (raw: string) => boolean): Layer[] {
  const { point: p, rect } = box;
  const part = (name: string) => propsAt(brush.source, ICON_FILE, name) ?? NONE;
  const icon = baseIcon(p, state);
  const layers: Layer[] = [];
  if (has(icon)) layers.push({ ops: [brush.image(icon, rect)] });
  else {
    // The box itself, until its picture is there.
    const line = Math.max(1, brush.px(1.5));
    const inner = { x: rect.x + line, y: rect.y + line, w: rect.w - 2 * line, h: rect.h - 2 * line };
    layers.push({
      ops: [brush.fill(rect, TAN, brush.px(4)), brush.fill(inner, TEAM_FILL[p.owner] ?? TEAM_FILL[0], brush.px(3))],
      alpha: lockedOut(p) && countdown(p, state) === null ? 0.6 : 1,
    });
  }
  if (flash > 0) layers.push({ ops: [brush.image(`${ICONS}icon_obj_white`, rect)], alpha: flash });
  if (capturing(p)) {
    const at = swipe(rect, p.cappingTeam, box.up, p.progress);
    const image = swipeImage(p, box.up);
    // RED's arrow comes from the right: the same picture the other way round.
    const turned = !box.up && p.cappingTeam === TF_TEAM_RED;
    const op: DrawOp = has(image) ? brush.image(image, at, turned ? { rotate: 3 } : {}) : brush.fill(at, TEAM_FILL[p.cappingTeam] ?? TAN);
    layers.push({ ops: [op], clip: rect });
    if (p.cappers > 0) {
      const man = brush.place(part('CapPlayerImage'), rect);
      const x = Math.trunc((rect.w - man.w) * 0.5) - (p.cappers > 1 ? brush.px(4) : 0);
      const ops: DrawOp[] = [
        brush.image(part('CapPlayerImage').get('image') ?? 'capture_icon', { ...man, x: rect.x + x, y: rect.y + Math.trunc((rect.h - man.h) * 0.5) }),
      ];
      if (p.cappers > 1) {
        const label = part('CapNumPlayers');
        const words = brush.words(label.get('labeltext') ?? 'x%numcappers%', new Map([['numcappers', String(p.cappers)]]));
        ops.push(brush.text(brush.place(label, rect), words, { font: label.get('font'), color: BLACK, align: 'left' }));
      }
      layers.push({ ops, clip: rect });
    }
  }
  if (p.overlay) layers.push({ ops: [brush.image(`../${p.overlay}`, brush.place(part('OverlayImage'), rect))], clip: rect });
  const left = countdown(p, state);
  if (left !== null) {
    const label = propsAt(brush.source, COUNTDOWN_FILE, 'CapCountdownLabel');
    layers.push({ ops: [brush.text(rect, String(left), { font: label?.get('font') ?? 'HudFontMedium', color: brush.color(label?.get('fgcolor')) })] });
  }
  return layers;
}

const TEARDROP: Readonly<Record<Teardrop, string>> = {
  n: 'progress_bar_pointer',
  ne: 'progress_bar_pointer_right',
  nw: 'progress_bar_pointer_left',
};
const barImage = (team: number): string => (team === TF_TEAM_RED ? 'progress_bar_red' : team === TF_TEAM_BLUE ? 'progress_bar_blu' : 'progress_bar');

/** The pointer over the point the player stands on: how far the capture is, or what stops it. */
function teardrop(env: ElementEnv, brush: Brush, box: Placed): HudElement {
  const { state } = env;
  const { point: p, rect: icon, drop } = box;
  const token = captureToken(state, p, false);
  const words = token === null ? '' : captureWords(env.source.strings, token);
  const key = [icon.x, icon.y, drop, token, words, p.owner, p.cappingTeam, token === null ? step(p.progress) : ''].join();
  return layerElement('cp-teardrop', 20, key, brush, () => {
    const part = (name: string) => propsAt(brush.source, BAR_FILE, name) ?? NONE;
    const frame = part('ControlPointProgressBar');
    const w = brush.px(frame.num('wide', 100));
    const h = brush.px(frame.num('tall', 65));
    const pointer = part('Teardrop');
    const edge = Math.trunc((w - brush.px(pointer.num('wide', 54))) * 0.5);
    const x = drop === 'n' ? icon.x - Math.trunc((w - icon.w) * 0.5) : drop === 'ne' ? icon.x + icon.w - edge : icon.x - w + edge;
    const at: Rect = { x, y: icon.y - h, w, h };
    const shape = brush.place(drop === 'n' ? pointer : part('TeardropSide'), at);
    // The upright pointer is the top 155 of its sheet's 256 rows (scripts/mod_textures.txt).
    const picture = drop === 'n' ? { ...shape, h: (shape.h * 256) / 155 } : shape;
    const layers: Layer[] = [{ ops: [brush.image(TEARDROP[drop], picture)], clip: shape }];
    if (token === null) {
      const ring = brush.place(part('ProgressBar'), at);
      layers.push({ ops: [brush.image(barImage(p.cappingTeam), ring), brush.image(barImage(p.owner), ring, { pie: 1 - p.progress })] });
    } else {
      const label = part('ProgressText');
      const text = brush.text(brush.place(label, at), words, { font: label.get('font'), color: brush.color('Label.TextColor'), wrap: true });
      layers.push({ ops: [brush.image('progress_bar_nocap', brush.place(part('Blocked'), at)), text] });
    }
    return layers;
  });
}

