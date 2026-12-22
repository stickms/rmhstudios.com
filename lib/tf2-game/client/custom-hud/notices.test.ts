/**
 * What the game's code paints or fills in with no panel file of its own: the kill feed, chat, notification
 * strip and numbered menus (`hudElements`), and the freeze cam's and spectator's words (death-panels.ts).
 */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { AnimSnapshot } from '@/lib/tf2-hud/anim/style';
import type { PanelNode } from '@/lib/tf2-hud/scene/types';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import { TF_DMG_CUSTOM } from '../../data/damage';
import { killIconName, killInfoToken } from '../kill-icons';
import { emptyHudState, type HudChatLine, type HudFreezeCam, type HudKillEntry, type HudState } from '../hud-state';
import { chatLayout, chatRuns, lineAlpha, wrapRuns } from './chat';
import { classTip, deathBindings, freezeText, nemesisText, respawnText, withKeys } from './death-panels';
import { NO_TIMES, NO_UI, type ElementEnv } from './elements';
import { hudElements, notificationText } from './hud-elements';
import { feedRow } from './kill-feed';
import { readMenuText } from './menus';
import { deathIcon, modTextures } from './mod-textures';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readBase = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const scheme = parseScheme(readBase('resource/clientscheme.res')!, PC_ENV);
const ICONS = modTextures(`"sprites" {
  "TextureFileRefs" { "dfile" { "prefix" "d_" } "dnegfile" { "prefix" "dneg_" } }
  "TextureData" {
    "tf_projectile_rocket" { "dfile" "HUD/d_images" "dnegfile" "HUD/dneg_images" "x" "0" "y" "32" "width" "96" "height" "32" }
    "crit" { "dfile" "HUD/d_images" "dnegfile" "HUD/dneg_images" "x" "0" "y" "0" "width" "96" "height" "32" }
    "ico_flag" { "file" "HUD/notify" "x" "0" "y" "0" "width" "32" "height" "32" }
  }
}`);

function env(state: Partial<HudState>, over: Partial<ElementEnv> = {}, files: Record<string, string> = {}): ElementEnv {
  return {
    state: { ...emptyHudState(), now: 100, ...state },
    ui: NO_UI,
    uiAt: NO_TIMES,
    source: {
      readText: readMenuText((p) => files[p] ?? readBase(p)),
      scheme,
      env: PC_ENV,
      minmode: false,
      strings: new Map(),
    },
    chatScheme: scheme,
    icons: ICONS,
    screen: { w: 1280, h: 960 },
    // Ten pixels a letter.
    textWidth: (t) => t.length * 10,
    images: { get: () => ({ width: 512, height: 512 }) } as unknown as ElementEnv['images'],
    anim: {} as AnimSnapshot,
    still: false,
    ...over,
  };
}
const drawn = (e: ElementEnv, id: string): PanelNode[] =>
  hudElements(e)
    .find((x) => x.id === id)
    ?.build() ?? [];
const words = (nodes: readonly PanelNode[]) =>
  nodes.flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])));

const kill = (over: Partial<HudKillEntry> = {}): HudKillEntry => ({
  id: 1,
  at: 99,
  attacker: { id: 1, name: 'Ann', team: 2 },
  assister: null,
  victim: { id: 2, name: 'Bob', team: 3 },
  icon: 'tf_projectile_rocket',
  weaponName: 'Rocket Launcher',
  crit: 0,
  customKill: 0,
  domination: false,
  revenge: false,
  involvesLocal: false,
  deathIcon: 'tf_projectile_rocket',
  ...over,
});

describe('kill feed', () => {
  it('takes the light icons for the local player’s rows, from the HUD’s own sheets', () => {
    expect(deathIcon(ICONS, 'tf_projectile_rocket', false)).toMatchObject({
      path: 'materials/hud/d_images',
      y: 32,
      w: 96,
    });
    expect(deathIcon(ICONS, 'tf_projectile_rocket', true)?.path).toBe('materials/hud/dneg_images');
    expect(modTextures(undefined).size).toBe(0);
  });

  it('puts rows against the right edge: killer, icon, victim, with a glow behind a crit', () => {
    const nodes = drawn(env({ killfeed: [kill({ crit: 2 }), kill({ id: 2, involvesLocal: true })] }), 'HudDeathNotice');
    const row = (id: string) => nodes.find((n) => n.id === `HudDeathNotice/${id}`)!;
    expect(words([row('1')])).toEqual(['Ann', 'Bob']);
    const [plate, killer, victim] = row('1').ops;
    const right = (plate.t === 'rect' && plate.rect.x + plate.rect.w) as number;
    const mine = row('2').ops[0];
    expect(mine.t === 'rect' && mine.rect.x + mine.rect.w).toBe(right);
    expect(mine.t === 'rect' && plate.t === 'rect' && mine.fill.r > plate.fill.r).toBe(true);
    const icon = row('1/icon');
    expect(killer.t === 'text' && killer.rect.x + 30 <= icon.rect.x).toBe(true);
    expect(victim.t === 'text' && victim.rect.x >= icon.rect.x + icon.rect.w).toBe(true);
    expect(nodes.findIndex((n) => n.id.endsWith('1/glow'))).toBeLessThan(
      nodes.findIndex((n) => n.id.endsWith('1/icon')),
    );
    expect(row('2/glow')).toBeUndefined();
    expect(row('2').rect.y).toBeGreaterThan(row('1').rect.y);
  });

  it('writes assists, suicides, captures and buildings as the game does', () => {
    const none = new Map<string, string>();
    expect(feedRow(kill({ assister: { id: 3, name: 'Cat', team: 2 } }), none).killer).toBe('Ann + Cat');
    expect(feedRow(kill({ selfInflicted: true, attacker: null }), none)).toMatchObject({ killer: '', victim: 'Bob' });
    expect(
      feedRow(
        kill({ cappers: ['Ann', 'Cat'], info: '#Msg_Captured', subject: 'the Tower', victim: { id: 0, name: '', team: 0 } }),
        new Map([['msg_captured', 'captured']]),
      ),
    ).toEqual({
      killer: 'Ann, Cat',
      info: 'captured',
      victim: 'the Tower',
    });
    expect(
      feedRow(kill({ object: true, subject: '#TF_Object_Sentry' }), new Map([['tf_object_sentry', 'Sentry Gun']]))
        .victim,
    ).toBe('Sentry Gun (Bob)');
  });

  it('names the icon for how the player died', () => {
    const k = { weapon: 'tf_weapon_knife', weaponDefIndex: 4, customKill: 0, damageType: 0, selfInflicted: false };
    expect(killIconName({ ...k, customKill: TF_DMG_CUSTOM.TF_DMG_CUSTOM_BACKSTAB })).toBe('backstab');
    expect(
      killIconName({
        ...k,
        weapon: 'tf_weapon_sniperrifle',
        weaponDefIndex: 14,
        customKill: TF_DMG_CUSTOM.TF_DMG_CUSTOM_HEADSHOT,
      }),
    ).toBe('headshot');
    expect(
      killInfoToken({ ...k, selfInflicted: true, assisted: false, customKill: TF_DMG_CUSTOM.TF_DMG_CUSTOM_SUICIDE }),
    ).toBe('#DeathMsg_Suicide');
  });
});

describe('chat', () => {
  const line = (over: Partial<HudChatLine> = {}): HudChatLine => ({
    id: 1,
    at: 90,
    name: 'Ann',
    team: 2,
    text: 'hello there',
    teamOnly: false,
    dead: false,
    system: false,
    ...over,
  });

  it('marks the dead, the team and the spectators, and says voice commands in words', () => {
    const said = (l: Partial<HudChatLine>, strings = new Map<string, string>()) =>
      chatRuns(line(l), strings)
        .map((r) => r[0])
        .join('');
    expect(said({})).toBe('Ann :  hello there');
    expect(said({ dead: true, teamOnly: true })).toBe('*DEAD*(TEAM) Ann :  hello there');
    expect(said({ team: 1 })).toBe('*SPEC* Ann :  hello there');
    expect(said({ voice: 'Voice_Menu_Medic', text: 'MEDIC!' }, new Map([['voice_menu_medic', 'ARZT!']]))).toBe(
      '(Voice) Ann: ARZT!',
    );
  });

  it('breaks lines at spaces, and a word wider than the box where it must', () => {
    const rows = wrapRuns([['aaa bbb cccccccc', 'normal']], 50, (s) => s.length * 10).map((r) =>
      r
        .map((x) => x[0])
        .join('')
        .trim(),
    );
    expect(rows).toEqual(['aaa', 'bbb', 'ccccc', 'ccc']);
  });

  it('keeps a line 12 s, fades it, and shows it all again under an open entry', () => {
    const at = (now: number, over: Partial<ElementEnv> = {}) => lineAlpha({ ...env({ now }), ...over }, line());
    expect(at(102)).toBe(1);
    expect(at(103)).toBeGreaterThan(0);
    expect(at(103)).toBeLessThan(1);
    expect(at(103, { still: true })).toBe(0);
    expect(at(105)).toBe(0);
    expect(at(200, { ui: { ...NO_UI, chat: 'all' } })).toBe(1);
  });

  it('is laid out from the HUD’s BaseChat.res, the entry under the history', () => {
    const file =
      '"r" { "HudChat" { "xpos" "50" "ypos" "100" "wide" "280" "tall" "120" } "HudChatHistory" { "xpos" "10" "ypos" "17" "wide" "260" "tall" "75" } "ChatInputLine" { "xpos" "10" "ypos" "395" "wide" "260" "tall" "2" } }';
    const l = chatLayout(env({}, {}, { 'resource/ui/basechat.res': file }));
    expect(l.panel).toEqual({ x: 100, y: 200, w: 560, h: 240 });
    expect(l.input.y).toBeGreaterThanOrEqual(l.history.y + l.history.h);
  });
});

describe('notifications and numbered menus', () => {
  const note = (over: object) => env({ notification: { id: 1, at: 99, ...over } });

  it('reads a prebuilt notification from its team’s file, and a map’s from its token', () => {
    const file =
      '"r" { "Notification_Label" { "labelText" "#TF_CTF_PlayerTeamPickup" } "Notification_Icon" { "icon" "ico_flag" } "Notification_Background" { "image" "../hud/score_panel_red_bg" } }';
    const e = env({}, {}, { 'resource/ui/notifications/notify_enemy_flag_taken_red.res': file });
    e.source = { ...e.source, strings: new Map([['tf_ctf_playerteampickup', 'Your team TOOK it!']]) };
    const n = { id: 1, at: 99, file: 'notify_enemy_flag_taken', team: 2 };
    expect(notificationText(n, e.source)).toBe('Your team TOOK it!');
    e.state = { ...e.state, notification: n };
    const nodes = drawn(e, 'NotificationPanel');
    expect(nodes.some((x) => x.id === 'NotificationPanel/icon')).toBe(true);
    expect(nodes[0].ops[0]).toMatchObject({ t: 'image', path: 'materials/hud/score_panel_red_bg' });
    // Never the raw token.
    expect(notificationText({ id: 2, at: 0, text: '#TF_CTF_Wrong_Goal', fallback: 'Take it back.' }, e.source)).toBe(
      'Take it back.',
    );
  });

  it('is centred on its words and gone after 3 s', () => {
    const plate = drawn(note({ text: 'Hello' }), 'NotificationPanel')[0].ops[0];
    expect(plate.t === 'image' && Math.abs(plate.rect.x + plate.rect.w / 2 - 640)).toBeLessThanOrEqual(1);
    expect(drawn(note({ text: 'Hello', at: 97 }), 'NotificationPanel')).toEqual([]);
  });

  it('numbers the voice menu’s lines with Cancel on 0', () => {
    const menu = [
      { token: 'Voice_Menu_Medic', text: 'MEDIC!' },
      { token: 'Cancel', text: 'Cancel' },
    ];
    expect(words(drawn(env({}, { ui: { ...NO_UI, menu } }), 'HudMenu'))).toEqual(['1. MEDIC!', '0. Cancel']);
  });
});

describe('freeze cam and spectator words', () => {
  const none = new Map<string, string>();
  const fc = (over: Partial<HudFreezeCam> = {}): HudFreezeCam => ({
    killerName: 'Ann',
    killerTeam: 3,
    killerCls: 6,
    killerHealth: 100,
    killerMaxHealth: 300,
    kind: 'player',
    dominated: false,
    revenge: false,
    at: 90,
    nemesis: false,
    ...over,
  });
  const at = (over: Partial<HudState>, local: object = {}): HudState => {
    const s = { ...emptyHudState(), now: 0, ...over };
    return { ...s, local: { ...s.local, team: 2, cls: 3, alive: false, respawnIn: 5, ...local } as HudState['local'] };
  };

  it('says who killed you, again when he dominates you, late when he is dead, and with what building', () => {
    expect(freezeText(fc(), none)).toBe('You were killed by');
    expect(freezeText(fc({ nemesis: true }), none)).toBe('You were killed again by');
    expect(freezeText(fc({ killerDead: true }), none)).toBe('You were killed by the late');
    expect(freezeText(fc({ kind: 'object' }), none)).toBe('You were killed by the Sentry Gun of');
  });

  it('shows the nemesis panel only with something to say, widened to it', () => {
    expect(
      [fc(), fc({ dominated: true, nemesis: true }), fc({ revenge: true }), fc({ nemesis: true })].map((f) =>
        nemesisText(f, none),
      ),
    ).toEqual([null, 'New Nemesis!', 'Revenge!', 'Nemesis']);
    const source = env({}).source;
    const FILE = 'resource/ui/freezepanel_basic.res';
    const bind = (f: HudFreezeCam, width = 80) =>
      deathBindings(at({ freezecam: f }), none, { source, measure: () => width } as unknown as Parameters<
        typeof deathBindings
      >[2]);
    expect(bind(fc()).gate(FILE, 'nemesissubpanel')).toBe(false);
    const b = bind(fc({ dominated: true, nemesis: true }));
    expect(b.gate(FILE, 'nemesissubpanel')).toBe(true);
    const wide = (w: number) => Number(bind(fc({ revenge: true }), w).overrides(FILE, 'nemesislabel')!.wide);
    expect(wide(120) - wide(80)).toBe(40);
    // The killer's plate, and no Steam picture: his name starts where it would be.
    expect(b.overrides(FILE, 'freezepanelbg')).toEqual({ image: '../hud/color_panel_blu' });
    expect(b.gate(FILE, 'avatarimage')).toBe(false);
    expect(b.overrides(FILE, 'freezelabelkiller')).toEqual({ xpos: '49' });
    // A won round lifts the panel by 50 for the win panel.
    const y = (raised: boolean) => bind(fc({ raised })).overrides(FILE, 'freezepanelbase')?.ypos;
    expect(y(false)).toBeUndefined();
    expect(y(true)).toMatch(/^[rc]?-?\d+$/);
  });

  it('counts the respawn in whole seconds and says why there is none', () => {
    const text = (respawnIn: number | null, match: object = {}) =>
      respawnText(at({ match: { ...emptyHudState().match, ...match } }, { respawnIn }), none);
    expect([text(5.9), text(1.9), text(0.9), text(null)]).toEqual([
      'Respawn in: 5 seconds',
      'Respawn in: 1 second',
      'Prepare to respawn',
      null,
    ]);
    expect(text(5, { roundState: 'stalemate' })).toBe('No respawning in Sudden Death');
    expect(text(5, { roundState: 'stalemate', mode: 'arena' })).toBe('No respawning in Arena Mode');
    expect(text(null, { roundState: 'team_win' })).toBe('Respawn in: Wait for next round');
    expect(respawnText(at({}, { team: 1 }), none)).toBeNull();
  });

  it('turns the class’s tips every ten seconds, with the player’s own keys in them', () => {
    const strings = new Map([
      ['tip_3_count', '2'],
      ['tip_3_1', 'one %reload%'],
      ['tip_3_2', 'two'],
    ]);
    const keys = new Map([['reload', 'R']]);
    expect([0, 9, 10, 20].map((now) => classTip(at({ now }), strings, keys))).toEqual([
      'Tip: one R',
      'Tip: one R',
      'Tip: two',
      'Tip: one R',
    ]);
    expect(classTip(at({}), none, keys)).toBe('');
    expect(withKeys('Press [ %+changeclass% ]', new Map())).toBe('Press [ < not bound > ]');
  });

  it('offers spectators a team and players a class, and only spectators the camera’s mode', () => {
    const SPEC = 'resource/ui/spectator.res';
    const keys = new Map([
      ['changeteam', '.'],
      ['changeclass', ','],
      ['jump', 'SPACE'],
    ]);
    const bind = (team: number, k: typeof keys | null = keys) =>
      deathBindings(at({}, { team }), none, { source: env({}).source, keys: k } as unknown as Parameters<
        typeof deathBindings
      >[2]);
    const label = (team: number, k?: null) =>
      bind(team, k === null ? null : keys).overrides(SPEC, 'classorteamlabel')?.labeltext;
    expect([label(1), label(2), label(2, null)]).toEqual([
      'Press [ . ] to Change Team',
      'Press [ , ] to Change Class',
      'Change Class',
    ]);
    expect(bind(2).gate(SPEC, 'switchcammodekeylabel')).toBe(false);
    expect(bind(1).gate(SPEC, 'switchcammodekeylabel')).toBeUndefined();
    expect(bind(1, null).gate(SPEC, 'cycletargetfwdkeylabel')).toBe(false);
  });
});
