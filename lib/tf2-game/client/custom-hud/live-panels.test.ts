/** The panels the HUD's live test adds: target ID and Mann vs. Machine, laid out from the base files. */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { ImageOp, PanelNode, TextOp } from '@/lib/tf2-hud/scene/types';
import { emptyAmmo, emptyConditions, emptyHudState, emptyMeters, type HudState, type HudTarget } from '../hud-state';
import { MvmTest, MVM_PHASE_SECONDS } from '../mvm-test';
import { liveVars, toTestState } from './adapter';
import { bindingsFor, inGameFiles } from './bindings';
import { readMenuText } from './menus';
import { buildMvmScoreboard } from './mvm-scoreboard';
import { InGameScene, type SceneSource } from './scene';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readBase = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const source: SceneSource = {
  readText: readMenuText(readBase),
  scheme: parseScheme(readBase('resource/clientscheme.res')!, PC_ENV),
  env: PC_ENV,
  minmode: false,
  strings: new Map(),
};
const screen = { w: 1280, h: 720 };

function playing(over: Partial<HudState>): HudState {
  return {
    ...emptyHudState(),
    local: {
      id: 1,
      name: 'me',
      team: 2,
      cls: 3,
      alive: true,
      health: 200,
      maxHealth: 200,
      maxBuffedHealth: 300,
      ammo: emptyAmmo(),
      activeSlot: 0,
      activeWeapon: null,
      slots: [],
      meters: emptyMeters(),
      conditions: emptyConditions(),
      engineer: null,
      respawnIn: null,
      spectating: null,
    },
    ...over,
  };
}

function draw(state: HudState) {
  const test = toTestState(state);
  const { scene } = new InGameScene(source).build({
    files: inGameFiles(state, test),
    test,
    vars: liveVars(state, test),
    bindings: bindingsFor(state, test, source.strings, { source }),
    screen,
  });
  const shown = scene.nodes.filter((n) => n.shown);
  // Left to right: panels on one `zpos` paint in the reverse of the file's order.
  const named = (name: string, file?: string) =>
    shown
      .filter((n) => n.name.toLowerCase() === name && (!file || n.file.endsWith(`/${file}.res`)))
      .sort((a, b) => a.rect.x - b.rect.x);
  return { shown, named };
}
const textOf = (n: PanelNode | undefined) => n?.ops.find((o): o is TextOp => o.t === 'text')?.text;
const imageOf = (n: PanelNode | undefined) => n?.ops.find((o): o is ImageOp => o.t === 'image')?.path;

const target = (over: Partial<HudTarget> = {}): HudTarget => ({
  id: 5,
  name: 'Friendly Bot',
  team: 2,
  cls: 5,
  health: 120,
  maxHealth: 150,
  uber: 0.42,
  ...over,
});

describe('target ID', () => {
  it('shows name, charge and health on the target’s team colour, centred', () => {
    const { named } = draw(playing({ target: target() }));
    expect(textOf(named('targetnamelabel')[0])).toBe('Friendly Bot');
    // CTargetID prints a Medic's charge for the player's own team (#TF_playerid_mediccharge); the health
    // number stands beside a building only (CTargetID::DrawHealthIcon); a player's floats over his head.
    expect(textOf(named('targetdatalabel')[0])).toContain('42%');
    const bg = named('targetidbg')[0];
    expect(imageOf(bg)).toContain('color_panel_red');
    expect(Math.abs(bg.rect.x + bg.rect.w / 2 - screen.w / 2)).toBeLessThan(4);
    const enemy = draw(playing({ target: target({ team: 3, uber: null }) }));
    expect(imageOf(enemy.named('targetidbg')[0])).toContain('color_panel_blu');
    expect(textOf(enemy.named('targetdatalabel')[0]) ?? '').toBe('');
  });

  it('is away with nobody under the crosshair', () => {
    expect(draw(playing({ target: null })).named('targetidbg')).toHaveLength(0);
  });
});

describe('round timer and flags', () => {
  const ctf = (over: Partial<HudState['match']> = {}) =>
    playing({
      match: {
        ...emptyHudState().match,
        mode: 'ctf',
        redFlagCaps: 2,
        blueFlagCaps: 1,
        flagCapLimit: 3,
        timer: { remaining: 75, setup: true, paused: false, overtime: false, length: 300 },
        flags: [
          { team: 2, status: 'home', carrierName: '', carriedByLocal: false, returnsIn: null, bearing: 30 },
          { team: 3, status: 'dropped', carrierName: '', carriedByLocal: false, returnsIn: 9, bearing: -90 },
        ],
        ...over,
      },
    });

  it('draws the time and the setup tag in the match bar, whose file hides the ring', () => {
    const { named, shown } = draw(ctf());
    expect(textOf(named('timepanelvalue')[0])).toBe('1:15');
    expect(named('setuplabel')).toHaveLength(1);
    expect(named('overtimelabel')).toHaveLength(0);
    // `if_match` of hudobjectivetimepanel.res; a HUD without the block keeps the ring (round.test.ts).
    expect(named('timepanelprogressbar').concat(named('timepanelbg'))).toHaveLength(0);
    // The game draws the whole bar, not only its clock (CTFHudMatchStatus).
    expect(named('teamstatus')).toHaveLength(1);
    expect(shown.find((n) => n.name === 'TimePanelValue')?.file).toBe('resource/ui/hudmatchstatus.res');
  });

  it('points each compass at its flag and shows the captures', () => {
    const { named } = draw(ctf());
    expect(textOf(named('bluescore')[0])).toBe('1');
    expect(textOf(named('redscore')[0])).toBe('2');
    // BLU's flag is on the left.
    const arrows = named('arrow').map((n) => n.ops[0]);
    expect(arrows).toMatchObject([{ angle: -90 }, { angle: 30 }]);
    expect(named('statusicon').map(imageOf)).toEqual([
      'materials/hud/objectives_flagpanel_ico_flag_dropped',
      'materials/hud/objectives_flagpanel_ico_flag_home',
    ]);
  });

  it('has no timer of its own in King of the Hill and none without one', () => {
    expect(draw(ctf({ mode: 'koth', flags: [] })).named('timepanelprogressbar')).toHaveLength(0);
    expect(draw(ctf({ timer: null })).named('timepanelvalue')).toHaveLength(0);
  });

  it('shows the bomb instead of the score while a wave runs', () => {
    const mvm = (phase: 'setup' | 'wave') => {
      const m = new MvmTest(0);
      m.setHold(phase, 0);
      return draw({ ...ctf(), mvm: { ...m.update(1, 0), bombBearing: 45 } });
    };
    const wave = mvm('wave');
    expect(imageOf(wave.named('briefcase')[0])).toBe('materials/hud/bomb_carried');
    expect(wave.named('arrow').map((n) => n.ops[0])).toMatchObject([{ angle: 45 }]);
    expect(wave.named('bluescore').concat(wave.named('playingto'), wave.named('timepanelvalue'))).toHaveLength(0);
    expect(mvm('setup').named('briefcase')).toHaveLength(0);
  });
});

describe('Mann vs. Machine', () => {
  const at = (phase: 'setup' | 'wave' | 'tank' | 'complete', seconds = 1) => {
    const m = new MvmTest(0);
    m.setHold(phase, 0);
    return m.update(seconds, 0);
  };

  it('lists the wave’s robots between waves and folds them away while it runs', () => {
    const setup = draw(playing({ mvm: at('setup') }));
    expect(setup.named('enemycountimage').map(imageOf)).toEqual([
      'materials/hud/leaderboard_class_scout',
      'materials/hud/leaderboard_class_soldier',
      'materials/hud/leaderboard_class_spy',
    ]);
    expect(setup.named('enemycount').map(textOf).slice(0, 2)).toEqual(['14', '8']);
    expect(setup.named('supportlabel')).toHaveLength(1);
    const icons = setup.named('enemycountimage');
    const mid = (icons[0].rect.x + icons[2].rect.x + icons[2].rect.w) / 2;
    expect(Math.abs(mid - screen.w / 2)).toBeLessThan(12);

    const wave = draw(playing({ mvm: at('wave') }));
    expect(wave.named('enemycountimage')).toHaveLength(0);
    expect(textOf(wave.named('wavecountlabel')[0])).toBe('Wave 1 / 3');
  });

  it('shortens the wave bar as robots fall and shows the credits', () => {
    const early = draw(playing({ mvm: at('wave', 1) })).named('progressbar', 'wavestatuspanel')[0];
    const late = draw(playing({ mvm: at('wave', 40) })).named('progressbar', 'wavestatuspanel')[0];
    expect(late.rect.w).toBeLessThan(early.rect.w);
    expect(textOf(draw(playing({ mvm: at('wave') })).named('currency', 'hudcurrencyaccount')[0])).toBe('$400');
  });

  it('puts a tank’s bar under the wave panel and the summary up after the wave', () => {
    const tank = draw(playing({ mvm: at('tank', 10) }));
    const bar = tank.named('progressbar', 'tankprogressbar')[0];
    const wave = tank.named('background', 'wavestatuspanel')[0];
    expect(bar.rect.y).toBeGreaterThanOrEqual(wave.rect.y + wave.rect.h);
    expect(tank.named('wavecompletelabel')).toHaveLength(0);
    const done = draw(playing({ mvm: at('complete', 6) }));
    expect(textOf(done.named('wavecompletelabel')[0])).toBe('Wave Complete!');
    expect(textOf(done.named('ratingtext')[0])).toBe('B');
  });

  it('plays through on its own and counts the player’s kills', () => {
    const m = new MvmTest(0);
    expect(m.update(1, 0).phase).toBe('setup');
    const start = MVM_PHASE_SECONDS.setup;
    expect(m.update(start, 0).phase).toBe('wave');
    const before = m.update(start + 1, 0);
    const after = m.update(start + 1, 3);
    expect(before.remaining - after.remaining).toBe(3);
    expect(after.credits).toBeGreaterThan(before.credits);
    let t = start;
    for (const p of ['wave', 'tank', 'complete'] as const) t += MVM_PHASE_SECONDS[p];
    for (let s = start + 1; s <= t + 0.5; s += 0.5) m.update(s, 3);
    const next = m.update(t + 1, 3);
    expect([next.phase, next.wave]).toEqual(['setup', 2]);
  });
});

describe('the Mann vs. Machine scoreboard', () => {
  it('replaces the casual one, with the wave, the mission and the defenders', () => {
    const row = { id: 1, name: 'me', team: 2, cls: 3, score: 7, kills: 2, deaths: 0, assists: 0, ping: 12, dead: false, bot: false, dominated: false, nemesis: false, isLocal: true };
    const state = {
      ...playing({ mvm: new MvmTest(0).update(1, 0) }),
      scoreboard: [row, { ...row, id: 2, name: 'Enemy Bot', team: 3, bot: true, isLocal: false }],
    } as HudState;
    const { scene } = buildMvmScoreboard({ kind: 'scoreboard', state, source, screen });
    const words = scene.nodes.filter((n) => n.shown).flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])));
    expect(words).toEqual(expect.arrayContaining(['Wave 1 / 3', 'Crash Course', 'Normal', 'Damage', 'me', '7', '400']));
    expect(words).not.toContain('Enemy Bot');
    expect(scene.nodes.some((n) => n.shown && n.name.toLowerCase() === 'bluescorebg')).toBe(false);
  });
});
