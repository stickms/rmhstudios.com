/**
 * The pulses (Sprint 16, feature 05; REF-F18, E3).
 *
 * Quiet pulses of light run up the floor, away from the camera, along half of the major columns (a seeded choice from
 * the surface path, so the floor is the same on every visit): a short head in the ink, then a PULSE_TAIL long tail in
 * four steps down to the border ink. Four strokes, never a gradient. Each column runs at PULSE_SPEED ±15 % with its own
 * seeded phase, and the pulses repeat so there is one wherever the window is. They move only on the ambient clock
 * (`FrameContext.time`, frozen when ambient is not permitted), so they stop where they are after the idle timeout.
 * Drawn in the floor layer, in tiles of their own on the grid's rows, so the grid is never redrawn for them.
 */
import { PULSE_SPEED, PULSE_TAIL } from '../constants';
import type { DrawingFamily, DrawingPlane, FamilyContext, Ink } from '../types';
import {
  cellSize,
  halfReach,
  hashString,
  pulseColumn,
  pulseHead,
  pulsePhase,
  pulseResidues,
  pulseSpeed,
  tileHeight,
  tileRows,
  viewTile,
} from './floor-math';

const SVG_NS = 'http://www.w3.org/2000/svg';
/** The bright head's length and its stroke width, px. */
export const HEAD_LEN = 10;
/** The tail's steps. */
export const TAIL_STEPS = 4;
/** One pulse cycle, document px: longer than the window, so at most one copy of a column's pulse is on it (two on tall screens). */
export const CYCLE = 4800;

export type PulseStroke = 'head' | 't0' | 't1' | 't2' | 't3';
export const STROKES: readonly PulseStroke[] = ['head', 't0', 't1', 't2', 't3'];

/** The ink of each stroke: the head in the ink, the tail stepping from the muted ink to the border ink. */
export function pulseInk(ink: Ink): Record<PulseStroke, string> {
  return { head: ink.text, t0: ink.muted, t1: ink.muted, t2: ink.border, t3: ink.border };
}

/** The document rows each stroke of a pulse whose head is at `head` covers: `[from, to]`, running down the page. */
export function pulseStrokes(head: number): Record<PulseStroke, [number, number]> {
  const step = PULSE_TAIL / TAIL_STEPS;
  const t = head + HEAD_LEN;
  return {
    head: [head, t],
    t0: [t, t + step],
    t1: [t + step, t + 2 * step],
    t2: [t + 2 * step, t + 3 * step],
    t3: [t + 3 * step, t + 4 * step],
  };
}

/** `M x a V b` for the part of `[from, to]` that lies inside a tile `[y0, y1]`, in tile coordinates; '' when none. */
export function strokeD(x: number, from: number, to: number, y0: number, y1: number): string {
  const a = Math.max(from, y0);
  const b = Math.min(to, y1);
  if (b <= a) return '';
  return `M${Math.round(x * 10) / 10} ${Math.round((a - y0) * 10) / 10}V${Math.round((b - y0) * 10) / 10}`;
}

interface Tile {
  plane: DrawingPlane;
  paths: Record<PulseStroke, Element>;
  key: string;
}

export function createPulses(path: () => string = () => globalThis.location?.pathname ?? ''): DrawingFamily {
  const tiles = new Map<number, Tile>();
  let ctx: FamilyContext | null = null;
  let seed = 0;
  let residues: number[] = [];
  let seen = '';
  let dirty = true;
  let offs: Array<() => void> = [];

  function makeTile(c: FamilyContext): Tile {
    const plane = c.plane({ layer: 'floor', kind: 'svg', rect: { x: 0, y: 0, w: 1, h: 1 } });
    const svg = plane.el as unknown as Element;
    svg.setAttribute('class', 'fly-plane fly-pulse');
    const paths = {} as Record<PulseStroke, Element>;
    for (const s of STROKES) {
      const p = svg.ownerDocument.createElementNS(SVG_NS, 'path');
      p.setAttribute('class', `fly-p fly-p-${s}`);
      svg.appendChild(p);
      paths[s] = p;
    }
    return { plane, paths, key: '' };
  }

  return {
    id: 'pulses',
    minTier: 1,
    ambient: true,
    mount(c) {
      ctx = c;
      seed = hashString(path());
      residues = pulseResidues(seed);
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
      ];
    },
    layout() {
      dirty = true;
    },
    frame(f) {
      const c = ctx;
      if (!c) return false;
      const state = [
        f.time,
        f.vp.scrollY,
        f.vp.w,
        f.vp.h,
        f.strip.left,
        f.strip.right,
        f.strip.top,
        f.strip.bottom,
        f.cam.progress,
        f.ink.text,
        f.ink.muted,
        f.ink.border,
      ].join('|');
      if (dirty || state !== seen) {
        dirty = false;
        seen = state;
        const cell = cellSize(f.strip);
        const segH = tileHeight(f.vp.h);
        const rows = tileRows(f.vp, 0, f.strip.bottom + f.vp.h);
        const byK = new Map(rows.map((r) => [r.k, r]));
        const reach = new Map<number, number>();
        let widest = f.vp.w / 2;
        for (const r of rows) {
          const v = viewTile(f.geometry, f.cam, f.vp, r);
          const w = v.visible ? halfReach(f.vp.w, v.scale) : 0;
          reach.set(r.k, w);
          widest = Math.max(widest, w);
        }
        const acc = new Map<number, Record<PulseStroke, string>>();
        const lo = f.vp.scrollY - 3 * f.vp.h - PULSE_TAIL - HEAD_LEN;
        const hi = f.vp.scrollY + 2 * f.vp.h;
        const c0 = Math.floor((f.vp.w / 2 - widest - f.strip.left) / cell);
        const c1 = Math.ceil((f.vp.w / 2 + widest - f.strip.left) / cell);
        const copyLo = Math.floor(lo / CYCLE) - 1;
        const copyHi = Math.ceil(hi / CYCLE);
        for (let col = c0; col <= c1; col += 1) {
          if (!pulseColumn(seed, residues, col)) continue;
          const speed = pulseSpeed(seed, col, PULSE_SPEED);
          const phase = pulsePhase(seed, col, CYCLE);
          const colX = f.strip.left + col * cell;
          for (let copy = copyLo; copy <= copyHi; copy += 1) {
            const head = pulseHead(speed, phase, CYCLE, f.time, copy);
            if (head > hi || head + HEAD_LEN + PULSE_TAIL < lo) continue;
            const strokes = pulseStrokes(head);
            const kA = Math.floor(head / segH);
            const kB = Math.floor((head + HEAD_LEN + PULSE_TAIL) / segH);
            for (let k = kA; k <= kB; k += 1) {
              const row = byK.get(k);
              const half = reach.get(k) ?? 0;
              if (!row || half === 0 || Math.abs(colX - f.vp.w / 2) > half) continue;
              const x = colX - (f.vp.w / 2 - half);
              let slotAcc = acc.get(row.slot);
              if (!slotAcc) acc.set(row.slot, (slotAcc = { head: '', t0: '', t1: '', t2: '', t3: '' }));
              for (const s of STROKES) slotAcc[s] += strokeD(x, strokes[s][0], strokes[s][1], row.y, row.y + row.h);
            }
          }
        }
        const ink = pulseInk(f.ink);
        for (const row of rows) {
          const d = acc.get(row.slot);
          let tile = tiles.get(row.slot);
          if (!d) {
            if (tile && tile.key !== '') {
              (tile.plane.el as unknown as HTMLElement).style.display = 'none';
              tile.key = '';
            }
            continue;
          }
          if (!tile) {
            tile = makeTile(c);
            tiles.set(row.slot, tile);
          }
          const half = reach.get(row.k) ?? 0;
          const key = `${row.k}|${half}|${STROKES.map((s) => d[s]).join('/')}|${ink.head}|${ink.t0}|${ink.t2}`;
          if (key === tile.key) continue;
          tile.key = key;
          const style = (tile.plane.el as unknown as HTMLElement).style;
          if (style.display === 'none') style.display = '';
          tile.plane.setRect({ x: f.vp.w / 2 - half, y: row.y, w: half * 2, h: row.h });
          for (const s of STROKES) {
            tile.paths[s].setAttribute('d', d[s]);
            tile.paths[s].setAttribute('stroke', ink[s]);
          }
        }
        // A slot whose row left the window.
        const live = new Set(rows.map((r) => r.slot));
        for (const [slot, tile] of tiles) {
          if (live.has(slot) || tile.key === '') continue;
          (tile.plane.el as unknown as HTMLElement).style.display = 'none';
          tile.key = '';
        }
      }
      return f.ambient;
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

export const family: DrawingFamily = createPulses();
