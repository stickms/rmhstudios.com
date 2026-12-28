// =============================================================================
// ALTAIR ENGINE -- Spatial Hash Grid
// =============================================================================
// Fast broad-phase spatial partitioning for collision queries.
// =============================================================================

import { Entity } from './types';

/** An entity, and the first cell (lowest cx, then lowest cy) it was inserted into. */
interface Entry {
  e: Entity;
  minCX: number;
  minCY: number;
}

/** One column of cells: `cells[cy - base]`, holes for the empty ones. */
interface Column {
  base: number;
  cells: (Entry[] | undefined)[];
}

export class SpatialHash {
  private cellSize: number;
  private columns = new Map<number, Column>();

  constructor(cellSize: number = 100) {
    this.cellSize = cellSize;
  }

  /**
   * Remove all entities. Call once per frame before re-inserting.
   */
  clear(): void {
    this.columns.clear();
  }

  /**
   * Insert an entity into every cell its bounding circle overlaps.
   */
  insert(entity: Entity): void {
    const r = entity.radius;
    const minCX = Math.floor((entity.x - r) / this.cellSize);
    const maxCX = Math.floor((entity.x + r) / this.cellSize);
    const minCY = Math.floor((entity.y - r) / this.cellSize);
    const maxCY = Math.floor((entity.y + r) / this.cellSize);

    const entry: Entry = { e: entity, minCX, minCY };
    for (let cx = minCX; cx <= maxCX; cx++) {
      let column = this.columns.get(cx);
      if (!column) {
        column = { base: minCY, cells: [] };
        this.columns.set(cx, column);
      }
      while (column.base > minCY) {
        column.cells.unshift(undefined);
        column.base--;
      }
      for (let cy = minCY; cy <= maxCY; cy++) {
        const at = cy - column.base;
        while (column.cells.length <= at) column.cells.push(undefined);
        (column.cells[at] ??= []).push(entry);
      }
    }
  }

  /**
   * Return all entities whose bounding circles may overlap a query circle, each once.
   *
   * They come by cx, then cy, then insertion, and that order is part of the contract: the replay verifier depends on
   * it. An entity spanning several of the cells is met first in the one nearest its own first cell, so that is the one
   * it counts in. (It used to be a `Set` of the ids seen, which was a third of a co-op step's CPU: every enemy looks up
   * the 13 x 13 cells around it.)
   */
  query(x: number, y: number, radius: number): Entity[] {
    const minCX = Math.floor((x - radius) / this.cellSize);
    const maxCX = Math.floor((x + radius) / this.cellSize);
    const minCY = Math.floor((y - radius) / this.cellSize);
    const maxCY = Math.floor((y + radius) / this.cellSize);

    const results: Entity[] = [];
    for (let cx = minCX; cx <= maxCX; cx++) {
      const column = this.columns.get(cx);
      if (!column) continue;
      const { base, cells } = column;
      const last = Math.min(maxCY, base + cells.length - 1);
      for (let cy = Math.max(minCY, base); cy <= last; cy++) {
        const cell = cells[cy - base];
        if (!cell) continue;
        for (const { e, minCX: ownCX, minCY: ownCY } of cell) {
          if (cx !== minCX && cx !== ownCX) continue;
          if (cy !== minCY && cy !== ownCY) continue;

          // Actual circle-circle overlap test
          const dx = e.x - x;
          const dy = e.y - y;
          const combinedR = e.radius + radius;
          if (dx * dx + dy * dy <= combinedR * combinedR) results.push(e);
        }
      }
    }
    return results;
  }
}
