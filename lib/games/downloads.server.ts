/** The newest files of the games in `lib/games/downloads.ts`, from their releases on GitHub. */
import { z } from 'zod';
import { cachedSWR } from '@/lib/cached.server';
import { pickFile, type System } from '@/lib/games/downloads';

/** The public repository a game is released from, by catalog id. */
const RELEASED_FROM: Readonly<Record<string, string>> = {
  'industrial-messiah': 'rmhstudios/industrial-messiah',
};

const releaseSchema = z.object({
  assets: z.array(z.object({ name: z.string(), browser_download_url: z.url() })),
});

/** GitHub lets one address ask 60 times an hour. A version is out ten minutes at most before it is offered here. */
const FRESH = { ttlMs: 10 * 60_000, swrMs: 24 * 3_600_000 };

function newest(repository: string) {
  return cachedSWR(`games:release:${repository}`, FRESH, async () => {
    const answer = await fetch(`https://api.github.com/repos/${repository}/releases/latest`, {
      headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'rmhstudios.com' },
      signal: AbortSignal.timeout(8_000),
    });
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status} for the newest release of ${repository}`);
    const { assets } = releaseSchema.parse(await answer.json());
    return assets.map((asset) => ({ name: asset.name, url: asset.browser_download_url }));
  });
}

/** Where the newest file for a system is, or null for a game or a system that has none. Throws when nobody can say. */
export async function newestDownload(id: string, system: System): Promise<string | null> {
  if (!Object.hasOwn(RELEASED_FROM, id)) return null;
  const file = pickFile(await newest(RELEASED_FROM[id]), system);
  // A release is written by whoever may push to the repository; this address must lead nowhere but to it.
  return file?.url.startsWith(`https://github.com/${RELEASED_FROM[id]}/releases/download/`) ? file.url : null;
}

/** GitHub's own page of the newest version: where a reader is sent when we cannot ask which files it has. */
export function releasePage(id: string): string | null {
  return Object.hasOwn(RELEASED_FROM, id) ? `https://github.com/${RELEASED_FROM[id]}/releases/latest` : null;
}
