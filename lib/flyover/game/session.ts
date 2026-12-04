/**
 * Spine Run's session (Sprint 16, feature 22, FR-5 to FR-7): the real page behind `RunEnv`, joined to the run's machine.
 * This is the game's lazy chunk (`family.ts` imports it when the run-out's pad first comes up), the only module that
 * touches the document: inert, focus, the live region, the native input a run must stop, the globe, the keys.
 *
 * Native input is blocked only while a run is `playing` (`setPlaying`): non-passive `wheel` and `touchmove` listeners
 * call `preventDefault`, the scroll keys are the game's own bindings (the others that scroll, Page Up and Down, Home and
 * End, are stopped too), and the cancelable `rmh:scroll-to-top` event (19's back-to-top) is cancelled. Every listener comes
 * off with the run.
 */
import { onFlyover } from '../bridge';
import { GAME } from '../constants';
import { isOpenDetail } from '../globe';
import { fill, type PadMount } from '../runout';
import type { FamilyContext, FrameContext, SurfaceKind } from '../types';
import { createAudio } from './audio';
import { type KeyLike, registerSpineRunKeys } from './keys';
import { createRun, type Run, type RunEnv } from './run';
import { loadBest, saveBest } from './score';
import { createSim } from './sim';
import { type GameUi, loadGameUi, type OverlayHandle } from './ui';

export interface Session {
  attach(pad: PadMount): void;
  detach(pad: PadMount): void;
  frame(f: FrameContext): boolean;
  dispose(): void;
}

/** What goes inert while a run is on: the page's content, its sidebar and its margin column. The globe is none of them. */
export const INERT_SELECTOR = 'main#main-content, .site-sidebar, .site-margin';
const SCROLL_KEYS = new Set(['pageup', 'pagedown', 'home', 'end']);
const HUD_KEEP_OUTS = 4;

export async function createSession(ctx: FamilyContext, last: () => FrameContext | null): Promise<Session | null> {
  const loaded: GameUi | null = await loadGameUi();
  if (!loaded) return null;
  const ui: GameUi = loaded;
  const win = window;
  const doc = document;
  const labels = ctx.labels;
  const audio = createAudio();
  let overlay: OverlayHandle | null = null;
  let pad: PadMount | null = null;
  let unmountBar: (() => void) | null = null;
  let unregisterKeys: (() => void) | null = null;
  let run: Run | null = null;
  let disposed = false;
  const inerted: Element[] = [];
  const offs: Array<() => void> = [];
  let offInput: (() => void) | null = null;

  // ── What the machine needs from the page ──────────────────────────────────────────────────────────────────────────

  const surfaceKind = (): SurfaceKind => {
    const kind = doc.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface');
    return (kind as SurfaceKind | null | undefined) ?? 'feed';
  };

  function blockInput(on: boolean): void {
    offInput?.();
    offInput = null;
    if (!on) return;
    const stop = (e: Event): void => {
      if (e.cancelable) e.preventDefault();
    };
    const keydown = (e: KeyboardEvent): void => {
      if (run?.key(e as KeyLike & { repeat?: boolean }, true)) {
        e.preventDefault();
        e.stopImmediatePropagation();
      } else if (SCROLL_KEYS.has(e.key.toLowerCase())) e.preventDefault();
    };
    const keyup = (e: KeyboardEvent): void => {
      if (run?.key(e as KeyLike & { repeat?: boolean }, false)) e.stopImmediatePropagation();
    };
    win.addEventListener('wheel', stop, { passive: false, capture: true });
    win.addEventListener('touchmove', stop, { passive: false, capture: true });
    win.addEventListener('rmh:scroll-to-top', stop, true);
    win.addEventListener('keydown', keydown, true);
    win.addEventListener('keyup', keyup, true);
    offInput = () => {
      win.removeEventListener('wheel', stop, true);
      win.removeEventListener('touchmove', stop, true);
      win.removeEventListener('rmh:scroll-to-top', stop, true);
      win.removeEventListener('keydown', keydown, true);
      win.removeEventListener('keyup', keyup, true);
    };
  }

  const env: RunEnv = {
    setInert(on) {
      if (on) {
        for (const el of Array.from(doc.querySelectorAll(INERT_SELECTOR))) {
          if (el.hasAttribute('inert')) continue;
          el.setAttribute('inert', '');
          inerted.push(el);
        }
      } else {
        for (const el of inerted.splice(0)) el.removeAttribute('inert');
      }
    },
    saveFocus() {
      const el = doc.activeElement instanceof HTMLElement && doc.activeElement !== doc.body ? doc.activeElement : null;
      const apply = (): boolean => {
        const target =
          el?.isConnected === true
            ? el
            : (doc.querySelector<HTMLElement>('[data-fly-game="start"]') ?? doc.getElementById('main-content'));
        target?.focus({ preventScroll: true });
        return target !== null && doc.activeElement === target;
      };
      // The start control is drawn again by the same close that asks for focus, so it may not be in the document yet:
      // one more try a moment later (a response to the close, not a loop).
      return () => {
        if (!apply()) win.setTimeout(() => void apply(), 60);
      };
    },
    focusOverlay: (target) => overlay?.focus(target),
    announce: (text) => overlay?.announce(text),
    setPlaying(on) {
      doc.documentElement.toggleAttribute('data-fly-playing', on);
      blockInput(on);
    },
    render: (view) => overlay?.render(view),
    setTime: (text) => overlay?.setTime(text),
    rewind: () => win.scrollTo({ top: doc.documentElement.scrollHeight, left: win.scrollX, behavior: 'instant' }),
    request: () => ctx.request('physics'),
    audio,
    labels,
    format: (n) => ctx.format.number(n),
    surfaceKind,
    coarse: () => last()?.vp.coarse ?? win.matchMedia('(pointer: coarse)').matches,
    best: { load: loadBest, save: (t) => void saveBest(t) },
  };

  const sim = createSim({ ctx, pad: () => pad, frame: last, win, doc });
  run = createRun(env, sim);
  const r = run;

  offs.push(
    onFlyover('globe', (d) => r.setGlobeOpen(isOpenDetail(d))),
    onFlyover('route', () => r.close('navigation')),
    ctx.on('state', () => r.setEnginePaused(ctx.state() === 'paused')),
  );

  // ── The overlay (timer, mute, close, touch controls, the finish card, the live region) ─────────────────────────────

  function ensureOverlay(parent: HTMLElement): OverlayHandle {
    if (overlay) return overlay;
    const handle = ui.mountOverlay(parent, labels, {
      onMute: () => r.setMuted(!audio.muted()),
      onClose: () => r.close('close'),
      onAgain: () => r.again(),
      onTouch: (action, down) => r.touch(action, down),
    });
    for (let i = 0; i < HUD_KEEP_OUTS; i += 1) {
      offs.push(ctx.keepOut.add(`game-hud-${i}`, () => handle.boxes()[i] ?? null));
    }
    overlay = handle;
    return handle;
  }

  return {
    attach(next) {
      if (disposed) return;
      pad = next;
      const parent = next.hud.el.parentElement;
      if (parent) ensureOverlay(parent);
      unregisterKeys ??= (() => {
        let off: (() => void) | null = null;
        void registerSpineRunKeys().then((remove) => {
          if (disposed) remove();
          else off = remove;
        });
        return () => off?.();
      })();
      const f = last();
      const rect = next.plane.rect;
      const px = f ? Math.max(0, rect.y + rect.h / 2 - Math.max(0, f.strip.top)) : 0;
      unmountBar?.();
      unmountBar = ui.mountBar(next.hud.el as HTMLElement, {
        labels,
        finish: fill(labels['game-finish'] ?? '{{px}} to the finish', { px: ctx.format.number(Math.round(px), 'px') }),
        speed: fill(labels['game-speed'] ?? 'Speed {{speed}} px/s', { speed: ctx.format.number(GAME.cruise) }),
        onStart: () => void r.begin(),
      });
      r.padUp();
    },
    detach(gone) {
      if (pad === gone) pad = null;
      unmountBar?.();
      unmountBar = null;
    },
    frame(f) {
      return r.frame(f);
    },
    dispose() {
      if (disposed) return;
      r.dispose();
      disposed = true;
      for (const off of offs.splice(0)) off();
      unmountBar?.();
      unmountBar = null;
      unregisterKeys?.();
      unregisterKeys = null;
      audio.dispose();
      overlay?.dispose();
      overlay = null;
      blockInput(false);
    },
  };
}
