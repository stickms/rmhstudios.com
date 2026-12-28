import { describe, expect, it } from 'vitest';
import { dedupeOgRender } from '../render.server';

describe('og render helpers', () => {
  it('dedupeOgRender shares one render per key and clears after settle', async () => {
    let calls = 0;
    const render = async () => {
      calls++;
      await new Promise((r) => setTimeout(r, 10));
      return Buffer.from('x');
    };
    const [a, b] = await Promise.all([dedupeOgRender('k', render), dedupeOgRender('k', render)]);
    expect(calls).toBe(1);
    expect(a).toBe(b);
    await dedupeOgRender('k', render);
    expect(calls).toBe(2);
  });

  it('does not memoize failures', async () => {
    await expect(dedupeOgRender('f', () => Promise.reject(new Error('boom')))).rejects.toThrow('boom');
    await expect(dedupeOgRender('f', async () => Buffer.from('ok'))).resolves.toBeInstanceOf(Buffer);
  });
});
