// @vitest-environment node
/**
 * The home composer holds the server's row as its Suspense fallback (../home-composer-server-row.ts). It must hand the
 * row out once, only when the document has the signed-in row, and never the sign-in prompt.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';

/** A document whose only composer is `html`, with `.home-composer__row--field` inside it when `signedIn`. */
function stubDocument(html: string | null, signedIn: boolean) {
  const composer =
    html === null
      ? null
      : { innerHTML: html, querySelector: (sel: string) => (signedIn && sel === '.home-composer__row--field' ? {} : null) };
  vi.stubGlobal('document', { querySelector: (sel: string) => (sel === '[data-slot="home-composer"]' ? composer : null) });
}

async function load() {
  vi.resetModules();
  return (await import('../home-composer-server-row')).takeServerComposerRow;
}

afterEach(() => vi.unstubAllGlobals());

describe('takeServerComposerRow', () => {
  it('returns the signed-in row once, then nothing', async () => {
    stubDocument('<div class="home-composer__row--field">Compose</div>', true);
    const take = await load();
    expect(take()).toContain('home-composer__row--field');
    expect(take()).toBeNull();
  });

  it('ignores the signed-out prompt', async () => {
    stubDocument('<div class="home-composer__row">Sign in</div>', false);
    const take = await load();
    expect(take()).toBeNull();
  });

  it('is empty when the page has no composer, as after a client navigation', async () => {
    stubDocument(null, false);
    const take = await load();
    expect(take()).toBeNull();
  });

  it('is empty on the server', async () => {
    vi.stubGlobal('document', undefined);
    const take = await load();
    expect(take()).toBeNull();
  });
});
