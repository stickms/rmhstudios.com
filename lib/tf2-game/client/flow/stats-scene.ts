/**
 * The bar charts and records of `CTFStatsSummaryPanel` (statsummary.res while an MvM map loads,
 * statsummary_embedded.res as the Stats page behind Items), filled as tf_statsummary.cpp fills them. The
 * numbers are a sample career: a browser has no account's. Pure; tested in menu-screens.test.ts.
 */

import { TEXT_KEY } from '@/lib/tf2-hud/scene/build';
import { lineWidthOf } from '@/lib/tf2-hud/scene/paint';
import { propsOf } from '@/lib/tf2-hud/kv/props';
import { kvAt } from '@/lib/tf2-hud/kv/query';
import { parseCached } from '@/lib/tf2-hud/scene/build';
import { screenScale } from '@/lib/tf2-hud/layout/geometry';
import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import { at, text, type Common, type Fill } from './flow-scene';

/** By hours played, as `CompareClassStats` sorts them: [name token, English, points, hours]. */
const CAREER: readonly (readonly [token: string, name: string, points: number, hours: number])[] = [
  ['Soldier', 'Soldier', 41, 64.2],
  ['Scout', 'Scout', 37, 48.6],
  ['Medic', 'Medic', 33, 39.1],
  ['Demoman', 'Demoman', 44, 31.5],
  ['Engineer', 'Engineer', 29, 27.8],
  ['Sniper', 'Sniper', 24, 18.3],
  ['Pyro', 'Pyro', 26, 15.9],
  ['HWGuy', 'Heavy', 31, 12.4],
  ['Spy', 'Spy', 18, 9.7],
];
const className = (input: Common, name: string) => {
  const row = CAREER.find((c) => c[1] === name) ?? CAREER[0];
  return text(input.source, `TF_Class_Name_${row[0]}`, row[1]);
};

/** `g_PerClassStatDetails`: [token, English, value, the class it was made as, whether MvM keeps it]. */
const RECORDS: readonly (readonly [token: string, words: string, value: number | string, cls: string, mvm: number | string | null])[] = [
  ['MostPoints', 'Most points:', 44, 'Demoman', 212],
  ['MostKills', 'Most kills:', 31, 'Soldier', 187],
  ['MostAssists', 'Most assists:', 22, 'Medic', 96],
  ['MostCaptures', 'Most captures:', 6, 'Scout', null],
  ['MostDefenses', 'Most defenses:', 9, 'Pyro', 14],
  ['MostDamage', 'Most damage:', 7421, 'Demoman', 98304],
  ['MostDestruction', 'Most destruction:', 12, 'Demoman', null],
  ['MostDominations', 'Most dominations:', 4, 'Sniper', null],
  ['LongestLife', 'Longest life:', '9m 42s', 'Engineer', '21m 08s'],
  ['MostHealing', 'Most healing:', 15230, 'Medic', 20466],
  ['MostInvulns', 'Most invulns:', 8, 'Medic', 11],
  ['MostSentryKills', 'Most kills by sentry:', 17, 'Engineer', 143],
  ['MostTeleports', 'Most teleports:', 38, 'Engineer', 52],
  ['MostHeadshots', 'Most headshots:', 14, 'Sniper', 61],
  ['MostBackstabs', 'Most backstabs:', 11, 'Spy', 73],
];

/** `FormatSeconds`. */
const hoursOf = (h: number) => {
  const m = Math.round(h * 60);
  return `${Math.floor(m / 60)}h ${m % 60}m 0s`;
};

export function fillStats(input: Common, fill: Fill, file: string, { interactive = true, mvm = false } = {}): void {
  const { source, screen } = input;
  const set = (name: string, props: Record<string, string>) => fill.set.set(at(file, name), props);
  const src = source.readText(file);
  const root = src === undefined ? undefined : parseCached(src).roots.find((r) => r.children);
  const props = (name: string) => {
    const node = root && kvAt(root, ['StatData', name]);
    return node ? propsOf(node, { env: source.env }) : undefined;
  };
  const px = 1 / screenScale(screen);
  const max = props('ClassBar1A')?.num('wide', 151) ?? 151;
  const start = (name: string) => Number(/^c([+-]?[\d.]+)/i.exec(props(name)?.get('xpos') ?? '')?.[1] ?? 0);
  const c = (x: number) => `c${x < 0 ? '' : '+'}${x}`;
  const left = start('ClassBar1A');
  const right = start('ClassBar1B');
  const gap = 4 * px;
  const most = { A: Math.max(...CAREER.map((r) => r[2])), B: Math.max(...CAREER.map((r) => r[3])) };
  CAREER.forEach(([token, name, points, hours], i) => {
    const n = i + 1;
    fill.vars.set(`class${n}`, text(source, `TF_Class_Name_${token}`, name));
    for (const [side, words, share] of [
      ['A', String(points), points / most.A],
      ['B', hoursOf(hours), hours / most.B],
    ] as const) {
      const label = `ClassBarLabel${n}${side}`;
      const font = pickFont(source.scheme, props(label)?.get('font') ?? 'ScoreboardVerySmall', screen.h);
      const w = font ? lineWidthOf(words, { fontName: font.def.name, px: font.px, weight: font.def.weight }) * px : 20;
      const bar = Math.max(px, max * share);
      const outside = bar + w + gap <= max;
      const x = side === 'A' ? left + max - bar : right;
      set(`ClassBar${n}${side}`, { xpos: c(x), wide: String(bar) });
      set(label, {
        xpos: c(side === 'A' ? (outside ? x - w - gap : x + gap) : outside ? x + bar + gap : x + bar - w - gap),
        labeltext: words,
      });
    }
  });
  let row = 0;
  for (const [token, words, value, cls, inMvm] of RECORDS) {
    if (mvm && inMvm === null) continue;
    row++;
    fill.vars.set(`classrecord${row}label`, text(source, `TF_ClassRecord_${token}`, words));
    fill.vars.set(`classrecord${row}value`, text(source, 'StatSummary_ScoreAsClassFmt', '%s1 (as %s2)', mvm ? (inMvm ?? 0) : value, className(input, cls)));
  }
  for (; row < RECORDS.length; ) {
    row++;
    fill.vars.set(`classrecord${row}label`, '');
    fill.vars.set(`classrecord${row}value`, '');
  }
  if (mvm) set('RecordsLabel1', { labeltext: '#StatSummary_Label_BestMVMMoments' });
  fill.gate.set(at(file, 'StatData'), true);
  fill.gate.set(at(file, 'InteractiveHeaders'), interactive);
  fill.gate.set(at(file, 'NonInteractiveHeaders'), !interactive);
  fill.gate.set(at(file, 'NextTipButton'), interactive);
  fill.gate.set(at(file, 'ResetStatsButton'), interactive);
  fill.gate.set(at(file, 'CloseButton'), false);
  // The Xbox's (`CTFFooter`): the PC's code makes no such panel.
  fill.gate.set(at(file, 'Footer'), false);
  set('BarChartComboA', { [TEXT_KEY]: text(source, 'StatSummary_StatTitle_MostPoints', 'Most points') });
  set('BarChartComboB', { [TEXT_KEY]: text(source, 'StatSummary_StatTitle_TotalPlaytime', 'Total playtime') });
  set('ClassCombo', { [TEXT_KEY]: text(source, 'StatSummary_Label_AsAnyClass', 'As any class:') });
}

/** `g_pszTipsClassImages`, by class number (`#Tip_<class>_<n>`). */
const TIP_IMAGE = ['', 'scout', 'sniper', 'soldier', 'demoman', 'medic', 'heavy', 'pyro', 'spy', 'engineer'];

/** A tip and its class's portrait, picked by a number from 0 up to 1 (`CTFTips::GetRandomTip`). */
export function fillTip(input: Common, fill: Fill, file: string, pick: number): string {
  const { source } = input;
  // A tip that names a key binding (`%+attack%`) would print the placeholder.
  const tips = [...source.strings.entries()].filter(([k, v]) => /^tip_[1-9]_\d+$/.test(k) && !v.includes('%'));
  const tip = tips[Math.floor(pick * tips.length) % Math.max(1, tips.length)];
  const cls = Number(tip?.[0].split('_')[1]) || 0;
  const src = source.readText(file);
  const root = src === undefined ? undefined : parseCached(src).roots.find((r) => r.children);
  const node = root && kvAt(root, ['TipImage']);
  const image = node ? propsOf(node, { env: source.env }) : undefined;
  const words = tip?.[1] ?? '';
  fill.vars.set('tiptext', words);
  fill.gate.set(at(file, 'TipImage'), cls > 0);
  if (cls) fill.set.set(at(file, 'TipImage'), { controlname: 'ImagePanel', image: `class_portraits/${TIP_IMAGE[cls]}`, scaleimage: '1' });
  // Beside the picture (`PerformLayout`): XRES(8), an eightieth of the screen's width.
  const x = Number(/^c([+-]?[\d.]+)/i.exec(image?.get('xpos') ?? '')?.[1] ?? -285) + (image?.num('wide', 35) ?? 35);
  const beside = x + input.screen.w / screenScale(input.screen) / 80;
  fill.set.set(at(file, 'TipText'), { xpos: `c${beside < 0 ? '' : '+'}${beside}`, visible: words ? '1' : '0' });
  return words;
}
