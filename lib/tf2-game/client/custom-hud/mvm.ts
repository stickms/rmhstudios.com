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
import { blockProps, localize } from './menus';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;

export const MVM_STATUS_FILE = ui('hudmannvsmachinestatus');
export const MVM_CURRENCY_FILE = ui('hudcurrencyaccount');
const WAVE_FILE = ui('wavestatuspanel');
const ENEMY_FILE = ui('enemycountpanel');
const TANKS_FILE = ui('tankstatuspanel');
const TANK_FILE = ui('tankprogressbar');
const SUMMARY_FILE = ui('wavecompletesummarypanel');

/** Files the panels load into themselves. */
export const MVM_EMBEDDED_FILES: readonly string[] = [
  WAVE_FILE,
  ENEMY_FILE,
  TANKS_FILE,
  TANK_FILE,
  SUMMARY_FILE,
  ui('mvminworldcurrency'),
];

/** The wave-complete card counts up a line at a time (seconds each: collected, missed, label, score). */
const SUMMARY_STEP = 0.75;

export interface MvmBindings {
  overrides: (file: string, name: string) => Readonly<Record<string, string>> | undefined;
  embeds: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  gate: (file: string, name: string) => boolean | undefined;
  vars: ReadonlyMap<string, string>;
}

const NONE = propsFromMap({});
const str = (n: number) => String(Math.trunc(n));

/** Icon order: giants, robots, then (after the bar) support and missions. */
function iconsOf(mvm: HudMvm, verbose: boolean) {
  const shown = (e: HudMvmEnemy) => e.count > 0 || e.kind === 'support' || e.kind === 'mission';
  const of = (kind: HudMvmEnemy['kind']) => mvm.enemies.filter((e) => e.kind === kind && shown(e));
  const wave = verbose ? [...of('miniboss'), ...of('normal')] : [];
  const extra = verbose ? [...of('support'), ...of('mission')] : [];
  return { wave, extra };
}

/** `statusFile`: the file whose `WaveStatusPanel` the wave goes in (the HUD's, or the scoreboard's). */
export function mvmBindings(
  state: HudState,
  source: SceneSource,
  statusFile: string = MVM_STATUS_FILE,
): MvmBindings | null {
  const mvm = state.mvm;
  if (!mvm) return null;
  const { strings } = source;
  const read = (file: string, name: string): Props => {
    const text = source.readText(file);
    return (text && blockProps(text, source, name)) || NONE;
  };

  const panel = read(statusFile, 'WaveStatusPanel');
  const spectating = !state.local || state.local.team < 2;
  // Icons are up between waves, for spectators, and always in a HUD whose panel says `verbose`.
  const verbose = panel.num('verbose', 0) !== 0 || mvm.phase === 'setup' || mvm.phase === 'complete' || spectating;
  const { wave, extra } = iconsOf(mvm, verbose);
  const gap = panel.num('count_offset', 5);
  const iconW = read(ENEMY_FILE, 'EnemyCountPanel').num('wide', 20);
  const iconH = read(ENEMY_FILE, 'EnemyCountPanel').num('tall', 34);
  const separatorW = extra.length ? read(WAVE_FILE, 'SeparatorBar').num('wide', 1) + gap : 0;
  const n = wave.length + extra.length;
  const iconsW = n * iconW + Math.max(0, n - 1) * gap + separatorW;
  const panelW = panel.num('wide', 600);
  const bgW = Math.max(panel.num('count_bg_min_width', 200), iconsW + gap * 3);
  const bgH = n > 0 ? panel.num('verbose_height', 65) : panel.num('normal_height', 35);
  const bgX = panelW / 2 - bgW / 2;
  const y = panel.num('count_ypos', 32);
  let x = bgX + bgW / 2 - iconsW / 2;

  const icon = (e: HudMvmEnemy, count: string): SceneEmbed => {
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
            e.kind === 'miniboss' ? (panel.get('color_miniboss') ?? 'RedSolid') : (panel.get('color_normal') ?? 'TanLight'),
        },
        enemycountcritimagebg: { visible: e.crit ? '1' : '0' },
      },
    };
  };
  const icons = wave.map((e) => icon(e, String(e.count)));
  const separatorX = x;
  if (extra.length) x += separatorW;
  const supportX = x;
  icons.push(...extra.map((e) => icon(e, '')));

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

  const s = mvm.summary;
  const step = s ? s.age / SUMMARY_STEP : 0;
  const counting = (value: number, from: number) => str(value * Math.max(0, Math.min(1, step - from)));
  const share = s && s.collected + s.missed > 0 ? s.collected / (s.collected + s.missed) : 1;
  const score = share >= 1 ? 'A+' : share >= 0.9 ? 'A' : share >= 0.8 ? 'B' : share >= 0.7 ? 'C' : share >= 0.6 ? 'D' : 'F';

  const vars = new Map<string, string>([
    ['wave_count', localize(strings, 'TF_PVE_WaveCount', 'Wave %s1', `${mvm.wave} / ${mvm.waves}`)],
    ['titletext', localize(strings, 'TF_PVE_WaveComplete', 'Wave Complete!')],
    ['creditscollected', s ? counting(s.collected, 0) : ''],
    ['creditsmissed', s && step >= 1 ? counting(s.missed, 1) : ''],
    ['creditbonus', s && s.bonus > 0 && step >= 2 ? str(s.bonus) : ''],
    ['ratinglabel', s && step >= 2 ? localize(strings, 'TF_PVE_CreditRating', 'Credit Rating') : ''],
    ['ratingscore', s && step >= 3 ? score : ''],
    ['respeccount', ''],
    ['popfile', ''],
  ]);

  return {
    vars,
    overrides(file, rawName): Readonly<Record<string, string>> | undefined {
      const name = rawName.toLowerCase();
      if (file === statusFile) {
        // The tank panel is pinned under the wave panel, which is as tall as its background.
        if (name === 'wavestatuspanel') return { tall: str(bgH + 2) };
        return undefined;
      }
      if (file === WAVE_FILE) {
        if (name === 'background') return { xpos: str(bgX), wide: str(bgW), tall: str(bgH) };
        if (name === 'progressbar') return { wide: str(barW * left + spacer) };
        if (name === 'progressbarbg') return { wide: str(barBgW + spacer) };
        if (name === 'separatorbar') return { visible: extra.length ? '1' : '0', xpos: str(separatorX), ypos: str(y) };
        if (name === 'supportlabel')
          return {
            visible: extra.length ? '1' : '0',
            xpos: str(supportX),
            ypos: str(y + panel.num('support_label_yoffset', 20)),
          };
        return undefined;
      }
      if (file === TANKS_FILE && name === 'background') return { tall: str(tanksH + tankGap * 2) };
      if (file === ui('mvminworldcurrency') && (name === 'currencygood' || name === 'currencybad'))
        return { labeltext: `$${mvm.worldCredits}` };
      if (file === MVM_CURRENCY_FILE && name.startsWith('currency')) return { labeltext: `$${mvm.credits}` };
      return undefined;
    },
    embeds(file, rawName) {
      const name = rawName.toLowerCase();
      if (file !== statusFile) return undefined;
      if (name === 'wavestatuspanel') return icons;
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
        if (name === 'inworldcurrencypanel') return !spectating;
        return undefined;
      }
      if (file === ui('mvminworldcurrency')) {
        const bad = (mvm.phase === 'setup' || mvm.phase === 'complete') && mvm.worldCredits === 0;
        if (name === 'currencygood' || name === 'backgroundgood') return !bad;
        if (name === 'currencybad' || name === 'backgroundbad') return bad;
      }
      if (file === SUMMARY_FILE) {
        if (name.startsWith('respec')) return false;
        if (name.startsWith('creditbonus')) return !!s && s.bonus > 0 && step >= 2;
      }
      return undefined;
    },
  };
}
