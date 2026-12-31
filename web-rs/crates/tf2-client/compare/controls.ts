/** Settings as they are kept, keys, what turns the view, what a device can draw, and hours of input in small. */
import { bindableActions, bindingIndex, defaultKeybinds, IMPULSE_ACTIONS, HELD_ACTIONS, isHeldAction, rebind, unbind, type Action } from '@/lib/tf2-game/client/input/actions';
import { GamepadInput } from '@/lib/tf2-game/client/input/gamepad';
import { applyLook, buildUserCmd, createInputState, drainImpulses, pushImpulse, releaseAll, setHeld } from '@/lib/tf2-game/client/input/input-state';
import { KeyboardMouseInput, keyLabel, releasePointer } from '@/lib/tf2-game/client/input/keyboard-mouse';
import { dragToLook, floatingOrigin, isTouchFirst, knobOffset, stickVector } from '@/lib/tf2-game/client/input/touch';
import { FrameGovernor, pixelRatioFor, planQuality, type DeviceInfo } from '@/lib/tf2-game/client/quality';
import { defaultSettings, devConsoleEnabled, loadSettings, mouseToDegrees, saveSettings, zoomSensitivityScale, type GameSettings } from '@/lib/tf2-game/client/settings';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, near, type Dice } from './dice';

export const KEPT = 120;
const GAMES = ['tf2', 'hl2', 'portal', 'csgo'] as const;
const CODES = ['KeyW', 'KeyA', 'KeyS', 'KeyD', 'KeyE', 'KeyG', 'KeyQ', 'KeyZ', 'Space', 'Tab', 'Escape', 'Digit1', 'Digit3', 'Digit9', 'ControlLeft', 'ShiftLeft', 'ArrowUp', 'F5', 'Numpad4', 'Mouse1', 'MWheelUp', 'Period'];
const HOSTILE: unknown[] = [null, 0, -1, 1e9, 0.5, 2, 16, 3.7, true, false, '', 'low', 'on', 'off', 'dot', 'crosshair4', 'rgb(1 2 3)', 'rgb(1 2 3);x', 'url(x)', [], {}, ['KeyA', 5, '<b>', 'KeyB', 'KeyC'], [''], ['ü']];

/** A record with some of its values another's. */
function harmed(d: Dice, of: unknown): unknown {
  if (d.chance(0.12)) return d.pick(HOSTILE);
  if (!of || typeof of !== 'object' || Array.isArray(of)) return of;
  const out: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(of)) if (!d.chance(0.08)) out[key] = harmed(d, value);
  if (d.chance(0.2)) out[d.pick(['hack', 'jump', 'menu', 'slot4', 'fov', 'sensitivity'])] = d.pick(HOSTILE);
  return out;
}

/** Settings anybody could have, and the text they are kept as. */
function some(d: Dice, game: (typeof GAMES)[number]): { text: string; settings: GameSettings } {
  let text = JSON.stringify(harmed(d, defaultSettings(game)));
  if (d.chance(0.05)) text = text.slice(0, d.upTo(text.length));
  const storage = { getItem: () => text, setItem: () => undefined };
  return { text, settings: loadSettings(game, storage) };
}
function written(game: (typeof GAMES)[number], settings: GameSettings): string {
  let text = '';
  saveSettings(game, settings, { getItem: () => null, setItem: (_, value) => (text = value) });
  return text;
}

// A page for the listeners.
type Listener = (event: unknown) => void;
class Spot {
  listeners = new Map<string, Listener[]>();
  tagName = 'DIV';
  isContentEditable = false;
  constructor(readonly inside: Spot[] = []) {}
  addEventListener(kind: string, to: Listener) {
    this.listeners.set(kind, [...(this.listeners.get(kind) ?? []), to]);
  }
  removeEventListener() {}
  contains(other: Spot): boolean {
    return other === this || this.inside.includes(other);
  }
  requestPointerLock() {}
  fire(kind: string, event: object) {
    for (const to of this.listeners.get(kind) ?? []) to(event);
  }
}
let now = 0;
const page = { pads: [] as unknown[], focus: true };
const body = new Spot();
const doc = Object.assign(new Spot(), { body, pointerLockElement: null as unknown, hasFocus: () => page.focus, exitPointerLock: () => undefined });
const win = new Spot();
Object.assign(globalThis, { window: win, document: doc, HTMLElement: Spot, Node: Spot });
Object.defineProperty(globalThis, 'navigator', { value: { getGamepads: () => page.pads }, configurable: true });
Object.defineProperty(globalThis, 'performance', { value: { now: () => now }, configurable: true });

const pad = (d: Dice) => ({
  connected: d.chance(0.95),
  mapping: d.chance(0.9) ? 'standard' : '',
  axes: Array.from({ length: d.pick([4, 4, 4, 2]) }, () => Math.round((d.next() * 2 - 1) * 100) / 100),
  buttons: Array.from({ length: d.pick([16, 17, 10]) }, () => ({ pressed: d.chance(0.15), value: d.pick([0, 0, 0, 0.2, 0.36, 1]) })),
});

/** What a player does at the page, and the commands that come of it. */
function session(d: Dice, few: boolean): Case {
  const game = d.pick(GAMES);
  const { text, settings } = some(d, game);
  const shares = d.chance(0.3);
  const state = createInputState();
  const target = new Spot();
  const field = Object.assign(new Spot(), { tagName: 'INPUT' });
  const inner = new Spot();
  const scope = new Spot([target, inner]);
  const away = new Spot();
  [win, doc].forEach((spot) => spot.listeners.clear());
  doc.pointerLockElement = null;
  [now, page.focus, page.pads] = [0, true, []];
  const asked: string[] = [];
  let locks = 0;
  const keyboard = new KeyboardMouseInput({ target: target as never, state, getSettings: () => settings, onImpulse: (action) => asked.push(action), ...(shares ? { keyScope: scope as never } : {}) });
  keyboard.lock = async () => (locks++, true);
  keyboard.attach();
  const pads = new GamepadInput(state, game, () => settings);
  const view = { x: 0, y: 0, z: 0 };
  const acts: unknown[] = [];
  const got: unknown[] = [];
  const ons: Record<string, Spot> = { Field: field, Body: body, Game: inner, Elsewhere: away };
  for (let i = few ? 12 : 60; i > 0; i--) {
    now += d.pick([1, 16, 100, 500]);
    let ours = false;
    const event = { preventDefault: () => (ours = true) };
    const kind = d.pick(['down', 'down', 'down', 'up', 'up', 'mouse', 'mouseup', 'move', 'wheel', 'lock', 'lock', 'blur', 'pointer', 'pads', 'pads', 'flags', 'touch', 'command', 'command', 'look', 'push', 'release']);
    const code = d.chance(0.7) ? d.pick(CODES) : d.pick(Object.values(settings.keybinds).flat());
    const binds = Object.values(settings.keybinds).flat();
    let act: unknown[] = [kind];
    if (kind === 'down') {
      const [on, repeat] = [d.pick(['Field', 'Body', 'Body', 'Game', 'Elsewhere']), d.chance(0.2)];
      act = [kind, code, repeat, on];
      win.fire('keydown', { ...event, code, repeat, target: ons[on] });
    } else if (kind === 'up') {
      act = [kind, code];
      win.fire('keyup', { code });
    } else if (kind === 'mouse' || kind === 'mouseup') {
      const button = d.upTo(5);
      act = [kind, button];
      (kind === 'mouse' ? target : win).fire(kind === 'mouse' ? 'mousedown' : 'mouseup', { ...event, button });
    } else if (kind === 'move') {
      act = [kind, d.upTo(200) - 100, d.upTo(80) - 40];
      win.fire('mousemove', { movementX: act[1], movementY: act[2] });
    } else if (kind === 'wheel') {
      act = [kind, d.pick([-100, 0, 53])];
      target.fire('wheel', { ...event, deltaY: act[1] });
    } else if (kind === 'lock') {
      const [locked, own, focus] = [d.chance(0.6), d.chance(0.3), d.chance(0.8)];
      act = [kind, locked, own, focus];
      page.focus = focus;
      if (own) releasePointer(doc as never);
      if (own && !doc.pointerLockElement) act[2] = false;
      doc.pointerLockElement = locked ? target : null;
      doc.fire('pointerlockchange', {});
    } else if (kind === 'blur') win.fire('blur', {});
    else if (kind === 'pointer') {
      const on = d.pick(['Game', 'Elsewhere']);
      act = [kind, on === 'Game'];
      win.fire('pointerdown', { target: ons[on] });
    } else if (kind === 'pads') {
      page.pads = d.chance(0.15) ? [] : [d.chance(0.2) ? null : pad(d), ...(d.chance(0.2) ? [pad(d)] : [])];
      const dt = d.pick([0.016, 0.1]);
      act = [kind, page.pads, dt];
      pads.poll(dt);
    } else if (kind === 'flags') {
      const flags = [d.chance(0.3), d.chance(0.3), d.chance(0.2), d.chance(0.2), d.pick([1, 0.5, 0])] as const;
      act = [kind, ...flags];
      [state.menuOpen, state.pdaOpen, state.suspended, state.cursor, state.lookScale] = flags;
    } else if (kind === 'touch') {
      const [action, down] = [d.pick(HELD_ACTIONS), d.chance(0.7)];
      act = [kind, action, down, d.next() * 2 - 1, d.next() * 2 - 1, d.next() * 9, d.next() * 9];
      setHeld(state, 'touch', action, down);
      [state.analog.touch.x, state.analog.touch.y] = [act[3] as number, act[4] as number];
      state.lookYaw += act[5] as number;
      state.lookPitch += act[6] as number;
    } else if (kind === 'push') {
      act = [kind, d.pick(IMPULSE_ACTIONS), d.chance(0.5)];
      pushImpulse(state, act[1] as never, act[2] as boolean);
    } else if (kind === 'release') releaseAll(state);
    else if (kind === 'look') applyLook(state, view, settings);
    const out: unknown[] = [ours, asked.splice(0), locks];
    locks = 0;
    if (kind === 'command') {
      const slots = d.pick([undefined, [], [3], [1, 2, 3], [1, 2, 3, 4, 5, 6]]);
      const weapons = slots && { slots, active: d.upTo(5), last: d.upTo(5) };
      act = [kind, weapons ?? null];
      const quick = state.weaponQuick ?? false;
      const { viewAngles, forwardMove, sideMove, buttons, weaponSelect } = buildUserCmd(state, view, settings, weapons);
      out.push([near(viewAngles.x), near(viewAngles.y), near(forwardMove), near(sideMove), buttons, weaponSelect, quick, drainImpulses(state)]);
    }
    acts.push([now, ...act]);
    got.push(out);
    void binds;
  }
  return { ask: { session: acts, game, text, shares }, got };
}

function quality(d: Dice): Case {
  const of = <T>(...all: T[]): T => d.pick(all);
  const device: DeviceInfo = {
    webgl2: true,
    maxTextureSize: of(0, 256, 4096, 8192, 16384),
    deviceMemory: of(undefined, 1, 2, 4, 8),
    cores: of(undefined, 2, 4, 8),
    touchFirst: d.chance(0.2),
    mobileUa: d.chance(0.2),
    gpu: of('', 'ANGLE (NVIDIA GeForce)', 'Intel(R) UHD Graphics 620', 'Apple GPU', 'Intel(R) Iris', 'x LLVMpipe'),
    dpr: of(0, 0.5, 1, 1.25, 3),
  };
  const { text, settings } = some(d, 'tf2');
  const plan = planQuality(device, settings.quality, settings.video);
  const governor = new FrameGovernor(plan);
  const frames: number[] = [];
  const scales: unknown[] = [];
  let ms = 16;
  for (let i = 0; i < 1500; i++) {
    if (i % 150 === 0) ms = of(10, 16, 18, 25, 40, 70, 0, 300);
    if (i % 150 === 0) frames.push(ms);
    if (governor.sample(ms)) scales.push([i, governor.scale]);
  }
  return {
    ask: { device: { ...device, deviceMemory: device.deviceMemory ?? null, cores: device.cores ?? null }, text, frames },
    got: { plan, bare: planQuality(device, settings.quality), scales, ratio: pixelRatioFor(plan, device.dpr, governor.scale) },
  };
}

function sums(d: Dice): Case {
  const game = d.pick(GAMES);
  const { text, settings } = some(d, game);
  const at = () => Math.round(d.next() * 4000) / 10;
  const [a, b, from, to] = [{ x: at(), y: at() }, { x: at(), y: at() }, { x: at(), y: at() }, { x: at() + 200, y: at() + 200 }];
  const radius = d.pick([56, 30, 100, 0]);
  const pointers = { coarsePointer: d.chance(0.7), anyFinePointer: d.chance(0.3), hoverNone: d.chance(0.7), maxTouchPoints: d.upTo(3) };
  const [dx, dy, fov] = [d.upTo(300) - 150, d.upTo(300) - 150, d.pick([0, 20, 75, 90])];
  const turned = mouseToDegrees(dx, dy, settings, settings.sensitivity);
  const code = d.pick([...CODES, 'Semicolon', 'AltRight', 'Backquote', 'Key', 'KeyAB', 'Digit', 'Mouse9', 'MWheelLeft', 'IntlRo', 'CapsLock']);
  const action = d.pick([...HELD_ACTIONS, ...IMPULSE_ACTIONS]) as Action;
  const bound = rebind(settings.keybinds, action, code);
  const list = (binds: object) => Object.entries(binds);
  return {
    ask: { game, text, a, b, from, to, radius, pointers: Object.values(pointers), dx, dy, fov, code, action },
    got: {
      kept: written(game, settings),
      usual: written(game, defaultSettings(game)),
      stick: stickVector(a, b, radius),
      knob: knobOffset(a, b, radius),
      origin: floatingOrigin(a, { left: from.x, top: from.y, right: to.x, bottom: to.y }, radius),
      touch: isTouchFirst(pointers),
      drag: Object.values(dragToLook(dx, dy, settings.touch.lookSensitivity, settings.invertY)),
      turned: [near(turned.yaw), near(turned.pitch)],
      zoom: zoomSensitivityScale(fov, settings.fov, settings.zoomSensitivityRatio),
      console: [devConsoleEnabled(settings, true), devConsoleEnabled(settings, false)],
      label: keyLabel(code),
      binds: [list(bound), list(unbind(bound, action)), bindingIndex(bound).get(code)],
      list: bindableActions(game),
      held: isHeldAction(action),
      fixed: defaultKeybinds(game).menu,
    },
  };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 7907 + 3);
    yield i % 4 === 0 ? quality(d) : i % 4 === 1 ? sums(d) : session(d, count === KEPT);
  }
}
