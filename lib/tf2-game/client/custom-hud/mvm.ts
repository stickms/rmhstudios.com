/**
 * Mann vs. Machine's panels as their classes lay them out: `CWaveStatusPanel` (the wave bar and its
 * robot icons), `CMvMBossStatusPanel` (tanks) and `CWaveCompleteSummaryPanel`. The files say where the
 * panels are and how they look; the code resizes the background round the icons, sizes the bars and
 * loads one `EnemyCountPanel.res` per robot type and one `TankProgressBar.res` per tank. The numbers
 * with a key (`count_ypos`, `verbose_height`, …) are the SDK's defaults and a HUD may set them on the
 * panel.
 */

import type { SceneEmbed } from '@/lib/tf2-hud/scene/build';
import { propsFromMap, type Props } from '@/lib/tf2-hud/kv/props';
import type { HudMvm, HudMvmEnemy, HudState } from '../hud-state';
import type { Drawing } from './draw';
import { blockProps } from './block-props';
import { localize } from './menus';
import type { HudMoments } from './moments';
import type { PartContext } from './part';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;

export const MVM_STATUS_FILE = ui('hudmannvsmachinestatus');
export const MVM_CURRENCY_FILE = ui('hudcurrencyaccount');
const WAVE_FILE = ui('wavestatuspanel');
const ENEMY_FILE = ui('enemycountpanel');
const TANKS_FILE = ui('tankstatuspanel');
const TANK_FILE = ui('tankprogressbar');
const SUMMARY_FILE = ui('wavecompletesummarypanel');
const BOMB_FILE = ui('mvmbombcarrierprogresspanel');
const SPECTATOR_FILE = ui('spectator');

/** Files the panels load into themselves. */
export const MVM_EMBEDDED_FILES: readonly string[] = [
  WAVE_FILE,
  ENEMY_FILE,
  TANKS_FILE,
  TANK_FILE,
  SUMMARY_FILE,
  ui('mvminworldcurrency'),
  BOMB_FILE,
];

/** The wave-complete card: when each line starts, and when the card goes (`CREDITS_COLLECTED_TIME` … `WAIT_TIME`). */
const SUMMARY = { missed: 2, label: 3, score: 3.5, end: 16 };
/** `SpyWarningFlash`: this long red, then as long in the usual colour. */
const FLASH_SECONDS = 0.21;

export interface MvmBindings {
  overrides: (file: string, name: string) => Readonly<Record<string, string>> | undefined;
  embeds: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  gate: (file: string, name: string) => boolean | undefined;
  draw: (file: string, name: string) => Drawing | undefined;
  vars: ReadonlyMap<string, string>;
}

/** What the panels need besides the state; the scoreboard's copy of them does without. */
interface MvmInputs {
  moments?: HudMoments;
  measure?: PartContext['measure'];
  still?: boolean;
}

const NONE = propsFromMap({});
const str = (n: number) => String(Math.trunc(n));

/** Machines the wave's list never announces (`CWaveStatusPanel::UpdateEnemyCounts`). */
const UNANNOUNCED: ReadonlySet<string> = new Set(['sentry_buster', 'teleporter']);
const ALERTS: ReadonlySet<string> = new Set(['spy', 'sentry_buster', 'engineer']);

/**
 * Icon order: giants, robots, then (after the bar) support and missions. During a wave only what the team has
 * to know of stays up: Spies, limited support that is out, and missions under way.
 */
function iconsOf(mvm: HudMvm, verbose: boolean, running: boolean) {
  const of = (kind: HudMvmEnemy['kind']) => mvm.enemies.filter((e) => e.kind === kind);
  const normal = of('normal').filter((e) => e.count > 0);
  const support = of('support');
  const mission = of('mission').filter((e) => e.count > 0 || (!running && !UNANNOUNCED.has(e.icon)));
  const wave = verbose ? [...of('miniboss').filter((e) => e.count > 0), ...normal] : normal.filter((e) => e.icon === 'spy');
  const extra = [...(verbose ? support : support.filter((e) => e.limited && e.active)), ...mission];
  return {
    wave,
    // One icon for each kind of machine; the background still makes room for all.
    extra: extra.filter((e, i) => extra.findIndex((o) => o.icon === e.icon) === i),
    places: wave.length + extra.length,
    bar: support.length + mission.length > 0,
  };
}

/** `statusFile`: the file whose `WaveStatusPanel` the wave goes in (the HUD's, or the scoreboard's). */
export function mvmBindings(
  state: HudState,
  source: SceneSource,
  statusFile: string = MVM_STATUS_FILE,
  { moments, measure = (text) => text.length * 5, still = false }: MvmInputs = {},
): MvmBindings | null {
  const mvm = state.mvm;
  if (!mvm) return null;
  const { strings } = source;
  const read = (file: string, name: string): Props => {
    const text = source.readText(file);
    return (text && blockProps(text, source, name)) || NONE;
  };

  const panel = read(statusFile, 'WaveStatusPanel');
  const { local } = state;
  const spectating = !local || local.team < 2;
  const running = mvm.phase === 'wave' || mvm.phase === 'tank';
  // Every icon is up between waves, for spectators, and always in a HUD whose panel says `verbose`.
  const verbose = panel.num('verbose', 0) !== 0 || !running || spectating;
  const { wave, extra, places, bar } = iconsOf(mvm, verbose, running);
  const lift = source.minmode ? -12 : 0;
  const gap = panel.num('count_offset', 5);
  const iconW = read(ENEMY_FILE, 'EnemyCountPanel').num('wide', 20);
  const iconH = read(ENEMY_FILE, 'EnemyCountPanel').num('tall', 34);
  const separatorW = bar ? read(WAVE_FILE, 'SeparatorBar').num('wide', 1) + gap : 0;
  const iconsW = places * iconW + (places - 1) * gap + separatorW;
  const panelW = panel.num('wide', 600);
  const bgW = Math.max(panel.num('count_bg_min_width', 200), iconsW + gap * 3);
  const bgH =
    lift +
    (places === 0 ? panel.num('normal_height', 35) : verbose ? panel.num('verbose_height', 65) : panel.num('verbose_height_no_numbers', 53));
  const bgX = panelW / 2 - bgW / 2;
  const y = panel.num('count_ypos', 32) + lift;
  let x = bgX + bgW / 2 - iconsW / 2;

  const usual = panel.get('color_normal') ?? 'TanLight';
  const alarm = still || Math.floor(state.now / FLASH_SECONDS) % 2 === 0 ? 'RedSolid' : usual;
  const icon = (e: HudMvmEnemy, count: string): SceneEmbed => {
    const flashes = running && ((e.kind === 'mission' && ALERTS.has(e.icon)) || (e.kind === 'normal' && !verbose));
    const at = { x, y, w: iconW, h: iconH };
    x += iconW + gap;
    return {
      file: ENEMY_FILE,
      at,
      vars: { enemy_count: count },
      panels: {
        enemycountimage: { image: `../hud/leaderboard_class_${e.icon}`, visible: '1' },
        enemycountimagebg: {
          bgcolor_override:
            e.kind === 'miniboss' ? (panel.get('color_miniboss') ?? 'RedSolid') : flashes ? alarm : usual,
        },
        enemycountcritimagebg: { visible: e.crit ? '1' : '0' },
      },
    };
  };
  const icons = wave.map((e) => icon(e, verbose ? String(e.count) : ''));
  const separatorX = x;
  const labelled = verbose && bar;
  if (labelled) x += separatorW;
  const supportX = x;
  icons.push(...extra.map((e) => icon(e, '')));
  // The background reaches past a long word for "support".
  const support = localize(strings, 'TF_MVM_Support', 'Support');
  const supportEnd = labelled ? supportX + measure(support, read(WAVE_FILE, 'SupportLabel').get('font')) : 0;
  const more = supportEnd > bgX + bgW ? supportEnd - (bgX + bgW) + gap * 1.5 : 0;

  const spacer = 2;
  const barW = read(WAVE_FILE, 'ProgressBar').num('wide', 178);
  const barBgW = read(WAVE_FILE, 'ProgressBarBG').num('wide', 180);
  const left = mvm.phase === 'complete' ? 0 : mvm.total > 0 ? mvm.remaining / mvm.total : 0;

  // Tanks (CMvMBossStatusPanel): one row each, the background round them.
  const tankRow = read(TANK_FILE, 'TankProgressBar');
  const tankH = tankRow.num('tall', 18);
  const tankW = tankRow.num('wide', 190);
  const tankBar = read(TANK_FILE, 'ProgressBar').num('wide', 153);
  const tankBarBg = read(TANK_FILE, 'ProgressBarBG').num('wide', 155);
  const tanksH = mvm.bosses.length * tankH;
  const tankGap = 5;

  const s = mvm.summary && mvm.summary.age < SUMMARY.end ? mvm.summary : null;
  const age = s?.age ?? 0;
  const counting = (value: number, from: number, to: number) => str(value * (still ? 1 : Math.min(1, (age - from) / (to - from))));
  const share = s && s.collected + s.missed > 0 ? s.collected / (s.collected + s.missed) : 1;
  const score = share >= 1 ? 'A+' : share >= 0.9 ? 'A' : share >= 0.8 ? 'B' : share >= 0.7 ? 'C' : share >= 0.6 ? 'D' : 'F';

  const vars = new Map<string, string>([
    ['wave_count', localize(strings, 'TF_PVE_WaveCount', 'Wave %s1', `${mvm.wave} / ${mvm.waves}`)],
    ['titletext', localize(strings, 'TF_PVE_WaveComplete', 'Wave Complete!')],
    ['creditscollected', s ? counting(s.collected, 0, SUMMARY.missed) : ''],
    ['creditsmissed', s && age >= SUMMARY.missed ? counting(s.missed, SUMMARY.missed, SUMMARY.label) : ''],
    ['creditbonus', s && s.bonus > 0 && age >= SUMMARY.label ? str(s.bonus) : ''],
    ['ratinglabel', s && age >= SUMMARY.label ? localize(strings, 'TF_PVE_CreditRating', 'Credit Rating') : ''],
    ['ratingscore', s && age >= SUMMARY.score ? score : ''],
    ['respeccount', ''],
    ['popfile', ''],
  ]);

  // Watching someone, the wave panel hangs under the spectator bar.
  const watching = statusFile === MVM_STATUS_FILE && !state.freezecam && !!local && (spectating || !local.alive);
  const top = watching ? read(SPECTATOR_FILE, 'TopBar').num('tall', 0) : 0;
  const level = Math.max(0, mvm.bombLevel ?? 0);
  const upgrade = level >= 3 ? 1 : Math.max(0, Math.min(1, mvm.bombUpgrade ?? 0));
  const mask = read(BOMB_FILE, 'FillContainer').num('wide', 20);
  const swoop = read(statusFile, 'WarningSwoop');
  const swoopAge = still ? null : (mvm.spiesAge ?? null);
  const swoopTime = swoop.num('time', 0.3);

  return {
    vars,
    overrides(file, rawName): Readonly<Record<string, string>> | undefined {
      const name = rawName.toLowerCase();
      if (file === statusFile) {
        // The tank panel is pinned under the wave panel, which is as tall as its background.
        if (name === 'wavestatuspanel') return { tall: str(bgH + 2), ...(top ? { ypos: str(top) } : {}) };
        const stage = /^upgradelevel([123])$/.exec(name);
        if (stage) return { image: `../hud/hud_mvm_bomb_upgrade_${stage[1]}${level >= Number(stage[1]) ? '' : '_disabled'}` };
        if (name === 'warningswoop') return { image: '' };
        return undefined;
      }
      if (file === BOMB_FILE) {
        if (name === 'fillcontainer') return { wide: str(mask * (level + 1) + mask * upgrade) };
        return undefined;
      }
      if (file === WAVE_FILE) {
        if (name === 'background') return { xpos: str(bgX - more), wide: str(bgW + more * 2), tall: str(bgH) };
        if (name === 'progressbar') return { wide: str(barW * left + spacer) };
        if (name === 'progressbarbg') return { wide: str(barBgW + spacer) };
        if (name === 'separatorbar') return { visible: labelled ? '1' : '0', xpos: str(separatorX), ypos: str(y) };
        if (name === 'supportlabel')
          return {
            visible: labelled ? '1' : '0',
            xpos: str(supportX),
            ypos: str(y + panel.num('support_label_yoffset', 20)),
            wide: str(supportEnd - supportX),
          };
        return undefined;
      }
      if (file === TANKS_FILE && name === 'background') return { tall: str(tanksH + tankGap * 2) };
      if (file === ui('mvminworldcurrency') && (name === 'currencygood' || name === 'currencybad'))
        return { labeltext: `$${mvm.worldCredits}` };
      // Over the class picture: `HudPlayerStatus` as a whole is a layer lower than its file says.
      if (file === MVM_CURRENCY_FILE && name === 'currencystatuspanel') return { zpos: '1' };
      if (file === MVM_CURRENCY_FILE && name.startsWith('currency'))
        return { labeltext: `$${moments && !still ? moments.credits : mvm.credits}` };
      return undefined;
    },
    embeds(file, rawName) {
      const name = rawName.toLowerCase();
      if (file !== statusFile) return undefined;
      if (name === 'wavestatuspanel') return icons;
      if (name === 'upgradeprogresstrack') return [{ file: BOMB_FILE }];
      if (name === 'bossstatuspanel')
        return mvm.bosses.map((b, i) => ({
          file: TANK_FILE,
          at: { x: 5, y: tankGap + i * tankH, w: tankW, h: tankH },
          panels: {
            tankimage: { image: `../hud/leaderboard_class_${b.icon}` },
            progressbar: { wide: str(tankBar * b.health + spacer) },
            progressbarbg: { wide: str(tankBarBg + spacer) },
          },
        }));
      return undefined;
    },
    gate(file, rawName) {
      const name = rawName.toLowerCase();
      if (file === statusFile) {
        if (name === 'bossstatuspanel') return mvm.bosses.length > 0;
        if (name === 'wavecompletesummarypanel') return !!s;
        if (name === 'inworldcurrencypanel') return !spectating && !!local?.cls;
        if (name === 'upgradelevelcontainer') return running;
        if (name === 'upgradelevelboss') return level === 4;
        if (/^upgradelevel[123]$/.test(name)) return level < 4;
        if (name === 'warningswoop') return swoopAge !== null && swoopAge < swoopTime;
        return undefined;
      }
      if (file === ui('mvminworldcurrency')) {
        const bad = (mvm.missed ?? 0) > mvm.worldCredits || (!running && mvm.worldCredits === 0);
        if (name === 'currencygood' || name === 'backgroundgood') return !bad;
        if (name === 'currencybad' || name === 'backgroundbad') return bad;
      }
      if (file === SUMMARY_FILE) {
        if (name.startsWith('respec')) return false;
        if (name.startsWith('creditbonus')) return !!s && s.bonus > 0 && age >= SUMMARY.label;
      }
      return undefined;
    },
    draw(file, rawName) {
      if (file !== statusFile || rawName.toLowerCase() !== 'warningswoop' || swoopAge === null) return undefined;
      // The light rises up the panel (`CWarningSwoop::PaintBackground`).
      const up = Math.min(1, swoopAge / swoopTime);
      return {
        key: up.toFixed(2),
        layers: (at, brush) => [
          {
            ops: [brush.image(swoop.get('image') ?? '../sprites/obj_icons/warning_highlight', { ...at, y: at.y + at.h - Math.trunc(at.h * up) })],
            clip: at,
          },
        ],
      };
    },
  };
}
