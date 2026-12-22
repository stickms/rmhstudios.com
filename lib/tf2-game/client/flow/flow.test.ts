/** The way into a match: the steps, and the screens drawn from the base HUD's own files. */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { ImageOp, TextOp } from '@/lib/tf2-hud/scene/types';
import type { SceneSource } from '../custom-hud/scene';
import { buildDashboard, buildMapInfo, buildMotd, FLOW_FILES, type FlowScene } from './flow-scene';
import {
  AUTO_JOIN_SECONDS,
  canQueue,
  CASUAL_MODES,
  flowReducer,
  flowWaits,
  initialFlow,
  JOINING_SECONDS,
  modeOn,
  QUEUE_SECONDS,
  type FlowAction,
  type FlowState,
} from './flow-state';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readText = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const source: SceneSource = {
  readText,
  scheme: parseScheme(readText('resource/clientscheme.res')!, PC_ENV),
  env: PC_ENV,
  minmode: false,
  strings: new Map(),
};
const screen = { w: 1280, h: 720 };

const run = (s: FlowState, now: number, ...actions: FlowAction[]) =>
  actions.reduce((cur, a) => flowReducer(cur, a, now), s);
const dash = (flow: FlowState, over: Partial<Parameters<typeof buildDashboard>[0]> = {}) =>
  buildDashboard({ source, screen, flow, now: 0, inGame: false, ...over });
const kinds = (f: FlowScene) => f.targets.map((t) => (t.action.kind === 'request' ? t.action.request : t.action.kind));
const press = (f: FlowScene, kind: string, i = 0) => {
  const hit = f.targets.filter((t) => t.action.kind === kind)[i];
  if (!hit || hit.action.kind === 'request' || hit.action.kind === 'command') throw new Error(`no ${kind} button in ${kinds(f).join(', ')}`);
  return hit.action;
};
const inside = (f: FlowScene) =>
  f.targets.every((t) => t.rect.x >= 0 && t.rect.y >= 0 && t.rect.x + t.rect.w <= screen.w + 1 && t.rect.y + t.rect.h <= screen.h + 1);

describe('the way into a match', () => {
  it('goes from Find a Game to a casual match on the screens’ own buttons, queueing about ten seconds', () => {
    let s = initialFlow();
    s = flowReducer(s, press(dash(s), 'find'), 0);
    s = flowReducer(s, press(dash(s), 'open'), 0);
    expect(s.panels).toEqual(['playlist', 'casual']);
    s = flowReducer(s, press(dash(s), 'queue'), 5);
    expect(s).toMatchObject({ panels: [], queue: { kind: 'casual', at: 5 } });
    s = run(s, 5 + QUEUE_SECONDS - 0.1, { kind: 'tick' });
    expect(s.queue).not.toBeNull();
    let now = 5 + QUEUE_SECONDS;
    s = run(s, now, { kind: 'tick' });
    expect(s.found).toMatchObject({ kind: 'casual', joining: false });
    now += AUTO_JOIN_SECONDS;
    s = run(s, now, { kind: 'tick' });
    expect(s.found?.joining).toBe(true);
    s = run(s, now + JOINING_SECONDS, { kind: 'tick' });
    expect(s.ready).toBe('casual');
    expect(flowWaits(s)).toBe(false);
    expect(run(s, now, { kind: 'started' })).toMatchObject({ ready: null, queue: null, found: null });
  });

  it('Mann Up picks a tour, then missions; Boot Camp goes straight to missions', () => {
    let s = run(initialFlow(), 0, { kind: 'find' }, { kind: 'open', panel: 'mvm-modes' });
    const modes = dash(s);
    s = flowReducer(s, press(modes, 'mvm-mode', 0), 0);
    expect(s.mvm).toMatchObject({ mannUp: true, step: 'tour' });
    const tours = dash(s);
    expect(tours.targets.filter((t) => t.action.kind === 'tour')).toHaveLength(5);
    expect(kinds(tours)).not.toContain('queue');
    s = flowReducer(s, press(tours, 'mvm-step'), 0);
    const missions = dash(s);
    expect(missions.targets.filter((t) => t.action.kind === 'mission').map((t) => t.checked)).toEqual([true, ...Array(7).fill(false)]);
    s = flowReducer(s, press(missions, 'queue'), 0);
    expect(s.queue?.kind).toBe('mvm');

    const camp = run(initialFlow(), 0, { kind: 'mvm-mode', mannUp: false });
    expect(camp.mvm.step).toBe('missions');
    expect(kinds(dash(camp))).toContain('queue');
    // Its advert goes to Mann Up, and its box ticks.
    expect(flowReducer(camp, press(dash(camp), 'mvm-mode'), 0).mvm).toMatchObject({ mannUp: true, step: 'tour' });
    const late = (s: FlowState) => dash(s).targets.find((t) => t.action.kind === 'late')?.checked;
    expect([late(camp), late(run(camp, 0, { kind: 'late' }))]).toEqual([false, true]);
  });

  it('cannot queue with nothing ticked, twice, or while a match is ready', () => {
    let s = initialFlow();
    for (const mode of CASUAL_MODES) s = run(s, 0, { kind: 'mode', mode });
    expect(canQueue(s, 'casual')).toBe(false);
    s = run(initialFlow(), 0, { kind: 'queue', match: 'mvm' });
    expect(run(s, 3, { kind: 'queue', match: 'casual' })).toBe(s);
    expect(run(s, 3, { kind: 'join' }).found).toMatchObject({ kind: 'mvm', at: 3 });
    expect(run(s, 3, { kind: 'leave-queue' }).queue).toBeNull();
  });
});

describe('its screens', () => {
  it('every file is in the base HUD', () => {
    expect(FLOW_FILES.filter((f) => readText(f) === undefined)).toEqual([]);
  });

  it('the bar: Find a Game and Quit at the menu, Resume and Disconnect in a match', () => {
    const menu = dash(initialFlow());
    expect(kinds(menu)).toEqual(expect.arrayContaining(['find', 'quit']));
    expect(kinds(menu)).not.toContain('resume');
    const play = dash(initialFlow(), { inGame: true });
    expect(kinds(play)).toEqual(expect.arrayContaining(['find', 'resume', 'disconnect']));
    expect(inside(menu) && inside(play)).toBe(true);
    const at = (k: string) => play.targets[(kinds(play) as string[]).indexOf(k)].rect;
    expect(at('resume').x + at('resume').w).toBeLessThanOrEqual(at('find').x);
    expect(at('find').x + at('find').w).toBeLessThanOrEqual(at('disconnect').x);
  });

  it('the Casual list’s "?" opens its help bubbles one by one, and nothing else takes a press meanwhile', () => {
    let s = run(initialFlow(), 0, { kind: 'find' }, { kind: 'open', panel: 'casual' });
    s = flowReducer(s, press(dash(s), 'help'), 0);
    expect(s.help).toBe(0);
    const first = dash(s);
    expect(new Set(kinds(first))).toEqual(new Set(['help']));
    const box = first.scene.nodes.find((n) => n.shown && n.name === 'CasualIntro')!.rect;
    const tail = first.scene.nodes.find((n) => n.name === 'calloutarrow')!;
    expect((tail.ops[0] as ImageOp).tail).toHaveLength(3);
    expect(tail.rect.x + tail.rect.w).toBeGreaterThan(box.x);
    expect(inside(first)).toBe(true);
    const shown = (f: FlowScene, name: string) => f.targets.some((t) => t.name === name);
    expect(shown(first, 'PrevButton')).toBe(false);
    for (let i = 0; i < 4; i++) s = flowReducer(s, dash(s).targets.find((t) => t.name === 'NextButton')!.action as FlowAction, 0);
    expect(s.help).toBe(4);
    const last = dash(s);
    expect([shown(last, 'NextButton'), shown(last, 'PrevButton')]).toEqual([false, true]);
    s = run(s, 0, { kind: 'return' });
    expect(s).toMatchObject({ help: null, panels: ['playlist', 'casual'] });
  });

  it('the Casual list keeps a selection and brings it back', () => {
    let s = run(initialFlow(), 0, { kind: 'open', panel: 'casual' }, { kind: 'mode', mode: 'ctf' });
    s = flowReducer(s, press(dash(s), 'save-maps'), 0);
    s = run(s, 0, { kind: 'mode', mode: 'ctf' }, { kind: 'mode', mode: 'pl' });
    s = flowReducer(s, press(dash(s), 'restore-maps'), 0);
    expect([modeOn(s, 'ctf'), modeOn(s, 'pl')]).toEqual([false, true]);
  });

  it('View Maps unfolds a mode’s maps, each with its own box, and the list scrolls to its end', () => {
    let s = run(initialFlow(), 0, { kind: 'open', panel: 'casual' });
    const shut = dash(s);
    const unfold = shut.targets.filter((t) => t.action.kind === 'unfold');
    expect(unfold.length).toBeGreaterThan(2);
    expect(unfold.every((t) => t.expanded === false)).toBe(true);
    s = run(s, 0, { kind: 'unfold', mode: 'ctf' });
    const open = dash(s);
    const maps = open.targets.filter((t) => t.action.kind === 'map');
    expect(maps.map((t) => t.action.kind === 'map' && t.action.map).sort()).toEqual(['ctf_2fort', 'ctf_turbine']);
    expect(open.scroll!.max).toBeGreaterThan(shut.scroll!.max);
    s = flowReducer(s, maps[0].action as FlowAction, 0);
    expect(s.maps.size).toBe(8);
    expect(modeOn(s, 'ctf')).toBe(true);
    s = flowReducer(s, maps[1].action as FlowAction, 0);
    expect(modeOn(s, 'ctf')).toBe(false);
    // Past the end is the end: the last mode's button is on screen there.
    const end = dash(run(s, 0, { kind: 'scroll', to: 9999 }));
    expect(end.scroll).toEqual({ at: open.scroll!.max, max: open.scroll!.max });
    expect(end.targets.some((t) => t.action.kind === 'unfold' && t.action.mode === 'pl')).toBe(true);
    expect(end.targets.filter((t) => t.action.kind === 'scroll')).toHaveLength(1);
    expect(inside(end)).toBe(true);
    s = run(s, 0, { kind: 'mode', mode: 'all' });
    expect(canQueue(s, 'casual')).toBe(false);
  });

  it('the queue drops in with what is queued for, and can be left', () => {
    const f = dash(run(initialFlow(), 0, { kind: 'queue', match: 'mvm' }));
    const words = f.scene.nodes.filter((n) => n.shown && n.name === 'QueueText').flatMap((n) => n.ops.map((o) => (o as TextOp).text));
    expect(words).toEqual(['Queued for Mann vs. Machine']);
    expect(kinds(f)).toContain('leave-queue');
    expect(inside(f)).toBe(true);
  });

  it('the mode list has each mode’s picture, words and button, armed one at a time', () => {
    const s = run(initialFlow(), 0, { kind: 'find' });
    const f = dash(s);
    const images = f.scene.nodes.filter((n) => n.shown && n.name === 'ModeImage').map((n) => (n.ops.find((o) => o.t === 'image') as ImageOp)?.path);
    expect(images).toHaveLength(6);
    expect(images[0]).toBe('materials/vgui/main_menu/main_menu_button_casual');
    expect(kinds(f).filter((k) => k === 'unavailable')).toHaveLength(4);
    expect(inside(f)).toBe(true);
    const opens = f.targets.filter((t) => t.action.kind === 'open');
    const colours = (g: FlowScene) => opens.map((t) => JSON.stringify(g.scene.nodes.find((n) => n.id === t.id)!.ops));
    const lit = dash(s, { hover: opens[1].id });
    expect(colours(lit)[0]).toBe(colours(f)[0]);
    expect(colours(lit)[1]).not.toBe(colours(f)[1]);
  });

  it('panels stack from the right edge; the one under only takes you back', () => {
    const f = dash(run(initialFlow(), 0, { kind: 'open', panel: 'casual' }));
    const frame = (name: string) => f.scene.nodes.find((n) => n.name === name)!.rect;
    expect(frame('CasualCriteria').x + frame('CasualCriteria').w).toBe(screen.w);
    expect(frame('ExpandableList').x).toBeLessThan(frame('CasualCriteria').x);
    expect(kinds(f)).toEqual(expect.arrayContaining(['return', 'close', 'queue']));
    expect(kinds(f)).not.toContain('open');
    expect(f.targets.filter((t) => t.action.kind === 'mode').every((t) => t.checked)).toBe(true);
  });

  it('a match is ready: join it, or it joins by itself', () => {
    const s = run(initialFlow(), 0, { kind: 'queue', match: 'casual' }, { kind: 'join' });
    const f = dash(s, { now: 1 });
    expect(kinds(f)).toContain('join');
    const words = (g: FlowScene) => g.scene.nodes.filter((n) => n.shown && n.file.includes('newmatch')).flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])));
    expect(words(f)).toEqual(expect.arrayContaining(['Your Casual match is ready', 'Joining in 3']));
    // The dashboard hangs it under its bar (30 units showing, 10 of the card behind it), and its words may shrink to fit.
    const card = f.scene.nodes.find((n) => n.name === 'NewMatchFound')!;
    expect(card.rect.y).toBe(Math.trunc((20 * screen.h) / 480));
    const label = f.scene.nodes.find((n) => n.name === 'DescLabel')!.ops.find((o) => o.t === 'text') as TextOp;
    expect(label.fit?.map((x) => x.px)).toHaveLength(3);
    const joining = dash(run(s, 1, { kind: 'join' }), { now: 1 });
    expect(kinds(joining)).not.toContain('join');
  });

  it('the message of the day and the map’s page carry their words and buttons', () => {
    const motd = buildMotd({ source, screen, body: 'Line one\nLine two' });
    expect(kinds(motd)).toEqual(['continue']);
    expect(motd.scene.nodes.flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])))).toContain('Line one\nLine two');
    const info = buildMapInfo({ source, screen, map: 'koth_viaduct', title: 'Viaduct', mode: 'koth', fallback: 'No words.', hasImage: () => true });
    expect(kinds(info).sort()).toEqual(['back', 'continue']);
    const all = info.scene.nodes.filter((n) => n.shown).flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : o.t === 'image' ? [o.path] : [])));
    expect(all).toEqual(expect.arrayContaining(['Viaduct', 'King of the Hill', 'No words.', 'materials/vgui/maps/menu_photos_koth_viaduct']));
  });
});
