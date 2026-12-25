import { TARGETS } from '@/lib/toolbox/convert/formats';
import { buildJoinPlan } from '@/lib/toolbox/convert/ffmpeg-args';
import type { MediaItem, PostSound, SocialPost } from '@/lib/toolbox/social/post';
import { readJoinAddress, soundAddress, type Join } from '@/lib/toolbox/social/streams';
import { mediaType } from '@/lib/toolbox/social/file-type';
import { download, type LoadProgress } from '@/lib/toolbox/convert/download';
import { jobFor, groupOf, type ItemJob, type ItemOptions } from '@/lib/toolbox/social/item-options';
import { optionsAt, type PostEntry } from './use-social-posts';
import { fetchFromYouTube } from './youtube-connection';

/** One item chosen from a post, with the name its file gets. */
export interface PickedItem {
  /** The post's key and the item's place in it. */
  id: string;
  /** The post's key. */
  entry: string;
  post: SocialPost;
  item: MediaItem;
  index: number;
  url: string;
  stem: string;
  /** How it is saved. */
  options: ItemOptions;
}

/** What has to be done to a fetched item to save it as asked, or null when it is saved as it came. */
export const jobOf = (one: PickedItem, file: File): ItemJob | null => jobFor(groupOf(one.item), file, one.options);

/** The same for the same item saved the same way, so a finished conversion is used again until something changes. */
export const signatureOf = (one: PickedItem) => JSON.stringify([one.url, one.options]);

/**
 * `nasa-DdHyaYAifb6-2`: who posted it, which post, and which item when there are several. A YouTube video has a title,
 * which is what people look for it by.
 */
function fileStem(post: SocialPost, index: number): string {
  if (post.platform === 'youtube') {
    // The characters a file name cannot have on one system or another, and the ones nobody can see.
    const title = post.text.replace(/[\\/:*?"<>|\p{C}]+/gu, ' ').replace(/\s+/g, ' ').trim();
    return `${[...title].slice(0, 100).join('').trim()} [${post.id}]`.trim();
  }
  const author = post.author.replace(/[^\w.-]/g, '') || post.platform;
  return `${author}-${post.id}${post.items.length > 1 ? `-${index + 1}` : ''}`;
}

export function itemAt(entry: PostEntry, index: number): PickedItem | null {
  const item = entry.post?.items[index];
  const source = item?.sources[entry.quality[index] ?? 0];
  if (!entry.post || !item || !source) return null;
  return { id: `${entry.key}/${index}`, entry: entry.key, post: entry.post, item, index, url: source.url, stem: fileStem(entry.post, index), options: optionsAt(entry, index) };
}

/** The items picked in these posts, or with `every`, all that can be had. */
export function pickedItems(entries: readonly PostEntry[], every = false): PickedItem[] {
  return entries.flatMap((entry) =>
    entry.picked.flatMap((on, index) => {
      const picked = on || every ? itemAt(entry, index) : null;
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
      const url = item.streams ? soundAddress(item.streams) : item.kind === 'video' ? item.sources.at(-1)?.url : null;
      if (url) found.push({ id: `${key}/${index}`, url, stem: fileStem(post, index), from: { kind: 'video', author: post.author, number: index + 1 }, post });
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

interface FetchOptions {
  sound?: boolean;
  signal?: AbortSignal;
  onProgress?: (p: LoadProgress) => void;
  /** Everything has arrived and is being put into one file. */
  onJoin?: () => void;
}

/** Picture and sound from the visitor's YouTube tab, joined here into one file. */
async function fetchJoined({ video, audio, container }: Join, stem: string, { signal, onProgress, onJoin }: FetchOptions): Promise<File> {
  const parts = [video, audio].filter((part) => part !== null);
  const total = parts.reduce((sum, part) => sum + part.bytes, 0);
  let loaded = 0;
  const blobs: Blob[] = [];
  for (const part of parts) blobs.push(await fetchFromYouTube(part, { signal, onBytes: (n) => onProgress?.({ loaded: (loaded += n), total }) }));
  onJoin?.();
  const { runPlan } = await import('../convert/ffmpeg-engine');
  const { files } = await runPlan(buildJoinPlan(video?.ext ?? null, audio?.ext ?? null, container), blobs, { signal });
  const { ext, mime } = TARGETS[container];
  return new File([files[0]!.data as BlobPart], `${stem}.${ext}`, { type: mime });
}

/** The file at one of this site's signed media addresses, named by what its bytes are, or one joined from its tracks. */
export async function fetchMedia(url: string, stem: string, opts: FetchOptions = {}): Promise<File> {
  // A video fetched for its sound is named as sound, so it is not the same file.
  const key = opts.sound ? `sound:${url}` : url;
  const had = kept.get(key);
  if (had) return had;
  const join = readJoinAddress(url);
  if (join) {
    const file = await fetchJoined(join, stem, opts);
    if (file.size <= KEEP_BYTES) kept.set(key, file);
    return file;
  }
  const chunks = await download(url, { signal: opts.signal, onProgress: opts.onProgress, retryDelays: [800, 3000] });
  const { ext, mime } = mediaType(chunks[0] ?? new Uint8Array(), opts.sound ?? false);
  const file = new File(chunks as BlobPart[], `${stem}.${ext}`, { type: mime });
  if (file.size <= KEEP_BYTES) kept.set(key, file);
  return file;
}
