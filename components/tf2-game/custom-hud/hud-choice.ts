/**
 * The HUD the game draws — one per page, shared by the HUD layer, the pause
 * menu's HUD view, the in-game editor and the play page's `?hud=` handoff.
 *
 * Switching never flashes: the new HUD is loaded and prepared (files, fonts,
 * textures, animations — lib/tf2-game/client/custom-hud/renderer.ts) while the
 * old one stays on screen, and only then swapped in. The choice is remembered
 * in localStorage (selection.ts); a draft the HUD editor saves in another tab
 * is picked up when it is the one in use.
 */

import { orFallback } from '@/lib/errors/settle';
import { create } from 'zustand';
import { canDraw, prepareHud, type PreparedHud } from '@/lib/tf2-game/client/custom-hud/renderer';
import {
  DEFAULT_SELECTION,
  DRAFT_CHANNEL,
  isDraftSavedMessage,
  loadSelection,
  saveSelection,
  selectionKey,
  type HudSelection,
} from '@/lib/tf2-game/client/custom-hud/selection';
import { HudLoadError, loadHud, type LoadedHud } from '@/lib/tf2-game/client/custom-hud/source';

export type HudChoiceError = 'missing' | 'forbidden' | 'network';

export interface HudChoiceState {
  /** What the player picked (the active HUD once it has loaded). */
  selection: HudSelection;
  /** The HUD drawn now, the game's own included; null while the first one loads, or when its files cannot (the DOM panels stand in). */
  active: PreparedHud | null;
  /** The selection being loaded, if any. */
  pending: string | null;
  error: HudChoiceError | null;
  /** The in-game HUD editor is open (the game pauses offline and gives it the keys). */
  editorOpen: boolean;
  /** Which selection the HUD editor's store holds (so reopening it keeps the work). */
  editorKey: string | null;
  /** The HUD editor's live mode has the game: it alone says which HUD is drawn. */
  live: boolean;

  /** Read the remembered choice once per page. */
  init(): void;
  /** Switch HUD. Resolves true once it is drawn (false: it failed or a later choice won). */
  choose(
    selection: HudSelection,
    opts?: {
      persist?: boolean;
    },
  ): Promise<boolean>;
  /** Use a HUD that is already loaded (the editor's "Test in game"). */
  apply(
    hud: LoadedHud,
    opts?: {
      persist?: boolean;
    },
  ): Promise<boolean>;
  setEditorOpen(open: boolean): void;
  setEditorKey(key: string | null): void;
  setLive(live: boolean): void;
  clearError(): void;
}

/** A class button is 50 of the HUD's 480 units wide; a finger needs 44 px. */
const CLASS_BUTTON = 50 / 480;

/** The stock HUD on a phone: portrait has no room for a 4:3 HUD, so the page's own panels, made for it, stand in. */
export function hudFits(hud: PreparedHud, touch: boolean, screen: { w: number; h: number }): boolean {
  return !(touch && hud.hud.selection.kind === 'default' && screen.w < screen.h);
}

/** The stock team and class menus, unless their buttons are too small for a finger. A HUD of the player's keeps its own. */
export function menusFit(hud: PreparedHud, touch: boolean, screen: { h: number }): boolean {
  return !(touch && hud.hud.selection.kind === 'default' && screen.h * CLASS_BUTTON < 44);
}

let started = false;
let seq = 0;

function errorOf(e: unknown): HudChoiceError {
  return e instanceof HudLoadError ? e.reason : 'network';
}

export const useHudChoice = create<HudChoiceState>((set, get) => {
  const swapIn = async (hud: LoadedHud, ticket: number): Promise<boolean> => {
    const active = get().active;
    // The next version of the HUD being edited carries over what the edit did not touch.
    const previous = hud.live && active?.hud.live && selectionKey(active.hud.selection) === selectionKey(hud.selection) ? active : null;
    const prepared = await prepareHud(hud, { previous });
    if (ticket !== seq) return false;
    if (!canDraw(prepared)) throw new HudLoadError('network', 'The base HUD files did not load');
    set({
      active: prepared,
      pending: null,
      error: null,
    });
    return true;
  };

  return {
    selection: DEFAULT_SELECTION,
    active: null,
    pending: null,
    error: null,
    editorOpen: false,
    editorKey: null,
    live: false,

    init() {
      if (started || typeof window === 'undefined') return;
      started = true;
      void get().choose(loadSelection(), {
        persist: false,
      });
      try {
        const channel = new BroadcastChannel(DRAFT_CHANNEL);
        channel.onmessage = (e: MessageEvent) => {
          const s = get();
          if (!isDraftSavedMessage(e.data) || s.editorOpen || s.live) return;
          if (s.selection.kind === 'draft' && s.selection.id === e.data.id)
            void s.choose(s.selection, {
              persist: false,
            });
        };
      } catch {
        /* no BroadcastChannel: a reload picks the draft up */
      }
    },

    async choose(selection, opts = {}) {
      const ticket = ++seq;
      const key = selectionKey(selection);
      if (opts.persist !== false) saveSelection(selection);
      set({
        selection,
        pending: key,
        error: null,
      });
      try {
        const hud = await loadHud(selection);
        if (ticket !== seq) return false;
        return await swapIn(hud, ticket);
      } catch (e) {
        if (ticket !== seq) return false;
        // The game's own HUD has the DOM panels to fall back on: nothing went wrong that the player can fix.
        const own = selection.kind === 'default';
        set({
          pending: null,
          error: own ? null : errorOf(e),
          ...(own ? { active: null } : {}),
        });
        // A HUD of the player's that will not load leaves the last one up; with none, the game's own.
        if (!own && !get().active) {
          const base = await orFallback(async () => prepareHud(await loadHud(DEFAULT_SELECTION), { previous: null }), null, { source: 'tf2-hud:default' });
          if (base && canDraw(base) && ticket === seq) set({ active: base });
        }
        return own;
      }
    },

    async apply(hud, opts = {}) {
      const ticket = ++seq;
      if (opts.persist !== false) saveSelection(hud.selection);
      set({
        selection: hud.selection,
        pending: selectionKey(hud.selection),
        error: null,
      });
      try {
        return await swapIn(hud, ticket);
      } catch (e) {
        if (ticket === seq)
          set({
            pending: null,
            error: errorOf(e),
          });
        return false;
      }
    },

    setEditorOpen(open) {
      set({
        editorOpen: open,
      });
    },
    setEditorKey(key) {
      set({
        editorKey: key,
      });
    },
    setLive(live) {
      set({
        live,
      });
    },
    clearError() {
      set({
        error: null,
      });
    },
  };
});
