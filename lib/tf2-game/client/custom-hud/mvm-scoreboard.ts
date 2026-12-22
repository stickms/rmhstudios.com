/**
 * Mann vs. Machine's scoreboard (`CTFHudMannVsMachineScoreboard`): `scoreboard.res` with its `if_mvm`
 * blocks applied, and `mvmscoreboard.res` loaded into its `MvMScoreboard` panel — the wave and its robots,
 * the mission and its difficulty, and the player list. The credit panels of the file are filled in by code
 * this game has no numbers for, so they stay off.
 */

import { propsFromMap, propsOf } from '@/lib/tf2-hud/kv/props';
import { screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { buildScene, imagePath, parseCached } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, PanelNode, TextOp } from '@/lib/tf2-hud/scene/types';
import { pickFont, resolveColor, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { CLASS_NAMES, TF_TEAM_RED } from '../../core/constants';
import { blockProps } from './block-props';
import { baseContext, localize, MENU_FILES, MVM_SCOREBOARD_FILE, portraitOverride, scoreboardVars, type MenuInput, type MenuResult } from './menus';
import { mvmBindings } from './mvm';

const TAN: Rgba = { r: 235, g: 226, b: 202, a: 255 };
const DARK: Rgba = { r: 46, g: 43, b: 42, a: 200 };
/** `hud/leaderboard_class_<name>` where the picture is not named after the class. */
const LEADERBOARD: Readonly<Record<string, string>> = { demoman: 'demo' };

export function buildMvmScoreboard(input: MenuInput): MenuResult {
  const { state, source: s, screen } = input;
  const file = MENU_FILES.scoreboard;
  const mvm = mvmBindings(state, s, MVM_SCOREBOARD_FILE);
  const vars = new Map([...scoreboardVars(state, s.strings), ...(mvm?.vars ?? [])]);
  vars.set('popfile', localize(s.strings, 'TF_MVM_Challenge_CoalTown1', 'Crash Course'));
  vars.set('difficultyvalue', localize(s.strings, 'TF_MvM_Normal', 'Normal'));
  const ctx = baseContext({ ...input, file }, vars);
  ctx.conditions = new Set(['if_mvm']);
  ctx.gate = (f, name) => {
    const n = name.toLowerCase();
    if (f === file) {
      if (n === 'mvmscoreboard') return true;
      // Off in the casual scoreboard too (menus.ts): duels and the console's button legend.
      return n === 'localplayerduelstatspanel' || n.startsWith('buttonlegend') ? false : undefined;
    }
    if (f === MVM_SCOREBOARD_FILE) return n === 'creditstatscontainer' ? false : undefined;
    return mvm?.gate(f, name);
  };
  ctx.overridesFor = (f, path) => {
    const name = path[path.length - 1] ?? '';
    return f === file ? portraitOverride(state, name) : mvm?.overrides(f, name);
  };
  ctx.embeds = (f, name) =>
    f === file && name.toLowerCase() === 'mvmscoreboard' ? [{ file: MVM_SCOREBOARD_FILE }] : mvm?.embeds(f, name);
  const scene = buildScene(ctx, [file]);

  // The column widths are panel settings (tf_hud_mann_vs_machine_scoreboard.h), read from the file's own keys.
  const text = s.readText(MVM_SCOREBOARD_FILE) ?? '';
  const top = parseCached(text).roots.find((n) => n.children);
  const dialog = top ? propsOf(top, { env: s.env, minmode: s.minmode }) : propsFromMap({});
  const list = blockProps(text, s, 'MvMPlayerList');
  const k = screenScale(screen);
  const px = (key: string, d: number) => Math.trunc(dialog.num(key, d) * k);
  const stat = px('stat_width', 43);
  const images = new Set(scene.images);
  const nodes: PanelNode[] = [];
  for (const n of scene.nodes) {
    nodes.push(n);
    if (!n.shown || (n.keyPath[n.keyPath.length - 1] ?? '').toLowerCase() !== 'mvmplayerlist') continue;
    const font = pickFont(s.scheme, list?.get('font') ?? 'ScoreboardSmall', screen.h);
    const color = resolveColor(s.scheme, list?.get('fgcolor')) ?? TAN;
    const h = Math.max(1, Math.trunc((list?.num('linespacing', 22) ?? 22) * k));
    const line = (y: number, cells: readonly string[], cls: string | null, dim: boolean, local: boolean): DrawOp[] => {
      const ops: DrawOp[] = [];
      if (local) ops.push({ t: 'rect', rect: { x: n.rect.x, y, w: n.rect.w, h }, fill: DARK, radius: 0 });
      let x = n.rect.x + px('medal_width', 20) + px('medal_spacer_width', 4) + 32 + px('spacer_width', 2);
      const cell = (w: number, words: string, align: TextOp['align']) => {
        ops.push({
          t: 'text',
          rect: { x, y, w, h },
          text: words,
          color: dim ? { ...color, a: Math.round(color.a * 0.45) } : color,
          fontName: font?.def.name ?? 'Verdana',
          px: font?.px ?? 12 * k,
          weight: font?.def.weight ?? 400,
          italic: false,
          underline: false,
          outline: false,
          dropshadow: false,
          align,
          valign: 'middle',
          wrap: false,
          insetX: 0,
          insetY: 0,
        });
        x += w;
      };
      cell(px('name_width', 94), cells[0], 'left');
      const w = px('class_width', 25);
      if (cls) {
        const path = imagePath(`../hud/leaderboard_class_${LEADERBOARD[cls] ?? cls}${dim ? '_d' : ''}`);
        const size = Math.min(w, h);
        const box: Rect = { x: x + (w - size) / 2, y: y + (h - size) / 2, w: size, h: size };
        images.add(path);
        ops.push({ t: 'image', rect: box, path });
      }
      x += w * 2;
      cells.slice(1, -1).forEach((c) => cell(stat, c, 'right'));
      x += stat;
      cell(px('ping_width', 25), cells[cells.length - 1], 'right');
      return ops;
    };
    const word = (token: string, fallback: string) => localize(s.strings, token, fallback);
    const head = [
      word('TF_Scoreboard_Name', 'Name'),
      word('TF_Scoreboard_Score', 'Score'),
      word('TF_MvMScoreboard_Damage', 'Damage'),
      word('TF_MvMScoreboard_Tank', 'Tank'),
      word('TF_MvMScoreboard_Healing', 'Healing'),
      word('TF_MvMScoreboard_Support', 'Support'),
      word('TF_MvMScoreboard_Money', 'Credits'),
      word('TF_Scoreboard_Ping', 'Ping'),
    ];
    const add = (id: string, name: string, y: number, ops: DrawOp[]) =>
      nodes.push({
        ...n,
        id: `${n.id}/${id}`,
        keyPath: [...n.keyPath, id],
        name,
        control: 'SectionedListPanelRow',
        rect: { x: n.rect.x, y, w: n.rect.w, h },
        isFrame: false,
        parentId: n.id,
        command: undefined,
        ops,
      });
    add('header', 'header', n.rect.y, line(n.rect.y, head, null, false, false));
    state.scoreboard
      .filter((r) => r.team === TF_TEAM_RED)
      .sort((a, b) => b.score - a.score)
      .forEach((r, i) => {
        const y = n.rect.y + (i + 1) * h;
        if (y + h > n.rect.y + n.rect.h + 1) return;
        // The match counts the score alone; the other columns are the wave's, which nobody has fought yet.
        const cells = [
          r.name,
          String(r.score),
          '0',
          '0',
          '0',
          '0',
          r.isLocal ? String(state.mvm?.credits ?? 0) : '0',
          r.bot ? word('TF_Scoreboard_Bot', 'BOT') : String(r.ping),
        ];
        add(`row${r.id}`, r.name, y, line(y, cells, CLASS_NAMES[r.cls] || null, r.dead, r.isLocal));
      });
  }
  return { scene: { ...scene, nodes, images: [...images] }, targets: [] };
}
