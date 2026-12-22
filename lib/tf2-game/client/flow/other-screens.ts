/**
 * The screens behind the main menu's small buttons, each from its own file: Contracts (the ConTracker's
 * first page), Replays, the Workshop, and the engine's dialogs (Achievements, Developer Commentary, the bug
 * reporter), whose lists are filled the way their code fills them, with samples. Their buttons that need
 * Steam or a server do nothing here. Pure; tested in menu-screens.test.ts.
 */

import type { DrawOp, PanelNode, Scene } from '@/lib/tf2-hud/scene/types';
import { pickFont, type Rgba, type Scheme } from '@/lib/tf2-hud/scheme/scheme';
import { buildEngineDialog, type EngineDialog } from './engine-dialog';
import { at, newFill, text, type Common, type Fill, type Runtime } from './flow-scene';

const ui = (name: string) => `resource/ui/${name}.res`;
export const CONTRACTS_FILE = ui('econ/questmappanel');
export const REPLAYS_FILE = ui('replaybrowser/mainpanel');
export const REPLAYS_PAGE_FILE = ui('replaybrowser/basepage');
export const WORKSHOP_FILE = ui('steamworkshopdialog');
const ACHIEVEMENTS_FILE = ui('achievementsdialog');
const COMMENTARY_FILE = 'resource/loadcommentarydialog.res';
const BUG_FILE = 'resource/buguipanel_public.res';

export const OTHER_SCREEN_FILES: readonly string[] = [
  CONTRACTS_FILE,
  REPLAYS_FILE,
  REPLAYS_PAGE_FILE,
  WORKSHOP_FILE,
  ACHIEVEMENTS_FILE,
  COMMENTARY_FILE,
  BUG_FILE,
];

export type OtherKind = 'contracts' | 'replays' | 'workshop' | 'coach' | 'achievements' | 'commentary' | 'bug';

/** The main menu's commands that open them. */
export const OTHER_COMMANDS: Readonly<Record<string, OtherKind>> = {
  questlog: 'contracts',
  replay_reloadbrowser: 'replays',
  opensteamworkshopdialog: 'workshop',
  cl_coach_toggle: 'coach',
  openachievementsdialog: 'achievements',
  openloadsingleplayercommentarydialog: 'commentary',
  bug: 'bug',
};

const CLOSES = new Set(['anim_close', 'close_quest_map', 'confirm']);
export const closesOther = (command: string) => CLOSES.has(command);

/**
 * The ConTracker switched on for the first time: its introduction, and nothing of a running contract. Each of
 * its three buttons shows its own page while the pointer is on it. Past it, the map and the rewards come from
 * Valve's item server: without one TF2 shows static and says it is connecting (`m_bMapLoaded`).
 */
export function fillContracts(hover: string | null | undefined, screen: 'intro' | 'map' | 'store' = 'intro'): Fill {
  const fill = newFill();
  fill.set.set(at(CONTRACTS_FILE, 'QuestMap'), { visible: '1' });
  for (const name of ['SelectedNodeInfoPanel', 'QuestObjective', 'RewardsShop', 'BlackOverlay', 'StaticBar1', 'StaticBar2', 'StaticOverlay'])
    fill.gate.set(at(CONTRACTS_FILE, name), false);
  fill.gate.set(at(CONTRACTS_FILE, 'DisconnetedContainer'), screen !== 'intro');
  fill.gate.set(at(CONTRACTS_FILE, 'Introduction'), screen === 'intro');
  const armed = Number(/HoverButtonStage(\d)/i.exec(hover ?? '')?.[1] ?? 0);
  for (const i of [1, 2, 3])
    fill.set.set(at(CONTRACTS_FILE, `HoverButtonStage${i}`), { controlname: 'CExImageButton', command: `_stage ${i}` });
  for (const i of [0, 1, 2, 3]) {
    fill.set.set(at(CONTRACTS_FILE, `IntroStage${i}`), { visible: i === armed ? '1' : '0' });
  }
  return fill;
}

/** `CReplayBrowserPanel` with nothing recorded: what each of its two collections says then. */
export const noReplays = (input: Common): string[] => [
  text(input.source, 'Replay_NoReplays', 'CURRENTLY YOU HAVE NO REPLAYS.\nPRESS [ %s1 ] DURING A GAME TO CREATE ONE.', 'F6'),
  text(
    input.source,
    'Replay_NoMovies',
    'CURRENTLY YOU HAVE NO SAVED MOVIES.\nYOU CAN SAVE REPLAYS INTO MOVIES AND SHARE THEM\nWITH YOUR FRIENDS.',
  ),
];

/** `CSteamWorkshopDialog` for a player who has published nothing. */
export function fillWorkshop(): Fill {
  const fill = newFill();
  fill.set.set(at(WORKSHOP_FILE, 'SteamWorkshopDialog'), { controlname: 'EditablePanel' });
  return fill;
}

const ACHIEVEMENTS: readonly (readonly [key: string, name: string, desc: string])[] = [
  ['TF_GET_TURRETKILLS', 'Sentry Gunner', 'Accumulate 10 sentry gun kills with a single sentry.'],
  ['TF_KILL_NEMESIS', 'Nemesis', 'Get five revenge kills.'],
  ['TF_GET_CONSECUTIVEKILLS_NODEATHS', 'Hard to Kill', 'Get five kills in a row without dying.'],
  ['TF_GET_HEALED_BYENEMY', 'Master of Disguise', 'Trick an opposing Medic into healing you.'],
  ['TF_PLAY_GAME_EVERYCLASS', 'Head of the Class', 'Play a complete round with every class.'],
];

/** One line of a dialog's list, in pixels inside the panel. */
function line(node: PanelNode, scheme: Scheme, words: string, fontName: string, color: Rgba, x: number, y: number, w: number, h: number): DrawOp {
  const font = pickFont(scheme, fontName, 480) ?? pickFont(scheme, 'Default', 480);
  return {
    t: 'text',
    rect: { x: node.rect.x + x, y: node.rect.y + y, w, h },
    text: words,
    color,
    fontName: font?.def.name ?? 'Tahoma',
    px: font?.px ?? 16,
    weight: font?.def.weight ?? 400,
    italic: false,
    underline: false,
    outline: false,
    dropshadow: false,
    align: 'left',
    valign: 'middle',
    wrap: false,
    insetX: 0,
    insetY: 0,
  };
}
const box = (node: PanelNode, x: number, y: number, w: number, h: number, fill: Rgba): DrawOp => ({
  t: 'rect',
  rect: { x: node.rect.x + x, y: node.rect.y + y, w, h },
  fill,
  radius: 0,
});

const FIELD: Runtime = { controlname: 'EditablePanel', border: 'ButtonDepressedBorder', bgcolor_override: 'TextEntry.BgColor' };

/** The dialogs vgui draws in pixels; null without its file, undefined for a screen of the HUD's. */
export function buildOther(input: Common, kind: string): Scene | null | undefined {
  const { source } = input;
  let file: string;
  let dialog: EngineDialog;
  if (kind === 'achievements') {
    file = ACHIEVEMENTS_FILE;
    dialog = {
      title: ['GameUI_Achievements_Title', 'My Achievements'],
      set: {
        achievement_pack_combo: { ...FIELD },
        percentagebarbackground: { visible: '1' },
        percentagebar: { visible: '1', wide: '118' },
        percentagetext: { visible: '1', labeltext: '105 / 520' },
        listpanel_achievements: { controlname: 'EditablePanel' },
      },
      extra: (n, color, scheme) => {
        const name = n.name.toLowerCase();
        if (name === 'achievement_pack_combo')
          return [line(n, scheme, 'Team Fortress 2 (3/35)', 'Default', color('ComboBox.TextColor'), 6, 0, n.rect.w - 12, n.rect.h)];
        if (name !== 'listpanel_achievements') return [];
        // `CAchievementDialogItemPanel`: 64 pixels a row; the earned ones first and lighter.
        return ACHIEVEMENTS.filter((_, i) => i * 65 + 64 <= n.rect.h).flatMap(([key, title, desc], i): DrawOp[] => {
          const earned = i < 3;
          const y = i * 65;
          return [
            box(n, 0, y, n.rect.w - 6, 64, earned ? { r: 78, g: 73, b: 67, a: 255 } : { r: 52, g: 48, b: 45, a: 255 }),
            box(n, 4, y + 4, 56, 56, { r: 32, g: 32, b: 32, a: 255 }),
            line(n, scheme, text(source, `${key}_NAME`, title), 'AchievementItemTitle', color(earned ? 'TanLight' : 'Label.TextColor'), 70, y + 2, 400, 20),
            line(n, scheme, text(source, `${key}_DESC`, desc), 'AchievementItemDescription', color('Label.TextColor'), 71, y + 24, 490, 16),
          ];
        });
      },
    };
  } else if (kind === 'commentary') {
    file = COMMENTARY_FILE;
    dialog = {
      title: ['GameUI_LoadCommentary', 'DEVELOPER COMMENTARY'],
      set: { listpanel_commentary: { ...FIELD } },
      extra: (n, color, scheme) => {
        if (n.name.toLowerCase() !== 'listpanel_commentary') return [];
        return ['Gravel Pit', 'Well'].flatMap((map, i): DrawOp[] => {
          const y = 8 + i * 140;
          return [
            ...(i ? [] : [box(n, 2, 2, n.rect.w - 4, 136, color('ListPanel.SelectedBgColor'))]),
            box(n, 8, y, 196, 116, { r: 0, g: 0, b: 0, a: 255 }),
            line(n, scheme, map, 'UiBold', color('ListPanel.TextColor'), 216, y, 180, 24),
          ];
        });
      },
    };
  } else if (kind === 'bug') {
    file = BUG_FILE;
    dialog = {
      title: ['', 'BUG REPORTER'],
      set: Object.fromEntries(['bugtitle', 'bugdescription', 'bugemail', 'bugreporttype'].map((k) => [k, FIELD])),
    };
  } else return undefined;
  return buildEngineDialog(input, file, dialog);
}
