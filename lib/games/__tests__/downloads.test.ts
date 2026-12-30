import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
// The handler's wrapper builds a database client and the sign-in at import time; nothing here asks either.
vi.mock('@/lib/db.server', () => ({ db: {} }));
vi.mock('@/lib/auth', () => ({ auth: {} }));

import { games } from '@/lib/catalog';
import { SYSTEMS, pickFile, systemOf } from '@/lib/games/downloads';
import { route } from '@/lib/games/api/games.$id.download.server';
import { newestDownload, releasePage } from '@/lib/games/downloads.server';
import { invalidateCached } from '@/lib/cached.server';

const REPO = 'https://github.com/rmhstudios/industrial-messiah';
const file = (name: string, tag = 'v0.5.6') => ({
  name,
  browser_download_url: `${REPO}/releases/download/${tag}/${name}`,
});
/** What 0.5.6 and later have: a file for people, and beside it those the game updates itself from. */
const NOW = [
  'IndustrialMessiah-0.5.6.dmg',
  'IndustrialMessiah-0.5.6.exe',
  'IndustrialMessiah-0.5.6.tar.gz',
  'IndustrialMessiah-v0.5.6-linux.tar.gz',
  'IndustrialMessiah-v0.5.6-macos.zip',
  'IndustrialMessiah-v0.5.6-windows.exe',
  'IndustrialMessiah-v0.5.6-windows.zip',
];
/** What releases up to 0.5.5 had. */
const BEFORE = [
  'IndustrialMessiah-v0.5.5-linux.tar.gz',
  'IndustrialMessiah-v0.5.5-macos.zip',
  'IndustrialMessiah-v0.5.5-windows.exe',
  'IndustrialMessiah-v0.5.5-windows.zip',
];
const WINDOWS =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36';
const MAC =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15';
const LINUX = 'Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0';
const PIXEL =
  'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36';
const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';

const ASKED = 'games:release:rmhstudios/industrial-messiah';
const fetched = vi.fn();
beforeEach(async () => {
  await invalidateCached(ASKED);
  await invalidateCached('games:release:last:rmhstudios/industrial-messiah');
  fetched.mockReset().mockImplementation(async () => Response.json({ assets: NOW.map((name) => file(name)) }));
  vi.stubGlobal('fetch', fetched);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

async function press(path: string, userAgent: string) {
  const id = path.split('/')[3];
  const answer = await route.handlers.GET!({
    request: new Request(`https://rmhstudios.com${path}`, { headers: { 'user-agent': userAgent } }),
    params: { id },
  } as never);
  return [answer.status, answer.headers.get('location')];
}

describe('the file a reader wants', () => {
  it('is the one people open, not the one the game updates itself from', () => {
    const pick = (names: string[]) =>
      SYSTEMS.map(
        (system) =>
          pickFile(
            names.map((name) => ({ name })),
            system,
          )?.name,
      );
    expect(pick(NOW)).toEqual([
      'IndustrialMessiah-0.5.6.exe',
      'IndustrialMessiah-0.5.6.dmg',
      'IndustrialMessiah-0.5.6.tar.gz',
    ]);
    expect(pick(BEFORE)).toEqual([BEFORE[2], BEFORE[1], BEFORE[0]]);
    expect(pick(['trailer.mp4'])).toEqual([undefined, undefined, undefined]);
  });
  it('is for the system their browser names', () => {
    expect([WINDOWS, MAC, LINUX, PIXEL, IPHONE, ''].map(systemOf)).toEqual([
      'windows',
      'mac',
      'linux',
      null,
      null,
      null,
    ]);
  });
});

describe('GET /api/games/$id/download', () => {
  const PATH = '/api/games/industrial-messiah/download';
  const at = (name: string) => [302, `${REPO}/releases/download/v0.5.6/${name}`];

  it('leads straight to the newest file, and asks GitHub once', async () => {
    expect(await press(PATH, WINDOWS)).toEqual(at('IndustrialMessiah-0.5.6.exe'));
    expect(await press(PATH, MAC)).toEqual(at('IndustrialMessiah-0.5.6.dmg'));
    expect(await press(`${PATH}?system=linux`, MAC)).toEqual(at('IndustrialMessiah-0.5.6.tar.gz'));
    expect(fetched).toHaveBeenCalledTimes(1);
  });
  it('shows a phone the page of the game, and lets it load a named system all the same', async () => {
    expect(await press(PATH, IPHONE)).toEqual([302, '/games/industrial-messiah']);
    expect(await press(`${PATH}?system=mac`, IPHONE)).toEqual(at('IndustrialMessiah-0.5.6.dmg'));
  });
  it('knows no other game', async () => {
    expect((await press('/api/games/keelsong/download', WINDOWS))[0]).toBe(404);
    expect((await press('/api/games/constructor/download', WINDOWS))[0]).toBe(404);
  });
  it('offers a new version from the first visitor on, and the last one known while GitHub is away', async () => {
    fetched.mockImplementation(async () => Response.json({ assets: BEFORE.map((name) => file(name, 'v0.5.5')) }));
    const old = [302, `${REPO}/releases/download/v0.5.5/IndustrialMessiah-v0.5.5-windows.exe`];
    expect(await press(PATH, WINDOWS)).toEqual(old);
    vi.useFakeTimers({ now: Date.now() + 6 * 60_000, toFake: ['Date'] });
    fetched.mockImplementation(async () => new Response('', { status: 500 }));
    expect(await press(PATH, WINDOWS)).toEqual(old);
    vi.setSystemTime(Date.now() + 6 * 60_000);
    fetched.mockImplementation(async () => Response.json({ assets: NOW.map((name) => file(name)) }));
    expect(await press(PATH, WINDOWS)).toEqual(at('IndustrialMessiah-0.5.6.exe'));
    expect(fetched).toHaveBeenCalledTimes(3);
  });
  it('falls back to the page of the release when GitHub does not answer', async () => {
    fetched.mockImplementation(async () => new Response('', { status: 500 }));
    expect(await press(PATH, WINDOWS)).toEqual([302, `${REPO}/releases/latest`]);
  });
  it('leads nowhere but to the releases of that game', async () => {
    fetched.mockImplementation(async () =>
      Response.json({
        assets: [{ name: 'IndustrialMessiah-0.5.6.exe', browser_download_url: 'https://example.com/x.exe' }],
      }),
    );
    expect(await press(PATH, WINDOWS)).toEqual([302, '/games/industrial-messiah']);
  });
});

describe('the catalog', () => {
  it('has somewhere to load every such game from, and its page as its address', async () => {
    for (const game of games.filter((g) => g.downloads)) {
      expect(game.href).toBe(`/games/${game.id}`);
      expect(releasePage(game.id), game.id).not.toBeNull();
      expect(await newestDownload(game.id, game.downloads![0]), game.id).not.toBeNull();
    }
  });
});
