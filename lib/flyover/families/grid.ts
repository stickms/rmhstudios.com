/**
 * The grid floor (Sprint 16, feature 05; REF-F16, F17; plan §The ribbon; validation V-17).
 *
 * One SVG tile per segment row in the `floor` layer, across the whole width the projected sheet reaches: majors a sixth
 * of the strip apart, ten minors to a major, diagonals through the major crossings, minors dropped where their projected
 * spacing falls under GRID_MIN_SPACING. Distance is ink steps, never fog: majors in the muted ink near, the border ink
 * from INK_NEAR on, and past INK_FAR only majors. The pool of light is the grid within ±0.35 H of the focus row, drawn in
 * the ink itself. A tile is redrawn only when what it shows changes (its row, its pool state, its ink step, its spacing
 * cull, its width, the strip, the ink); the pool is re-read when the focus has moved 0.1 H, never every frame.
 */
import { GRID_MINORS } from '../constants';
import type { DrawingFamily, DrawingPlane, FamilyContext, FrameContext, Ink } from '../types';
import {
  cellSize,
  fogDistance,
  gridPaths,
  halfReach,
  inPool,
  inkStep,
  poolFocus,
  spacingVisible,
  tileRows,
  viewTile,
  type GridPaths,
  type GridSpec,
} from './floor-math';

const SVG_NS = 'http://www.w3.org/2000/svg';

/** The ink each class of line is drawn in, by token. */
export function gridInk(ink: Ink): Record<keyof GridPaths, string> {
  return {
    minor: ink.border,
    major: ink.muted,
    majorFar: ink.border,
    diag: ink.border,
    poolMinor: ink.muted,
    poolMajor: ink.text,
  };
}

const CLASSES: Array<keyof GridPaths> = ['diag', 'minor', 'major', 'majorFar', 'poolMinor', 'poolMajor'];

interface Tile {
  plane: DrawingPlane;
  paths: Record<keyof GridPaths, Element>;
  key: string;
}

export function createGrid(): DrawingFamily {
  const tiles = new Map<number, Tile>();
  let ctx: FamilyContext | null = null;
  let offs: Array<() => void> = [];
  let dirty = true;
  let seen = '';

  function makeTile(c: FamilyContext): Tile {
    const plane = c.plane({ layer: 'floor', kind: 'svg', rect: { x: 0, y: 0, w: 1, h: 1 } });
    const svg = plane.el as unknown as Element;
    svg.setAttribute('class', 'fly-plane fly-grid');
    const doc = svg.ownerDocument;
    const paths = {} as Record<keyof GridPaths, Element>;
    for (const cls of CLASSES) {
      const p = doc.createElementNS(SVG_NS, 'path');
      p.setAttribute('class', `fly-g fly-g-${cls}`);
      svg.appendChild(p);
      paths[cls] = p;
    }
    return { plane, paths, key: '' };
  }

  const show = (tile: Tile, on: boolean): void => {
    const style = (tile.plane.el as unknown as HTMLElement).style;
    const want = on ? '' : 'none';
    if (style.display !== want) style.display = want;
  };

  function draw(c: FamilyContext, f: FrameContext, inkKey: string): void {
    const ink = gridInk(f.ink);
    const strip = f.strip;
    const cell = cellSize(strip);
    const rows = tileRows(f.vp, 0, strip.bottom + f.vp.h);
    const used = new Set<number>();
    const focus = poolFocus(f.cam.focusY, f.vp.h);
    for (const row of rows) {
      used.add(row.slot);
      let tile = tiles.get(row.slot);
      if (!tile) {
        tile = makeTile(c);
        tiles.set(row.slot, tile);
      }
      const view = viewTile(f.geometry, f.cam, f.vp, row);
      if (!view.visible) {
        show(tile, false);
        tile.key = '';
        continue;
      }
      show(tile, true);
      const reach = halfReach(f.vp.w, view.scale);
      const pool = inPool(row, focus, f.vp.h);
      const step = inkStep(fogDistance(view.depth, f.vp.h));
      const minorCols = spacingVisible(cell / GRID_MINORS, view.scale);
      const minorRows = spacingVisible(cell / GRID_MINORS, view.scaleY);
      const key = [
        row.k,
        reach,
        pool ? 1 : 0,
        step,
        minorCols ? 1 : 0,
        minorRows ? 1 : 0,
        strip.left,
        strip.right,
        strip.top,
        inkKey,
      ].join('|');
      if (key === tile.key) continue;
      tile.key = key;
      const rect = { x: f.vp.w / 2 - reach, y: row.y, w: reach * 2, h: row.h };
      tile.plane.setRect(rect);
      const spec: GridSpec = {
        ...rect,
        originX: strip.left,
        originY: strip.top,
        cell,
        pool,
        step,
        minorCols,
        minorRows,
      };
      const d = gridPaths(spec);
      for (const cls of CLASSES) {
        const p = tile.paths[cls];
        p.setAttribute('d', d[cls]);
        p.setAttribute('stroke', ink[cls]);
      }
    }
    // Tiles whose row left the window are parked, not removed: the slot is reused when the window comes back.
    for (const [slot, tile] of tiles) {
      if (used.has(slot)) continue;
      show(tile, false);
      tile.key = '';
    }
  }

  return {
    id: 'grid',
    minTier: 1,
    mount(c) {
      ctx = c;
      dirty = true;
      seen = '';
      offs = [
        c.on('layout', () => {
          dirty = true;
        }),
        c.on('theme', () => {
          dirty = true;
          c.request('layout');
        }),
        c.on('tier', () => {
          dirty = true;
          c.request('layout');
        }),
      ];
    },
    layout() {
      dirty = true;
    },
    frame(f) {
      if (!ctx) return false;
      const inkKey = `${f.ink.text}|${f.ink.muted}|${f.ink.border}`;
      // What can change what is drawn: the strip, the ink, the pool's focus (in 0.1 H steps), the window and the camera.
      const state = [
        f.strip.left,
        f.strip.right,
        f.strip.top,
        f.strip.bottom,
        inkKey,
        f.tier,
        poolFocus(f.cam.focusY, f.vp.h),
        f.vp.scrollY,
        f.vp.w,
        f.vp.h,
        f.cam.progress,
      ].join('|');
      if (!dirty && state === seen) return false;
      dirty = false;
      seen = state;
      draw(ctx, f, inkKey);
      return false;
    },
    unmount() {
      for (const o of offs) o();
      offs = [];
      for (const t of tiles.values()) t.plane.remove();
      tiles.clear();
      ctx = null;
    },
  };
}

export const family: DrawingFamily = createGrid();
