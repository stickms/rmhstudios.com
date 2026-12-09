// @vitest-environment node
/**
 * /daily's Connections tab reserves only what this device last saw while its lists load (components/party/
 * connections-shape.ts): a skeleton of today's grid and two lists that gave way to "No grids yet" pulled the page up
 * about 485px.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { formatListsShape, parseListsShape, SHAPE_MAX_ROWS } from '../connections-shape';

describe('Connections tab: the loading shape is what this device last saw', () => {
  it('reserves nothing on a first visit, for an unreadable value, or where the lists were last empty', () => {
    expect(parseListsShape(null)).toBeNull();
    expect(parseListsShape('')).toBeNull();
    expect(parseListsShape('nonsense')).toBeNull();
    expect(parseListsShape(formatListsShape({ daily: null, top: [], recent: [] }))).toBeNull();
  });

  it('round-trips the daily grid and each list’s rows, capped at a screenful', () => {
    const many = Array.from({ length: 30 }, (_, i) => i);
    expect(parseListsShape(formatListsShape({ daily: { id: 'g' }, top: [1, 2], recent: many }))).toEqual({
      daily: true,
      top: 2,
      recent: SHAPE_MAX_ROWS,
    });
    expect(parseListsShape(formatListsShape({ daily: null, top: [], recent: [1] }))).toEqual({
      daily: false,
      top: 0,
      recent: 1,
    });
  });

  it('draws the skeleton from the stored shape, never a fixed one, and stores the shape when the lists land', () => {
    const src = readFileSync(join(__dirname, '../ConnectionsPages.tsx'), 'utf8');
    expect(src).toMatch(/parseListsShape\(useSyncExternalStore\(/);
    expect(src).toMatch(/rememberListsShape\(formatListsShape\(next\)\)/);
    expect(src).toMatch(/<GridRowsSkeleton count=\{shape\.top\} \/>/);
    expect(src).toMatch(/<GridRowsSkeleton count=\{shape\.recent\} \/>/);
    expect(src).not.toMatch(/<GridRowsSkeleton count=\{3\} \/>/);
  });
});
