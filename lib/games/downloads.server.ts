/** The newest files of the games in `lib/games/downloads.ts`, from their releases on GitHub. */
import { z } from 'zod';
import { cached, peekL1, putL1 } from '@/lib/cached.server';
import { pickFile, type System } from '@/lib/games/downloads';
import { redisGetJSON, redisSetJSON } from '@/lib/redis.server';

/** The public repository a game is released from, by catalog id. */
const RELEASED_FROM: Readonly<Record<string, string>> = {
  'industrial-messiah': 'rmhstudios/industrial-messiah',
};

const releaseSchema = z.object({
  assets: z.array(z.object({ name: z.string(), browser_download_url: z.url() })),
});

type File = { name: string; url: string };

/** GitHub lets one address ask 60 times an hour, so a new version is offered here five minutes after it is out at most. */
const ASK_EVERY_MS = 5 * 60_000;
/** What it said last, for the time it does not answer. Never offered otherwise: people come for the newest version. */
const REMEMBER_MS = 7 * 24 * 3_600_000;

async function ask(repository: string): Promise<File[]> {
  const answer = await fetch(`https://api.github.com/repos/${repository}/releases/latest`, {
    headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'rmhstudios.com' },
    signal: AbortSignal.timeout(8_000),
  });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status} for the newest release of ${repository}`);
  const { assets } = releaseSchema.parse(await answer.json());
  return assets.map((asset) => ({ name: asset.name, url: asset.browser_download_url }));
}

function newest(repository: string): Promise<File[]> {
  const last = `games:release:last:${repository}`;
  return cached(`games:release:${repository}`, ASK_EVERY_MS, async () => {
    try {
      const files = await ask(repository);
      putL1(last, files, REMEMBER_MS);
      await redisSetJSON(last, files, REMEMBER_MS);
      return files;
    } catch (error) {
      const known = peekL1<File[]>(last) ?? (await redisGetJSON<File[]>(last));
      if (known) return known;
      throw error;
    }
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
