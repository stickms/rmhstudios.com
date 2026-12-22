/**
 * A player's rank as TF2's menus show it (`CPvPRankPanel`, `CTFBadgePanel`): the 3D badge with its parts, the
 * level, and the XP bar. The account behind it is a sample. Pure; tested in menu-screens.test.ts.
 */

import { imagePath } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, Scene } from '@/lib/tf2-hud/scene/types';
import { resolveColor } from '@/lib/tf2-hud/scheme/scheme';
import { blockProps } from '../custom-hud/block-props';
import type { PanelShow } from '../../render/panels/panel-stage';
import { at, text, type Common, type Fill } from './fill';

const ui = (name: string) => `resource/ui/${name}.res`;
const RANK_FILE = ui('pvpcasualrankpanel');
const COMP_RANK_FILE = ui('pvpcomprankpanel');
const RANK_BASE_FILE = ui('pvprankpanel');
export const BADGE_FILE = ui('badgepanel');
export const RANK_FILES: readonly string[] = [RANK_FILE, COMP_RANK_FILE, RANK_BASE_FILE, BADGE_FILE];

export type RankType = 'casual' | 'comp';

/** A Casual level part way through its XP: level 27 is the second badge step (1,250 XP a level). */
const RANK = { level: 27, xp: 20_625, from: 20_000, to: 21_250 };
/** The fifth of Competitive's 13 ranks, half way through its fifty points. */
const COMP_RANK = { level: 5, title: 'Contract Killer II', xp: 1_475 };
const BADGE = 'models/vgui/12v12_badge.mdl';
/** The bullets, plates and banner a badge gains with every fifth level of the 25 of its metal. */
const BADGE_PARTS = [
  [0, 0, 0],
  [1, 0, 0],
  [2, 1, 0],
  [3, 2, 1],
  [4, 3, 1],
] as const;

/** The badge of a Casual level (`CCasualBadge::SetupBadgePanel`): a star for each level of five. */
export function badgeShow(level: number): PanelShow {
  const i = Math.max(0, level - 1);
  const [bullets, plates, banner] = BADGE_PARTS[Math.floor(i / 5) % 5];
  return {
    model: BADGE,
    skin: Math.floor(i / 25),
    bodygroups: { bullets, plates, banner, stars: (i % 5) + 1, logo: 0 },
    // The game's flat badge, the size the model is in its panel.
    fallback: { image: imagePath('competitive/competitive_badge_rank002'), tall: 0.5 },
  };
}

/** The badge of a Competitive rank (`CGlickoProgressionDesc::SetupBadgePanel`): each three ranks add laurels, then a star. */
export function compBadgeShow(level: number): PanelShow {
  const i = level - 1;
  const top = level === 13;
  return {
    model: 'models/vgui/competitive_badge.mdl',
    skin: i,
    bodygroups: { main: 0, laurels: top || i % 3 > 0 ? 1 : 0, star: top || i % 3 === 2 ? 1 : 0, sparkle: top ? 1 : 0 },
    fallback: { image: imagePath(`competitive/competitive_badge_rank${String(level).padStart(3, '0')}`), tall: 0.5 },
  };
}

/** The sample player's badge. */
export const rankBadge = (rank: RankType = 'casual'): PanelShow => (rank === 'comp' ? compBadgeShow(COMP_RANK.level) : badgeShow(RANK.level));

/** Fills one `CPvPRankPanel` of `file` with the sample player's rank, showing the parts its block asks for. */
export function fillRankPanel({ source }: Common, fill: Fill, file: string, name: string, rank: RankType = 'casual'): void {
  const p = blockProps(source.readText(file) ?? '', source, name);
  if (!p) return;
  const xp = (n: number) => `${n} ${text(source, 'TF_Units_XP', 'xp')}`;
  const comp = rank === 'comp';
  const from = comp ? COMP_RANK_FILE : RANK_FILE;
  const vars = comp
    ? {
        name: '',
        desc1: text(source, 'TF_Matchmaking_HeaderCompetitive', 'Competitive'),
        desc2: text(source, `TF_Competitive_Rank_${COMP_RANK.level}`, COMP_RANK.title),
        current_xp: `${COMP_RANK.xp} ${text(source, 'TF_Units_MMR', 'MMR')}`,
        next_level_xp: '',
      }
    : {
        name: '',
        desc1: text(source, 'TF_Matchmaking_HeaderCasual', 'Casual'),
        desc2: text(source, 'TF_Competitive_LevelTier1', 'Level: %s1', RANK.level),
        current_xp: xp(RANK.xp),
        next_level_xp: xp(RANK.to),
      };
  const on = (key: string) => (p.bool(key, true) ? '1' : '0');
  fill.gate.set(at(file, name), true);
  fill.embeds.set(at(file, name), [
    {
      file: from,
      vars,
      panels: {
        bgpanel: { visible: on('show_progress') },
        modelcontainer: { visible: on('show_model') },
        namelabel: { visible: on('show_name') },
        descline2: { visible: on('show_type') },
        rankmodel: { modelname: rankBadge(rank).model ?? BADGE },
      },
    },
  ]);
  for (const f of [RANK_FILE, RANK_BASE_FILE])
    fill.progress.set(at(f, 'ContinuousProgressBar'), (RANK.xp - RANK.from) / (RANK.to - RANK.from));
}

/** The rank's bar is a mask of ten: `SetSegmentInfo( wide / 10 - 1, 2 )` draws only the two-pixel gaps. */
export function withSegments({ source }: Common, scene: Scene): Scene {
  return {
    ...scene,
    nodes: scene.nodes.map((n) => {
      if (!n.shown || n.control.toLowerCase() !== 'progressbar' || !/pvp\w*rankpanel/i.test(n.file)) return n;
      const props = blockProps(source.readText(n.file) ?? '', source, n.keyPath[n.keyPath.length - 1] ?? '');
      const fill = resolveColor(source.scheme, props?.get('fgcolor_override')) ?? { r: 20, g: 20, b: 20, a: 180 };
      const gap = Math.trunc(n.rect.w / 10) - 1;
      const count = gap > 0 ? Math.trunc(n.rect.w / (gap + 2)) : 0;
      const ops: DrawOp[] = Array.from({ length: count }, (_, i) => ({
        t: 'rect',
        rect: { x: n.rect.x + gap + i * (gap + 2), y: n.rect.y, w: 2, h: n.rect.h },
        fill,
        radius: 0,
      }));
      return { ...n, ops };
    }),
  };
}
