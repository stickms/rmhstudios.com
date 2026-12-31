/** A game in Rust is told where `public/`'s heavy files are as React is (`assetSource` in play.ts). */
import { afterEach, expect, it, vi } from 'vitest';
import { assetSource } from '../play';

afterEach(() => vi.unstubAllEnvs());

it('says nothing without a CDN, where a path stays itself', () => {
  vi.stubEnv('VITE_CDN_BASE_URL', '');
  expect(assetSource()).toBeNull();
});

it("gives the CDN's origin and each folder's hash from the build's variables", () => {
  const versions = { music: 'a'.repeat(64) };
  vi.stubEnv('VITE_CDN_BASE_URL', 'https://cdn.example.com/');
  vi.stubEnv('STATIC_ASSET_VERSIONS', JSON.stringify(versions));
  expect(assetSource()).toEqual({ base: 'https://cdn.example.com', versions });
});
