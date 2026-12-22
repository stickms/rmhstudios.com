/**
 * TF2's loading screen: `CTFStatsSummaryPanel` (statsummary.res) with the map's card, photo, authors or the
 * Duel leaderboard, or for Mann vs. Machine the player's records; and over it the engine's own loading
 * dialog (`CLoadingDialog`, loadingdialognobanner.res in SourceScheme) in the bottom right corner, in
 * pixels, as every dialog of the engine is. Follows `CTFStatsSummaryPanel::OnMapLoad` and
 * `UpdateLeaderboard`. The leaderboard's names are samples. Pure; tested in menu-screens.test.ts.
 */

import { parseCached, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, Scene } from '@/lib/tf2-hud/scene/types';
import { propsOf } from '@/lib/tf2-hud/kv/props';
import { kvAt } from '@/lib/tf2-hud/kv/query';
import { screenScale } from '@/lib/tf2-hud/layout/geometry';
import type { Tf2Mode } from '../../data/maps';
import { buildEngineDialog } from './engine-dialog';
import { at, build, MODE_WORDS, newFill, targetsOf, text, type Common, type FlowScene } from './flow-scene';
import { DIALOG_FILE, ROW_FILE, STATS_FILE } from './loading-files';
import { fillStats, fillTip } from './stats-scene';

export interface LoadingInput extends Common {
  /** The map's file name, when it is known (`ctf_turbine`). */
  map: string | null;
  title: string;
  mode: Tf2Mode | null;
  mvm: boolean;
  /** 0–1. */
  fraction: number;
  /** What the dialog says it is doing. */
  stage: string;
  /** From 0 up to 1: which tip. */
  pick: number;
}

/** Sample rows: TF2's own bot names. */
const DUELISTS: readonly (readonly [name: string, wins: number])[] = [
  ['Chucklenuts', 48213],
  ['Crowbar', 41960],
  ['Archimedes!', 38474],
  ['Divide by Zero', 30118],
  ['Hostage', 27655],
  ['IvanTheSpaceBiker', 21904],
  ['Nom Nom Nom', 19387],
  ['Soulless', 17240],
  ['Totally Not A Bot', 15022],
  ['Zepheniah Mann', 12896],
];

export function buildLoading(input: LoadingInput): FlowScene | null {
  const { source, screen, mvm } = input;
  if (source.readText(STATS_FILE) === undefined) return null;
  const fill = newFill();
  const show = (name: string, on: boolean) => fill.gate.set(at(STATS_FILE, name), on);
  const units = screen.w / screenScale(screen);
  const authors = input.map ? source.strings.get(`${input.map.toLowerCase()}_authors`) : undefined;

  if (mvm) fillStats(input, fill, STATS_FILE, { interactive: false, mvm: true });
  else {
    show('StatData', false);
    for (const name of ['NextTipButton', 'ResetStatsButton', 'CloseButton', 'Footer']) show(name, false);
  }
  fillTip(input, fill, STATS_FILE, input.pick);
  show('MainBackground', false);
  show('MapInfo', true);
  show('ContributedLabel', false);
  show('InfoBG', !mvm);
  fill.set.set(at(STATS_FILE, 'Background'), {
    image: mvm ? 'mvm_background_map' : 'stamp_background_map',
    // Four by three, as the picture is, from the left edge.
    wide: String(640),
  });
  fill.gate.set(at(STATS_FILE, 'MapImage'), !!input.map);
  if (input.map) fill.set.set(at(STATS_FILE, 'MapImage'), { image: `maps/menu_photos_${input.map.toLowerCase()}` });
  fill.vars.set('maplabel', input.title);
  const mode = input.mode && MODE_WORDS[input.mode];
  fill.vars.set('maptype', mvm ? text(source, 'Gametype_MVM', 'Mann vs. Machine') : mode ? text(source, mode.token, mode.name) : '');

  const community = !mvm && !!authors;
  fill.vars.set(
    'title',
    mvm ? '' : community ? text(source, 'TF_MapAuthors_Community_Title', 'A Community Map Made By') : text(source, 'TF_DuelLeaderboard_Title', 'Top Duel Wins'),
  );
  fill.vars.set('authors', community ? (authors ?? '') : '');
  fill.vars.set('map_leaderboard_title', community ? text(source, 'TF_MapDonators_Title', 'Supporters (%s1 Worldwide!)', 1284) : '');
  if (!mvm) {
    const root = parseCached(source.readText(STATS_FILE) ?? '').roots.find((r) => r.children);
    const node = root && kvAt(root, ['MapInfo', community ? 'MapLeaderboardTitle' : 'Title']);
    const title = node ? propsOf(node, { env: source.env }) : undefined;
    const x = units / 2 + Number(/^c([+-]?[\d.]+)/i.exec(title?.get('xpos') ?? '')?.[1] ?? 20);
    const y = (title?.num('ypos', 135) ?? 135) + (title?.num('tall', 30) ?? 30);
    const row = parseCached(source.readText(ROW_FILE) ?? '').roots.find((r) => r.children);
    const frame = row && kvAt(row, ['LeaderboardEntry']);
    const size = frame ? propsOf(frame, { env: source.env }) : undefined;
    const w = size?.num('wide', 275) ?? 275;
    const h = size?.num('tall', 22) ?? 22;
    const rows = DUELISTS.slice(0, community ? 5 : 10);
    fill.embeds.set(
      at(STATS_FILE, 'MapInfo'),
      rows.map(
        ([name, wins], i): SceneEmbed => ({
          file: ROW_FILE,
          at: { x, y: y + i * h, w, h },
          vars: { username: `${i + 1}. ${name} - ${community ? Math.round(wins / 100) : wins}` },
          // No Steam picture here: a plain square in its place.
          panels: { avatarimage: { controlname: 'EditablePanel', bgcolor_override: '92 86 76 255' } },
        }),
      ),
    );
  }
  const scene = build(input, [STATS_FILE], fill);
  const dialog = buildDialog(input);
  const all: Scene = dialog
    ? { screen, nodes: [...scene.nodes, ...dialog.nodes], images: [...scene.images, ...dialog.images] }
    : scene;
  return {
    scene: all,
    targets: targetsOf(all, screen, (n, command) => (n.file === DIALOG_FILE && command === 'cancel' ? { kind: 'command', command } : null)),
  };
}

/** `ProgressBar`'s segment and gap, and its inset from the top, in pixels. */
const SEGMENT = 8;
const GAP = 4;
/** `CLoadingDialog::PerformLayout`: this far from the corner. */
const MARGIN = 10;

function buildDialog(input: LoadingInput): Scene | null {
  const { screen } = input;
  return buildEngineDialog(input, DIALOG_FILE, {
    title: ['GameUI_Loading', 'LOADING...'],
    place: (w, h) => ({ x: screen.w - w - MARGIN, y: screen.h - h - MARGIN }),
    set: {
      infolabel: { labeltext: input.stage },
      progress: { controlname: 'EditablePanel', border: 'ButtonDepressedBorder', bgcolor_override: 'ProgressBar.BgColor' },
    },
    extra: (n, color) => {
      if (n.name.toLowerCase() !== 'progress') return [];
      const total = Math.floor(n.rect.w / (GAP + SEGMENT));
      const fill = color('ProgressBar.FgColor');
      return Array.from({ length: Math.floor(total * Math.max(0, Math.min(1, input.fraction))) }, (_, i): DrawOp => ({
        t: 'rect',
        rect: { x: n.rect.x + GAP + i * (GAP + SEGMENT), y: n.rect.y + GAP, w: SEGMENT, h: n.rect.h - 2 * GAP },
        fill,
        radius: 0,
      }));
    },
  });
}
