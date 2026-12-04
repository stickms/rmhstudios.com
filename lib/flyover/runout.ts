/**
 * The run-out (Sprint 16, feature 19, FR-2; reference REF-F39, E26): at the end of a list that has ended, the reader
 * can carry on a little past it, onto a platform that measures the page they have just flown over.
 *
 * Over-scroll without fake scrolling: the run-out is a real spacer, a `div` of `0.7 H − min(250, 0.34 H)` px in the
 * flyover's tail (in flow after the frame: the host's layers are absolutely positioned and clipped, so a spacer there
 * would add no scroll height, V-3). The document is taller only while the flyover is active and only at an ended list
 * (`[data-fly-end]`, set by the surface; 06 sets it on the home feed); the flat page never has it. Its height is eased
 * toward its target with the reference's time constant when the end comes into the window (no jump at the boundary) and
 * eased back when the reader leaves, so the end is real scroll: the keyboard (`Space`, `PageDown`, `ArrowDown`, `End`)
 * and the scrollbar extend into it with no code of ours. On teardown the spacer is removed and the scroll position is
 * clamped to the new maximum.
 *
 * This module is the spacer and the geometry (pure, tested in node) and the hook feature 22 mounts its start bar
 * through (`onPad`). The drawing is `families/runout.ts`.
 */
import { emitFlyover } from './bridge';
import { HATCH, RUNOUT_TAU, SLAB_LIFT } from './constants';
import type { DocRect, DrawingPlane, FamilyContext } from './types';

// ── The numbers this module owns ────────────────────────────────────────────────────────────────────────────────────
/** The spacer is this share of the viewport's height, less `min(RUNOUT_CAP_PX, RUNOUT_CAP_VH · H)` (REF-F39). */
export const RUNOUT_VH = 0.7;
export const RUNOUT_CAP_PX = 250;
export const RUNOUT_CAP_VH = 0.34;
/** The spacer opens once the end of the page is this many viewport heights below the window's bottom edge... */
export const GROW_AHEAD = 1;
/** ...and is let go again when it is this many (a margin so it does not flicker at the boundary). */
export const KEEP_AHEAD = 1.5;
/** A spacer this close to its target takes it, px. */
export const SNAP_PX = 0.5;
/** The platform: the dimension line's distance below the page's end, and its tick length, px. */
export const DIM_Y = 22;
export const DIM_TICK = 6;
/** The pad's top below the page's end, the room kept under it, and the deepest it goes (a share of the viewport). */
export const PAD_TOP = 56;
export const PAD_BOTTOM = 24;
export const PAD_DEPTH_VH = 0.5;
/** The pad stands this high off the sheet, px (a slab's lift). */
export const PAD_LIFT = SLAB_LIFT;
/** The wings: the share of the strip's width on each side of the pad they flare across. */
export const WING_SHARE = 0.2;
/** Over-scroll the globe is not kicked for, px. */
export const KICK_MIN = 8;
/** The over-scroll's release kicks the globe by at most this share of the viewport's height. */
export const KICK_MAX_VH = 0.5;

// ── Pure helpers ────────────────────────────────────────────────────────────────────────────────────────────────────

/** The spacer's full height for a viewport `h` px tall: `0.7 H − min(250, 0.34 H)`. */
export function runoutHeight(h: number): number {
  if (!(h > 0)) return 0;
  return Math.max(0, RUNOUT_VH * h - Math.min(RUNOUT_CAP_PX, RUNOUT_CAP_VH * h));
}

/** One step of the eased height: an exponential approach with the reference's time constant (`0.8 / 6.93` s). */
export function easeToward(current: number, target: number, dt: number): number {
  if (!(dt > 0)) return current;
  const next = current + (target - current) * (1 - Math.exp(-dt / RUNOUT_TAU));
  return Math.abs(target - next) < SNAP_PX ? target : next;
}

export interface WantInput {
  /** `[data-fly-end]` is on the surface: the list has ended. */
  ended: boolean;
  /** The document y where the page ends (the spacer's top), px; NaN when not measured yet. */
  endTop: number;
  scrollY: number;
  /** The viewport's height. */
  h: number;
  /** Whether the spacer is open now (the margin's side of the boundary). */
  open: boolean;
}

/** Whether the spacer should be open: the list ended and its end is within (or, once open, a little past) the window. */
export function runoutWanted(i: WantInput): boolean {
  if (!i.ended || !Number.isFinite(i.endTop) || !(i.h > 0)) return false;
  const gap = i.endTop - (i.scrollY + i.h);
  return gap <= (i.open ? KEEP_AHEAD : GROW_AHEAD) * i.h;
}

/** How far into the spacer the window reaches, px: the over-scroll. */
export function overscrollPx(scrollY: number, h: number, endTop: number, spacer: number): number {
  if (!Number.isFinite(endTop)) return 0;
  return Math.max(0, Math.min(spacer, scrollY + h - endTop));
}

export interface PlatformInput {
  /** The document y of the page's end, and the strip's edges, px. */
  top: number;
  left: number;
  right: number;
  /** The viewport's height. */
  h: number;
}
export interface Platform {
  /** The whole platform: from the page's end to the document's. */
  rect: DocRect;
  /** The dimension line: its y and its end x, document px. */
  dim: { y: number; x0: number; x1: number };
  /** The raised pad, document px. */
  pad: DocRect;
  /** The wings flaring from the pad's sides to the strip's edges (start side first, in physical left, right order). */
  wings: [DocRect, DocRect];
}

/** Where everything of the platform stands, from the page's end and the strip. Zero-sized pieces never appear. */
export function platformGeometry(i: PlatformInput): Platform {
  const room = runoutHeight(i.h);
  const width = Math.max(0, i.right - i.left);
  const padH = Math.max(0, Math.min(PAD_DEPTH_VH * i.h, room - PAD_TOP - PAD_BOTTOM));
  const wing = width * WING_SHARE;
  const padY = i.top + PAD_TOP;
  return {
    rect: { x: i.left, y: i.top, w: width, h: room },
    dim: { y: i.top + DIM_Y, x0: i.left, x1: i.right },
    pad: { x: i.left + wing, y: padY, w: Math.max(0, width - 2 * wing), h: padH },
    wings: [
      { x: i.left, y: padY, w: wing, h: padH },
      { x: i.right - wing, y: padY, w: wing, h: padH },
    ],
  };
}

/**
 * The shares of a wing tried, widest first, when its outer part would meet chrome (P-7). At 1280 px the strip's start
 * edge is the sidebar's, and the platform, seen close to the camera at the end of the run-out, spreads wider than the
 * strip on the screen: a wing that reached the strip's edge always met the sidebar and was never drawn (review of 19).
 * It is now drawn as wide as it can be without meeting chrome; only a wing that meets it even at the narrowest share is
 * left out.
 */
export const WING_TRIMS: readonly number[] = [1, 0.75, 0.5, 0.25];

/** The part of a wing kept at `share`: the side against the pad stays, the outer edge comes in. */
export function trimWing(wing: DocRect, side: 'left' | 'right', share: number): DocRect {
  const w = wing.w * clampShare(share);
  return { x: side === 'left' ? wing.x + wing.w - w : wing.x, y: wing.y, w, h: wing.h };
}

const clampShare = (share: number): number => Math.min(1, Math.max(0, share));

/** The widest share of `WING_TRIMS` that `blocked` lets through, or 0 when none does. */
export function wingShare(blocked: (share: number) => boolean): number {
  for (const share of WING_TRIMS) if (!blocked(share)) return share;
  return 0;
}

/** `{{name}}` filled in (the labels carry templates; i18next leaves a variable it was not given as it is). */
export function fill(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{\{\s*(\w+)\s*\}\}/g, (whole, key: string) => values[key] ?? whole);
}

/** The label's room, px: a mono 12 px glyph is 7.2 px wide, with a gap either side. */
export function labelWidth(text: string): number {
  return Math.ceil(Array.from(text).length * 7.2) + 24;
}

/** The hatch the wings are filled with, in px (the engraving pitch). */
export const WING_HATCH = HATCH;

// ── The hook for 22 ─────────────────────────────────────────────────────────────────────────────────────────────────

/** What a pad hook is handed: the pad's top face in `under`, a `div` in the tail's `hud` layer posed with it, the context. */
export interface PadMount {
  plane: DrawingPlane;
  hud: DrawingPlane;
  ctx: FamilyContext;
}
export type PadHook = (pad: PadMount) => () => void;

interface Mounted {
  hook: PadHook;
  off: (() => void) | null;
}
const hooks = new Set<Mounted>();
let live: PadMount | null = null;
let platform: DocRect | null = null;

/**
 * Feature 22 mounts its start bar here: `mount` runs when the pad appears (and at once when it is already there) and
 * its return value when the pad goes. `hud` is the only place a real button may go, because the drawing layers are
 * `inert` (V-2). Returns the function that unregisters the hook.
 */
export const runout = {
  onPad(mount: PadHook): () => void {
    const rec: Mounted = { hook: mount, off: null };
    hooks.add(rec);
    if (live) rec.off = safe(mount, live);
    return () => {
      hooks.delete(rec);
      rec.off?.();
      rec.off = null;
    };
  },
  /** The platform's rectangle in document px while it is up, else null. */
  platformRect(): DocRect | null {
    return platform ? { ...platform } : null;
  },
};

function safe(hook: PadHook, pad: PadMount): (() => void) | null {
  try {
    return hook(pad);
  } catch {
    return null;
  }
}

/** The family's calls: the pad appeared, moved (the same pad, rebuilt) or went. */
export function padUp(pad: PadMount, rect: DocRect): void {
  live = pad;
  platform = { ...rect };
  for (const rec of hooks) {
    rec.off?.();
    rec.off = safe(rec.hook, pad);
  }
}
export function padDown(): void {
  live = null;
  platform = null;
  for (const rec of hooks) {
    rec.off?.();
    rec.off = null;
  }
}
export function platformUp(rect: DocRect | null): void {
  platform = rect ? { ...rect } : null;
}

// ── The spacer ──────────────────────────────────────────────────────────────────────────────────────────────────────

/** The part of the document the spacer touches. */
export interface SpacerDoc {
  querySelector(selector: string): Element | null;
  createElement(tag: string): HTMLElement;
}

export interface Spacer {
  /** The current height, px. */
  readonly height: number;
  /** The document y of its top, px; NaN until measured. */
  readonly top: number;
  /** Set the height now. */
  set(px: number): void;
  /** Read where it stands, in the read phase (flat geometry): its top, and whether the surface's list has ended. */
  sample(scrollY: number): void;
  readonly ended: boolean;
  /** Take the spacer away; true when it was there. */
  remove(): boolean;
  readonly el: HTMLElement | null;
}

/** The tail's spacer: made on first use inside `[data-flyover-tail]`, removed by `remove()`. */
export function createSpacer(doc: SpacerDoc, name: string): Spacer {
  let el: HTMLElement | null = null;
  let height = 0;
  let top = Number.NaN;
  let ended = false;

  function ensure(): HTMLElement | null {
    if (el) return el;
    const tail = doc.querySelector('[data-flyover-tail]');
    if (!tail) return null;
    const made = doc.createElement('div');
    made.className = 'fly-runout';
    made.setAttribute('aria-hidden', 'true');
    made.setAttribute('data-fly-name', name);
    made.style.height = '0px';
    tail.appendChild(made);
    el = made;
    return made;
  }

  const tailOf = (): Element | null => doc.querySelector('[data-flyover-tail]');

  return {
    get height() {
      return height;
    },
    get top() {
      return top;
    },
    get ended() {
      return ended;
    },
    get el() {
      return el;
    },
    set(px) {
      const next = Math.max(0, px);
      if (next === height && (el !== null || next === 0)) return;
      if (next === 0) {
        this.remove();
        return;
      }
      const node = ensure();
      if (!node) return;
      height = next;
      node.style.height = `${Math.round(next * 100) / 100}px`;
    },
    sample(scrollY) {
      ended = doc.querySelector('[data-fly-end]') !== null;
      // The tail follows the frame in flow and holds nothing else in flow: its top is where the page ends.
      const tail = tailOf();
      if (tail) top = tail.getBoundingClientRect().top + scrollY;
    },
    remove() {
      if (!el) {
        height = 0;
        return false;
      }
      el.remove();
      el = null;
      height = 0;
      return true;
    },
  };
}

/** Ask the engine for a fresh picture of the document (its height changed). */
export function documentChanged(): void {
  emitFlyover('invalidate');
}
