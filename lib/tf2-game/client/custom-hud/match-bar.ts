/**
 * The bar at the top of the screen (`hudmatchstatus.res` with `if_match`, SDK `CTFHudMatchStatus`): its frame,
 * the round counter with a light for every round won, and the portrait of everyone on either side
 * (`CTFTeamStatus`). The clock in the middle of it is `objective.ts`'s. Mann vs. Machine has none of it.
 */

import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import { propsFromMap, type Props } from '@/lib/tf2-hud/kv/props';
import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import type { DrawOp } from '@/lib/tf2-hud/scene/types';
import type { HudScoreRow } from '../hud-state';
import { intersection, propsAt, remap, type Brush, type Drawing, type Layer } from './draw';
import { looksDead } from './moments';
import { since, step, ui, type HudPart, type PartContext } from './part';

export const MATCH_FILE = ui('hudmatchstatus');
export const ROUND_COUNTER_FILE = ui('hudroundcounter');

/** `g_nMaxSupportedRounds`. */
const MAX_ROUNDS = 5;
/** What Valve's own matchmaking and tournaments add: the doors, the round sign, the rank labels. */
const NOT_OURS: ReadonlySet<string> = new Set([
  'roundsignmodel',
  'matchdoors',
  'countdownlabel',
  'countdownlabelshadow',
  'frontparticlepanel',
  'rankuplabel',
  'rankupshadowlabel',
  'blueteampanel',
  'redteampanel',
]);

/** `g_pszItemClassImagesRed`; the BLU ones add `_blue`, a dead player's `_grey`. */
const PORTRAIT: Readonly<Record<number, string>> = {
  1: 'scout',
  2: 'sniper',
  3: 'soldier',
  4: 'demoman',
  5: 'medic',
  6: 'heavy',
  7: 'pyro',
  8: 'spy',
  9: 'engineer',
};

export function portraitImage(cls: number, team: number, dead: boolean): string {
  const name = PORTRAIT[cls];
  if (!name) return 'class_portraits/silhouette_alpha';
  return `class_portraits/${name}${team === TF_TEAM_BLUE ? '_blue' : ''}${dead ? '_grey' : ''}_alpha`;
}

/** The round scores the bar and the win panel show: the ones from before a win for its first two seconds. */
export function shownScores(state: PartContext['state']): { red: number; blue: number } {
  const { win, redScore, blueScore } = state.match;
  if (win?.roundComplete !== false && win && (win.since ?? Infinity) < 2)
    return { red: win.redScoreBefore ?? win.redScore, blue: win.blueScoreBefore ?? win.blueScore };
  return { red: redScore, blue: blueScore };
}

export function matchBar(ctx: PartContext): HudPart {
  const { state } = ctx;
  if (state.mvm) return { gate: (file, name) => (file === MATCH_FILE && NOT_OURS.has(name) ? false : undefined) };
  const rows = portraitRows(ctx);
  return {
    files: [MATCH_FILE],
    conditions: ['if_match'],
    gate(file, name) {
      if (file !== MATCH_FILE) return undefined;
      if (NOT_OURS.has(name)) return false;
      if (name === 'roundcounter' || name === 'teamstatus') return true;
      return undefined;
    },
    embeds: (file, name) => (file === MATCH_FILE && name === 'roundcounter' ? [{ file: ROUND_COUNTER_FILE }] : undefined),
    draw(file, name) {
      if (file !== MATCH_FILE) return undefined;
      if (name === 'roundcounter') return roundLights(ctx);
      if (name === 'teamstatus' && rows.length) return portraits(ctx, rows);
      return undefined;
    },
  };
}

function roundLights({ state }: PartContext): Drawing | undefined {
  const limit = state.match.winLimit ?? 0;
  if (limit <= 0) return undefined;
  const { red, blue } = shownScores(state);
  return {
    key: [limit, red, blue].join(),
    layers(at, brush) {
      const own = propsAt(brush.source, ROUND_COUNTER_FILE, 'RoundCounter');
      const start = brush.px(own?.num('indicator_start_offset', 4) ?? 4);
      const each = Math.trunc(brush.px(own?.num('indicator_max_wide', 30) ?? 30) / limit);
      const ops: DrawOp[] = [];
      const row = (block: string, fallback: string, size: number, count: number, side: -1 | 1) => {
        const p = propsAt(brush.source, ROUND_COUNTER_FILE, 'RoundCounter', block);
        const w = brush.px(p?.num('wide', size) ?? size);
        const h = brush.px(p?.num('tall', size) ?? size);
        const y = at.y + brush.px(p?.num('ypos', 0) ?? 0);
        for (let i = 0; i < Math.min(MAX_ROUNDS, limit, count); i++) {
          const x = at.x + Math.trunc(at.w / 2) + side * (start + each * i + Math.trunc(each / 2)) - Math.trunc(w / 2);
          ops.push(brush.image(p?.get('image') ?? fallback, { x, y, w, h }));
        }
      };
      row('RoundIndicatorPanel_kv', '../hud/comp_round_counter_dot_bg', 6, limit, -1);
      row('RoundIndicatorPanel_kv', '../hud/comp_round_counter_dot_bg', 6, limit, 1);
      row('RoundWinPanelBlue_kv', '../hud/comp_round_counter_light_blue', 17, blue, -1);
      row('RoundWinPanelRed_kv', '../hud/comp_round_counter_light_red', 17, red, 1);
      return [{ ops }];
    },
  };
}

interface Portrait {
  row: HudScoreRow;
  /** How many places out from the clock: 0 is the innermost. */
  place: number;
  image: string;
  dead: boolean;
  /** 0 with the death card tucked behind the portrait, 1 with it hanging below. */
  drop: number;
  health: number;
  respawn: string;
}

/** Everyone on a team, seen from ours (`CTFTeamStatusPlayerPanel::Update`). */
function portraitRows(ctx: PartContext): Portrait[] {
  const { state, moments } = ctx;
  const local = state.local;
  if (!local || local.team < TF_TEAM_RED) return [];
  const placed: Record<number, number> = {};
  return [...state.scoreboard]
    .filter((r) => r.team === TF_TEAM_RED || r.team === TF_TEAM_BLUE)
    .sort((a, b) => a.id - b.id)
    .map((row) => {
      const ours = row.team === local.team;
      const dead = looksDead(row) || !row.cls;
      const moment = moments.players.get(row.id);
      const n = (placed[row.team] ??= row.team === local.team && state.scoreboard.some((r) => r.isLocal) ? 1 : 0);
      if (!row.isLocal) placed[row.team] = n + 1;
      // An enemy is a silhouette until he dies: then it shows as what.
      const cls = ours ? row.cls : dead ? (row.feigning ? row.cls : (moment?.diedAs ?? 0)) : 0;
      const p = since(ctx, moment?.changedAt, 0.2) ** 2;
      const wait = Math.trunc(row.respawnIn ?? 0);
      return {
        row,
        place: row.isLocal ? 0 : n,
        image: portraitImage(cls, row.team, dead),
        dead,
        drop: dead ? p : 1 - p,
        health: ours && !dead && (row.health ?? 0) > 0 && row.maxHealth ? step((row.health ?? 0) / row.maxHealth) : 0,
        respawn: ours && dead && row.cls && wait > 0 ? String(wait) : '',
      };
    });
}

function portraits(ctx: PartContext, rows: readonly Portrait[]): Drawing {
  return {
    key: rows
      .map((p) => [p.row.id, p.row.team, p.row.isLocal, p.place, p.image, step(p.drop), p.health, p.respawn].join())
      .join(';'),
    layers: (at, brush) => rows.flatMap((p) => portrait(at, brush, p, rows.filter((q) => q.row.team === p.row.team).length)),
  };
}

const RED_LOCAL = '195 169 168 255';
const BLUE_LOCAL = '168 169 195 255';

function portrait(at: Rect, brush: Brush, p: Portrait, count: number): Layer[] {
  const blue = p.row.team === TF_TEAM_BLUE;
  const block = (...path: string[]): Props => propsAt(brush.source, MATCH_FILE, 'TeamStatus', ...path) ?? NONE;
  const status = block();
  const kv = block('playerpanels_kv');
  // Both sides grow outwards from the clock; seven or more on a side share the width.
  const side = blue ? 'team1' : 'team2';
  const base = status.get(`${side}_base_x`) ?? (blue ? 'c-45' : 'c47');
  const edge = at.x + Math.trunc(at.w / 2) + brush.px(Number.parseFloat(base.replace(/^c/i, '')) || 0);
  const gap = Math.trunc(remap(count, 6, 12, brush.px(status.num('6v6_gap', 4)), brush.px(status.num('12v12_gap', 1)), true));
  const max = brush.px(status.num('max_size', 19));
  const w = count <= 6 ? max : Math.trunc((brush.px(status.num(`${side}_max_expand`, 133)) - gap * (count - 1)) / count);
  const out = (w + gap) * p.place;
  const west = (status.get(`${side}_grow_dir`) ?? (blue ? 'west' : 'east')).toLowerCase() === 'west';
  const panel: Rect = { x: west ? edge - out - w : edge + out, y: at.y, w, h: brush.px(kv.num('tall', 50)) };
  const place = (name: string) => brush.place(block('playerpanels_kv', name), panel);

  const ops: DrawOp[] = [];
  const image = place('classimage');
  if (p.drop > 0) {
    const dy = (units: number) => Math.round(brush.px(units) * p.drop);
    const card = place('DeathPanel');
    const skull = place('SkullPanel');
    ops.push(brush.image(blue ? '../hud/comp_player_status_blue' : '../hud/comp_player_status', { ...card, y: panel.y + dy(19) }));
    ops.push(brush.image('../hud/comp_player_status_skull', { ...skull, y: panel.y + dy(20) }));
  }
  const colour = p.row.isLocal
    ? (kv.get(`color_portrait_bg_${blue ? 'blue' : 'red'}_local_player`) ?? (blue ? BLUE_LOCAL : RED_LOCAL))
    : kv.get(`color_portrait_bg_${blue ? 'blue' : 'red'}${p.dead ? '_dead' : ''}`);
  ops.push(brush.fill(place('classimagebg'), brush.color(colour, BLACK_BG)));
  ops.push(brush.image(p.image, image));
  if (p.health > 0) {
    const bar = place('healthbar');
    const level = p.health > kv.num('percentage_health_med', 0.6) ? 'high' : p.health > kv.num('percentage_health_low', 0.3) ? 'med' : 'low';
    const part = (f: number): Rect => ({ ...bar, w: Math.round(bar.w * Math.min(1, f)) });
    ops.push(brush.fill(bar, brush.color(block('playerpanels_kv', 'healthbar').get('bgcolor_override'), BAR_BG)));
    ops.push(brush.fill(part(p.health), brush.color(kv.get(`color_bar_health_${level}`), BAR_FG)));
    if (p.health > 1)
      ops.push(brush.fill(part(p.health - 1), brush.color(block('playerpanels_kv', 'overhealbar').get('fgcolor_override'), OVERHEAL)));
  }
  if (p.respawn && p.drop > 0) {
    const label = block('playerpanels_kv', 'respawntime');
    const r = place('respawntime');
    ops.push(
      brush.text({ ...r, y: panel.y + Math.round(brush.px(21) * p.drop) }, p.respawn, {
        font: label.get('font'),
        color: brush.color(label.get('fgcolor_override') ?? label.get('fgcolor') ?? 'Label.TextColor'),
      }),
    );
  }
  return [{ ops, clip: intersection(panel, at) }];
}

const NONE: Props = propsFromMap({});
const BLACK_BG = { r: 0, g: 0, b: 0, a: 255 };
const BAR_BG = { r: 80, g: 80, b: 80, a: 255 };
const BAR_FG = { r: 84, g: 191, b: 58, a: 255 };
const OVERHEAL = { r: 255, g: 255, b: 255, a: 160 };
