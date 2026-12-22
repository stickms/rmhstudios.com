import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import { buildMenuScreen, menuStep, openMenu, type MenuView } from './menu-screens';
import type { DialogPlayer } from './player-dialogs';

const readText = (p: string) => {
  const file = `public/tf2-hud/base/${p}`;
  return existsSync(file) ? readFileSync(file, 'latin1') : undefined;
};
const source = { readText, scheme: parseScheme(readText('resource/clientscheme.res')!, PC_ENV), env: PC_ENV, minmode: false, strings: new Map<string, string>() };
const players: DialogPlayer[] = [
  { id: 1, name: 'Me', team: 2, score: 1, bot: false, isLocal: true },
  { id: 2, name: 'Friend', team: 2, score: 2, bot: true, isLocal: false },
  { id: 3, name: 'Foe', team: 3, score: 3, bot: true, isLocal: false },
];
const open = (view: MenuView) => buildMenuScreen({ source, screen: { w: 1280, h: 720 }, view, items: [], inGame: true, players })!;
const commands = (view: MenuView) => open(view).targets.map((t) => (t.action.kind === 'command' ? t.action.command : ''));
const words = (view: MenuView) => open(view).scene.nodes.flatMap((n) => (n.shown ? n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])) : []));
const step = (view: MenuView, ...list: string[]) => list.reduce<MenuView | null | undefined>((v, c) => (v ? menuStep(v, c, []) : v), view);
const start = (command: string) => openMenu(command)!;

describe('the dialogs about other players', () => {
  it('Mute Players lists everyone else, and mutes and unmutes the one picked', () => {
    const view = start('openmuteplayerdialog');
    expect(words(view)).toEqual(expect.arrayContaining(['MUTE PLAYER', 'Friend', 'Foe', 'BOT']));
    expect(words(view)).not.toContain('Me');
    const muted = step(view, '_player 1', 'mute')!;
    expect(words(muted)).toContain('Muted');
    expect(words(step(muted, 'mute')!)).not.toContain('Muted');
    expect(step(muted, 'back')).toBeNull();
  });

  it('Report Player wants a reason first', () => {
    const view = start('openreportplayerdialog');
    expect(commands(view)).not.toContain('report');
    const list = step(view, '_reason_open')!;
    expect(commands(list)).toEqual(expect.arrayContaining(['_reason 0', '_reason 4']));
    expect(commands(list)).not.toContain('_player 0');
    expect(step(list, 'back')).toMatchObject({ kind: 'report', drop: false });
    const ready = step(list, '_reason 1')!;
    expect(commands(ready)).toContain('report');
    expect(step(ready, 'report')).toBeNull();
  });

  it('Vote Setup: a kick is about a team mate, a map about a map, the rest about nothing', () => {
    const view = start('callvote');
    expect(words(view)).toContain('Friend');
    expect(words(view)).not.toContain('Foe');
    expect(commands(view)).not.toContain('callvote');
    expect(commands(step(view, '_player 0')!)).toContain('callvote');
    const maps = step(view, '_issue 2')!;
    expect(words(maps)).toContain('pl_upward');
    expect(commands(maps)).not.toContain('_reason_open');
    expect(commands(step(view, '_issue 4')!)).toContain('callvote');
    expect(step(view, '_issue 4', 'callvote')).toBeNull();
  });
});
