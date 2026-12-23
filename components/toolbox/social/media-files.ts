import type { MediaItem, PostSound, SocialPost } from '@/lib/toolbox/social/post';
import { mediaType } from '@/lib/toolbox/social/file-type';
import { download, type LoadProgress } from '@/lib/toolbox/convert/download';
import type { PostEntry } from './use-social-posts';

/** One item chosen from a post, with the name its file gets. */
export interface PickedItem {
  /** The post's key and the item's place in it. */
  id: string;
  post: SocialPost;
  item: MediaItem;
  index: number;
  url: string;
  stem: string;
}

/** `nasa-DdHyaYAifb6-2`: who posted it, which post, and which item when there are several. */
function fileStem(post: SocialPost, index: number): string {
  const author = post.author.replace(/[^\w.-]/g, '') || post.platform;
  return `${author}-${post.id}${post.items.length > 1 ? `-${index + 1}` : ''}`;
}

export function itemAt(entry: PostEntry, index: number): PickedItem | null {
  const item = entry.post?.items[index];
  const source = item?.sources[entry.quality[index] ?? 0];
  if (!entry.post || !item || !source) return null;
  return { id: `${entry.key}/${index}`, post: entry.post, item, index, url: source.url, stem: fileStem(entry.post, index) };
}

export function pickedItems(entries: readonly PostEntry[]): PickedItem[] {
  return entries.flatMap((entry) =>
    entry.picked.flatMap((on, index) => {
      const picked = on ? itemAt(entry, index) : null;
      return picked ? [picked] : [];
    }),
  );
}

/** A sound that can play over pictures: a post's own music, or the sound of a video on the page. */
export interface SoundChoice {
  id: string;
  url: string;
  stem: string;
  from: { kind: 'music'; sound: PostSound } | { kind: 'video'; author: string; number: number };
  post: SocialPost;
}

export function soundChoices(entries: readonly PostEntry[]): SoundChoice[] {
  const found = entries.flatMap(({ key, post }) => {
    if (!post) return [];
    const found: SoundChoice[] = [];
    if (post.sound?.url) {
      found.push({ id: `${key}/music`, url: post.sound.url, stem: `${fileStem(post, 0)}-music`, from: { kind: 'music', sound: post.sound }, post });
    }
    post.items.forEach((item, index) => {
      // The smallest copy has the same sound and is the quickest to fetch.
      const small = item.kind === 'video' ? item.sources.at(-1) : undefined;
      if (small) found.push({ id: `${key}/${index}`, url: small.url, stem: fileStem(post, index), from: { kind: 'video', author: post.author, number: index + 1 }, post });
    });
    return found;
  });
  // Music first: a video may turn out to have no sound.
  return [...found.filter((s) => s.from.kind === 'music'), ...found.filter((s) => s.from.kind === 'video')];
}

const kept = new Map<string, File>();
/** Small files already fetched, so choosing a format after saving the original does not fetch it twice. */
const KEEP_BYTES = 40 * 1024 * 1024;

export function forgetMedia(): void {
  kept.clear();
}

/** The file at one of this site's signed media addresses, named by what its bytes are. */
export async function fetchMedia(
  url: string,
  stem: string,
  opts: { sound?: boolean; signal?: AbortSignal; onProgress?: (p: LoadProgress) => void } = {},
): Promise<File> {
  // A video fetched for its sound is named as sound, so it is not the same file.
  const key = opts.sound ? `sound:${url}` : url;
  const had = kept.get(key);
  if (had) return had;
  const chunks = await download(url, { signal: opts.signal, onProgress: opts.onProgress, retryDelays: [800, 3000] });
  const { ext, mime } = mediaType(chunks[0] ?? new Uint8Array(), opts.sound ?? false);
  const file = new File(chunks as BlobPart[], `${stem}.${ext}`, { type: mime });
  if (file.size <= KEEP_BYTES) kept.set(key, file);
  return file;
}
