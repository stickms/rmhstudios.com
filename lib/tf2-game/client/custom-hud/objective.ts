/**
 * The clocks and the flag panel, drawn from the HUD's files.
 *
 * The round's clock is `ObjectiveStatusTimePanel` of `hudmatchstatus.res` (its time), which loads
 * `hudobjectivetimepanel.res` into itself (background, ring, the labels under it) — SDK `CTFHudTimeStatus`.
 * King of the Hill has one for each team instead (`hudobjectivekothtimepanel.res`). The flags are
 * `hudobjectiveflagpanel.res` (`CTFHudFlagObjectives`), whose two `CTFFlagStatus` panels each load
 * `flagstatus.res`: a compass towards the flag, the briefcase, its state. In Mann vs. Machine the same
 * panel shows the bomb while a wave runs, and there is no round clock.
 */

import { ANGLE_KEY, RING_KEY, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import { mergeProps, propsFromMap, type Props } from '@/lib/tf2-hud/kv/props';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import { formatClock, type HudFlag, type HudFlagStatus, type HudState } from '../hud-state';
import { propsAt, remap, type Drawing } from './draw';
import { shownScores, MATCH_FILE } from './match-bar';
import { TIME_ADDED_SECONDS, type TimeAdded } from './moments';
import { shown, step, ui, type HudPart, type Overrides, type PartContext } from './part';

export const FLAG_FILE = ui('hudobjectiveflagpanel');
export const KOTH_FILE = ui('hudobjectivekothtimepanel');
const TIME_PANEL_FILE = ui('hudobjectivetimepanel');
const FLAG_STATUS_FILE = ui('flagstatus');
/** Files they load into their panels. */
export const OBJECTIVE_EMBEDDED_FILES: readonly string[] = [TIME_PANEL_FILE, FLAG_STATUS_FILE];

const TIME_PANEL = 'objectivestatustimepanel';

/* ───────────────────────── the clocks ───────────────────────── */

/** A clock shows whole seconds left, the one running not counted (`(int)GetTimeRemaining()`). */
export const clockText = (seconds: number): string => formatClock(Math.floor(seconds));

/** The label under a clock: one at a time, the later ones over the earlier. */
type ClockTag = 'setup' | 'waitingforplayers' | 'suddendeath' | 'overtime';
const TAGS: readonly ClockTag[] = ['setup', 'waitingforplayers', 'suddendeath', 'overtime'];

/** `CTFHudTimeStatus::SetExtraTimePanels`; `left` is the clock's own time, which decides in King of the Hill. */
function tagOf(state: HudState, overtime: boolean, left: number): ClockTag | null {
  const m = state.match;
  if (overtime && (m.mode !== 'koth' || left <= 0)) return 'overtime';
  if (m.roundState === 'stalemate' && m.mode !== 'arena') return 'suddendeath';
  if (m.waiting) return 'waitingforplayers';
  return m.timer?.setup ? 'setup' : null;
}

/** What is under the clocks now, for the animations that pulse it. */
export function clockTags(state: HudState): ReadonlySet<ClockTag> {
  const { timer, koth, mode, waiting } = state.match;
  const tags =
    mode === 'koth' && koth && !waiting
      ? [koth.red, koth.blue].map((left) => tagOf(state, !!koth.overtime, left))
      : timer
        ? [tagOf(state, timer.overtime, timer.remaining)]
        : [];
  return new Set(tags.filter((t) => t !== null));
}

const timePanel = (team: number, tag: ClockTag | null, left: number, length: number): SceneEmbed => ({
  file: TIME_PANEL_FILE,
  panels: {
    timepanelbg: { image: `../hud/objectives_timepanel_${team === TF_TEAM_RED ? 'red' : 'blue'}_bg` },
    timepanelprogressbar: { [RING_KEY]: (length > 0 ? Math.min(1, Math.floor(left) / length) : 1).toFixed(3) },
    ...Object.fromEntries(TAGS.flatMap((t) => [`${t}label`, `${t}bg`].map((name) => [name, shown(t === tag)]))),
  },
});

/** The round clock and King of the Hill's two; none in Mann vs. Machine or the freeze cam. */
export function clocks(ctx: PartContext): HudPart {
  const { state, moments } = ctx;
  const { timer, koth, mode, waiting } = state.match;
  const seen = !state.mvm && !state.freezecam;
  const main = seen && timer && (mode !== 'koth' || waiting) ? timer : null;
  const both = seen && mode === 'koth' && koth && !waiting ? koth : null;
  const sides = {
    bluetimer: { team: TF_TEAM_BLUE, left: both?.blue ?? 0, length: both?.blueLength ?? 0, added: moments.timeAdded.blue },
    redtimer: { team: TF_TEAM_RED, left: both?.red ?? 0, length: both?.redLength ?? 0, added: moments.timeAdded.red },
  };
  const sideOf = (name: string) => (name === 'bluetimer' || name === 'redtimer' ? sides[name] : undefined);
  return {
    files: both ? [KOTH_FILE] : [],
    gate(file, name) {
      if (file === MATCH_FILE && name === TIME_PANEL) return !!main;
      // `UpdateActiveTeam`: the match bar lights the running clock itself instead of moving a card behind it.
      if (file === KOTH_FILE && name === 'activetimerbg') return false;
      return undefined;
    },
    embeds(file, name) {
      if (main && file === MATCH_FILE && name === TIME_PANEL)
        return [timePanel(state.local?.team ?? 0, tagOf(state, main.overtime, main.remaining), main.remaining, main.length)];
      const side = both && file === KOTH_FILE ? sideOf(name) : undefined;
      return side && [timePanel(side.team, tagOf(state, !!both?.overtime, side.left), side.left, side.length)];
    },
    overrides(file, name, parent): Overrides | undefined {
      if (name !== 'timepanelvalue') return undefined;
      if (main && file === MATCH_FILE) return { labeltext: clockText(main.remaining) };
      const side = both && file === KOTH_FILE ? sideOf(parent) : undefined;
      if (!side) return undefined;
      const color = clockColour(ctx, both?.active === side.team);
      return { labeltext: clockText(side.left), fgcolor: color, fgcolor_override: color };
    },
    draw(file, name) {
      if (main && file === MATCH_FILE && name === TIME_PANEL) return timeAdded(ctx, file, 'ObjectiveStatusTimePanel', moments.timeAdded.main);
      if (both && file === KOTH_FILE && sideOf(name))
        return timeAdded(ctx, file, name === 'bluetimer' ? 'BlueTimer' : 'RedTimer', sideOf(name)?.added ?? []);
      return undefined;
    },
  };
}

const LIT = [235, 226, 202];
const DIM = [142, 134, 115];
/** `ActiveTimerHighlight`: [from, seconds, to lit]. */
const HIGHLIGHT = [
  [0.1, 0.1, 1],
  [0.3, 0.1, 0],
  [0.5, 0.1, 1],
  [0.7, 0.1, 0],
  [0.9, 0.1, 1],
  [1.1, 0.1, 0],
  [1.3, 0.3, 1],
] as const;

/**
 * A King of the Hill clock's colour. The scripts animate `TimePanelValue` of one panel or the other
 * (`StartAnimationSequence( m_pRedPanel, … )`); both have that name, so the two sequences are played here.
 */
function clockColour({ state, moments, still }: PartContext, active: boolean): string {
  const t = moments.clockChangedAt === null || still ? Infinity : state.now - moments.clockChangedAt;
  let lit = active ? 1 : 0;
  if (!active) lit = Math.max(0, 1 - t / 0.4);
  else if (t < 1.6) {
    lit = 0;
    for (const [from, seconds, to] of HIGHLIGHT) if (t >= from) lit += (to - lit) * Math.min(1, (t - from) / seconds);
  }
  return `${LIT.map((v, i) => Math.round(DIM[i] + (v - DIM[i]) * lit)).join(' ')} 255`;
}

/** "+0:30" sliding past the clock, green for time added and red for time taken (`CTFHudTimeStatus::Paint`). */
function timeAdded({ state, source }: PartContext, file: string, panel: string, items: readonly TimeAdded[]): Drawing | undefined {
  const live = items.map((d) => ({ ...d, age: (state.now - d.at) / TIME_ADDED_SECONDS })).filter((d) => d.age >= 0 && d.age < 1);
  if (!live.length) return undefined;
  return {
    key: live.map((d) => `${d.seconds}@${step(d.age)}`).join(),
    layers(at, brush) {
      const own = propsAt(source, file, panel) ?? NONE;
      const p: Props = mergeProps(own, propsAt(source, file, panel, 'if_match') ?? NONE);
      const start = p.num('delta_item_start_y', 12);
      const end = p.num('delta_item_end_y', 50);
      return live.map((d) => {
        const y = at.y + Math.trunc(brush.px(start) + (brush.px(end) - brush.px(start)) * d.age);
        const colour = d.seconds > 0 ? (p.get('PositiveColor') ?? '0 255 0 255') : (p.get('NegativeColor') ?? '255 0 0 255');
        const words = `${d.seconds > 0 ? '+' : '-'}${formatClock(Math.abs(d.seconds))}`;
        const rect = { x: at.x + brush.px(p.num('delta_item_x', 35)), y, w: at.w, h: brush.px(30) };
        const color = brush.color(colour);
        const text = brush.text(rect, words, { font: p.get('delta_item_font') ?? 'HudFontMediumSmall', color, align: 'left', valign: 'top' });
        return { ops: [text], alpha: remap(d.age, 0.5, 1, 1, 0, true) };
      });
    },
  };
}

const NONE = propsFromMap({});

/* ───────────────────────── the flags ───────────────────────── */

const STATUS_ICON: Readonly<Record<HudFlagStatus, string>> = {
  home: 'home',
  stolen: 'moving',
  dropped: 'dropped',
};

const flagStatus = (panels: SceneEmbed['panels']): readonly SceneEmbed[] => [{ file: FLAG_STATUS_FILE, panels }];
const compass = (name: string, bearing: number | undefined) => ({
  image: `../hud/objectives_flagpanel_compass_${name}`,
  [ANGLE_KEY]: String(bearing ?? 0),
});

/** The flags' panel, or the bomb's; nothing where there is neither. */
export function flags(ctx: PartContext): HudPart {
  const { state } = ctx;
  const { mvm, match: m, local } = state;
  if (mvm) {
    if (mvm.phase !== 'wave' && mvm.phase !== 'tank') return {};
    const carried = mvm.bombCarried !== false;
    // The compass flashes red while the bomb is close to the hatch.
    const red = carried && !!mvm.bombAlarm && !ctx.still && Math.floor(state.now / 0.2) % 2 === 1;
    const bomb = flagStatus({
      arrow: compass(red ? 'grey_with_red' : 'grey', mvm.bombBearing),
      briefcase: { image: carried ? '../hud/bomb_carried' : '../hud/bomb_dropped' },
    });
    return {
      files: [FLAG_FILE],
      conditions: ['if_hybrid_single', 'if_mvm'],
      embeds: (file, name) => (file === FLAG_FILE && name === 'blueflag' ? bomb : undefined),
      gate(file, name) {
        if (file !== FLAG_FILE) return undefined;
        if (name === 'blueflag') return !state.freezecam;
        return name === 'redflag' || EXTRAS.has(name) ? false : undefined;
      },
    };
  }
  // The win panel hides the objectives' status (`HideLowerPriorityHudElementsInGroup("mid")`).
  if (m.mode !== 'ctf' || m.flags.length === 0 || m.win) return {};
  const of = (team: number) => m.flags.find((f) => f.team === team);
  const watched = !local?.alive && local?.spectating?.inEye ? local.spectating : null;
  const status = (f: HudFlag, team: 'red' | 'blue') =>
    flagStatus({
      // Through its carrier's eyes the compass would point at himself.
      arrow: compass(watched && f.carrierId === watched.id ? `${team}_noArrow` : team, f.bearing),
      statusicon: { image: `../hud/objectives_flagpanel_ico_flag_${STATUS_ICON[f.status]}` },
    });
  const blue = of(TF_TEAM_BLUE);
  const red = of(TF_TEAM_RED);
  const mine = m.flags.find((f) => f.carriedByLocal);
  const watchedCarries = !!watched && m.flags.some((f) => f.status === 'stolen' && f.carrierId === watched.id);
  const embeds = { blueflag: blue && status(blue, 'blue'), redflag: red && status(red, 'red') };
  const isFlag = (name: string): name is keyof typeof embeds => name in embeds;
  // `tf_flag_caps_per_round 0`: the panel counts the teams' scores, to no limit.
  const perRound = m.flagCapLimit > 0;
  const scores = perRound ? { red: m.redFlagCaps, blue: m.blueFlagCaps } : shownScores(state);
  return {
    files: [FLAG_FILE],
    conditions: blue && red ? [] : ['if_hybrid_single'],
    vars: new Map([
      ['bluescore', String(scores.blue)],
      ['redscore', String(scores.red)],
      ['rounds', String(m.flagCapLimit)],
    ]),
    embeds: (file, name) => (file === FLAG_FILE && isFlag(name) ? embeds[name] : undefined),
    overrides(file, name): Overrides | undefined {
      if (file !== FLAG_FILE) return undefined;
      if (name === 'carriedimage' && mine) return { image: mine.icon ?? '../hud/objectives_flagpanel_carried_red' };
      if (name === 'speccarriedimage' && watched)
        return { image: `../hud/objectives_flagpanel_carried_${watched.team === TF_TEAM_RED ? 'blue' : 'red'}` };
      // Clear until `FlagOutline` flies it in (`Reset` plays `FlagOutlineHide`).
      if (name === 'outlineimage') return { alpha: '0' };
      if (name === 'captureflag') return compass(local?.team === TF_TEAM_RED ? 'red' : 'blue', m.captureBearing);
      return undefined;
    },
    gate(file, name) {
      if (file !== FLAG_FILE) return undefined;
      // Carrying it, the two flags give way to the one in hand and the way home.
      if (isFlag(name)) return !!embeds[name] && !mine && !state.freezecam;
      if (name === 'carriedimage') return !!mine;
      if (name === 'captureflag') return !!mine && m.captureBearing !== undefined;
      if (name === 'speccarriedimage') return watchedCarries;
      if (name === 'playingto' || name === 'playingtobg') return perRound;
      return EXTRAS.has(name) ? false : undefined;
    },
  };
}

/** Panels only other modes use (Mannpower's poison, the carried flag's). */
const EXTRAS: ReadonlySet<string> = new Set(['poisonicon', 'poisontimelabel', 'carriedimage', 'captureflag', 'speccarriedimage']);
