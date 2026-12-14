import { existsSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { lruL1 } from '@/lib/cached.server';

/**
 * A Log's pictures keep their place while they load (no layout shift, docs/fouc.md). Markdown has no way to say how big
 * a picture is, so a figure grew from nothing when its picture arrived and pushed its caption and the text below it
 * down. For each picture the site serves itself (a path under `public/`), the server reads its size from the file's
 * header and writes it onto the link as a fragment, `![alt](/a.jpg#size=1200x800)`; `MdImg` turns that into the
 * <img>'s width and height, so the browser reserves the box before a byte of the picture arrives. A remote picture is
 * left as it was.
 *
 * lruL1, not cached(): a header read is cheaper than a Redis round trip, and a path's size does not change within a
 * deploy (a new picture is a new file).
 */
const sizes = lruL1('blog-image-sizes', 2000);
const DAY_MS = 24 * 60 * 60 * 1000;
const IMAGE = /!\[([^\]]*)\]\((\/[^)\s#?]+\.(?:jpe?g|png|webp|avif|gif))(\s+"[^"]*")?\)/gi;

function publicRoots(): string[] {
  return [process.env.NITRO_PUBLIC_DIR, join(process.cwd(), '.output', 'public'), join(process.cwd(), 'public')].filter(
    (root): root is string => !!root,
  );
}

type Size = readonly [number, number];

async function sizeOf(path: string): Promise<Size | null> {
  const hit = sizes.get<Size | null>(path);
  if (hit !== undefined) return hit;
  let found: Size | null = null;
  if (!path.includes('..')) {
    for (const root of publicRoots()) {
      const file = join(root, path);
      if (!existsSync(file)) continue;
      try {
        const meta = await sharp(file).metadata();
        if (meta.width && meta.height) {
          // EXIF orientations 5 to 8 are turned a quarter: the picture is drawn the other way round.
          found = (meta.orientation ?? 1) >= 5 ? [meta.height, meta.width] : [meta.width, meta.height];
        }
      } catch {
        found = null;
      }
      break;
    }
  }
  sizes.set(path, found, DAY_MS);
  return found;
}

/** `markdown` with the size of every local picture written onto its link. Idempotent. */
export async function withImageSizes(markdown: string): Promise<string> {
  const paths = new Set([...markdown.matchAll(IMAGE)].map((m) => m[2]!));
  if (paths.size === 0) return markdown;
  const known = new Map(await Promise.all([...paths].map(async (p) => [p, await sizeOf(p)] as const)));
  return markdown.replace(IMAGE, (all, alt: string, src: string, title: string | undefined) => {
    const size = known.get(src);
    return size ? `![${alt}](${src}#size=${size[0]}x${size[1]}${title ?? ''})` : all;
  });
}
