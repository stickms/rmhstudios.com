import { expect, it, vi } from 'vitest';
import { paintScene } from '../scene/paint';
import type { ImageOp, Scene } from '../scene/types';

it('an item’s square picture keeps its shape: its middle fills the panel’s height, cut off at the panel’s edge', () => {
  const g = new Proxy({ globalAlpha: 1 } as Record<string, unknown>, { get: (o, k: string) => (o[k] ??= vi.fn()) });
  const op: ImageOp = { t: 'image', rect: { x: 100, y: 50, w: 160, h: 82 }, path: 'icon', item: true };
  const node = { id: 'a', file: '', keyPath: ['a'], name: 'a', control: '', rect: op.rect, z: 0, visible: true, shown: true, isFrame: false, parentId: null, source: { start: 0, end: 0 }, ops: [op] };
  const scene: Scene = { screen: { w: 640, h: 480 }, nodes: [node], images: ['icon'] };
  const images = new Map([['icon', { bitmap: { width: 256, height: 256 }, width: 256, height: 256, alpha: 1 }]]);
  paintScene(g as unknown as CanvasRenderingContext2D, scene, { images } as unknown as Parameters<typeof paintScene>[2]);
  const [, x, y, w, h] = (g.drawImage as ReturnType<typeof vi.fn>).mock.calls[0];
  expect([w, h]).toEqual([128, 128]);
  expect([x, y]).toEqual([116, 27]);
  expect(g.rect).toHaveBeenCalledWith(100, 50, 160, 82);
});
