import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { ImageStore } from '../assets/images';
import { BaseCache } from '../project/base';

describe('files the site refused for now', () => {
  it('asks for a texture again instead of calling it missing', async () => {
    vi.useFakeTimers();
    try {
      const ensure = vi.fn().mockRejectedValueOnce(new Error('429')).mockResolvedValue(undefined);
      const store = new ImageStore(() => undefined, () => {}, ensure);
      store.setLookup(() => undefined);
      await store.preload(['materials/vgui/a']);
      expect(store.get('materials/vgui/a')).toBeUndefined();
      await vi.advanceTimersByTimeAsync(5000);
      await store.preload(['materials/vgui/a']);
      expect(store.get('materials/vgui/a')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('asks for the manifest again after it failed, and names each file by its content', async () => {
    const manifest = vi.fn().mockRejectedValueOnce(new Error('503')).mockResolvedValue({
      source: {},
      files: [['a.res', 1, 'abc']],
    });
    const file = vi.fn(async () => new Uint8Array([1]));
    const cache = new BaseCache({ manifest, file });
    await expect(cache.loadIndex()).rejects.toThrow('503');
    await cache.ensure(['a.res']);
    expect(file).toHaveBeenCalledWith('a.res', 'abc');
  });

  it.each([
    'app/routes/api/tf2-hud/base/$.ts',
    'app/routes/api/tf2-loadout/particles/$.ts',
    'app/routes/api/tf2-loadout/paintkits/$.ts',
    'lib/tf2-loadout/api/tf2-loadout.icons.$id.server.ts',
    'lib/tf2-loadout/api/tf2-loadout.models.$id.server.ts',
  ])('%s has the limit of game files, which come by the hundred', (route) => {
    expect(readFileSync(route, 'utf8')).toContain('rateLimit: GAME_ASSET_RATE_LIMIT');
  });
});
