import { useCallback, useEffect, useRef, useState } from 'react';
import { api, errorField } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { NEW_OPTIONS, groupOf, type ItemGroup, type ItemOptions } from '@/lib/toolbox/social/item-options';
import { linkKey, type SocialLink } from '@/lib/toolbox/social/links';
import { SocialError, parseInstagramEmbed, withAddresses, type SocialFailure, type SocialPost } from '@/lib/toolbox/social/post';
import { socialFilesApi, socialPostApi } from '@/lib/toolbox/social/social.contract';
import type { StreamChange } from '@/lib/toolbox/social/streams';
import { YouTubeError, pickStreams, type YouTubeFailure } from '@/lib/toolbox/social/youtube';
import { lookUpYouTube } from './youtube-connection';

export type LookupFailure = SocialFailure | YouTubeFailure | 'busy' | 'connection';

/** A pasted link and what became of it. `picked` and `quality` are per item of the post, in its order. */
export interface PostEntry {
  key: string;
  link: SocialLink;
  status: 'loading' | 'ready' | 'failed';
  post?: SocialPost;
  picked: boolean[];
  /** Which of an item's sources to take. */
  quality: number[];
  /** How the post's items are saved while they share their options: one set for each kind of item. */
  shared: Record<ItemGroup, ItemOptions>;
  /** Each item's own options, used when `each` is on, and always for a post of one item. */
  own: ItemOptions[];
  each: boolean;
  reason?: LookupFailure;
}

const EMPTY = { picked: [], quality: [], shared: { image: NEW_OPTIONS, video: NEW_OPTIONS, audio: NEW_OPTIONS }, own: [], each: false };

const ready = (post: SocialPost): Partial<PostEntry> => ({
  status: 'ready',
  post,
  picked: post.items.map((i) => i.sources.length > 0),
  quality: post.items.map(() => 0),
  own: post.items.map(() => NEW_OPTIONS),
  reason: undefined,
});

/** Whether an item is saved by its own options rather than the post's shared ones. */
export const savesAlone = (entry: PostEntry) => entry.each || entry.post?.items.length === 1;

export function optionsAt(entry: PostEntry, index: number): ItemOptions {
  const item = entry.post?.items[index];
  if (!item) return NEW_OPTIONS;
  return (savesAlone(entry) ? entry.own[index] : entry.shared[groupOf(item)]) ?? NEW_OPTIONS;
}

/** Posts looked up at once: a long list is polite to the platforms and stays inside the rate limit. */
const AT_ONCE = 3;

function failureOf(err: unknown): LookupFailure {
  if (err instanceof YouTubeError) return err.reason;
  if (!(err instanceof HttpError)) return 'connection';
  if (err.status === 429) return 'busy';
  return errorField<SocialFailure>(err, 'reason') ?? 'refused';
}

/** The posts on the page: links in, each looked up in turn, with what is picked from each. */
export function useSocialPosts() {
  const [entries, setEntries] = useState<PostEntry[]>([]);
  const ref = useRef(entries);
  const active = useRef(0);
  const alive = useRef(true);

  const commit = useCallback((next: PostEntry[]) => {
    ref.current = next;
    setEntries(next);
  }, []);
  const patch = useCallback(
    (key: string, change: Partial<PostEntry>) => commit(ref.current.map((e) => (e.key === key ? { ...e, ...change } : e))),
    [commit],
  );

  const started = useRef(new Set<string>());
  const pump = useCallback(() => {
    while (active.current < AT_ONCE) {
      const next = ref.current.find((e) => e.status === 'loading' && !started.current.has(e.key));
      if (!next) return;
      const { key, link } = next;
      started.current.add(key);
      active.current++;
      const post = link.platform === 'youtube' ? lookUpYouTube(link.id) : api(socialPostApi, { body: { url: link.url }, timeoutMs: 30_000 });
      void post
        .then(
          (post) => {
            // A share link can turn out to be a post that is already listed.
            const twin = ref.current.some((e) => e.key !== key && e.post?.platform === post.platform && e.post.id === post.id);
            if (twin) commit(ref.current.filter((e) => e.key !== key));
            else patch(key, ready(post));
          },
          (err: unknown) => patch(key, { status: 'failed', reason: failureOf(err) }),
        )
        .finally(() => {
          started.current.delete(key);
          active.current--;
          if (alive.current) pump();
        });
    }
  }, [commit, patch]);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const add = useCallback(
    (links: readonly SocialLink[]) => {
      const known = new Set(ref.current.map((e) => e.key));
      const fresh = links.filter((l) => !known.has(linkKey(l)));
      if (fresh.length === 0) return;
      commit([...ref.current, ...fresh.map((link): PostEntry => ({ key: linkKey(link), link, status: 'loading', ...EMPTY }))]);
      pump();
    },
    [commit, pump],
  );
  const retry = useCallback(
    (key: string) => {
      patch(key, { status: 'loading', reason: undefined, post: undefined, ...EMPTY });
      pump();
    },
    [patch, pump],
  );
  /** Look up the videos that were waiting for a YouTube tab. */
  const retryUnlinked = useCallback(() => {
    for (const { key, reason } of ref.current) if (reason === 'tab') retry(key);
  }, [retry]);
  /**
   * A post from the source of its embed page, which the visitor opened themselves. The page is read here and only its
   * files' addresses are sent, to be signed.
   */
  const addPage = useCallback(
    async (html: string, link: SocialLink) => {
      const key = linkKey(link);
      if (ref.current.some((e) => e.key === key)) patch(key, { status: 'loading', reason: undefined, post: undefined, ...EMPTY });
      else commit([...ref.current, { key, link, status: 'loading', ...EMPTY }]);
      // Nothing else is to look it up.
      started.current.add(key);
      try {
        const { cookie: _, ...post } = parseInstagramEmbed(html, link.id);
        const urls = new Set<string>();
        withAddresses(post, (url) => (urls.add(url), url));
        const found = [...urls];
        const signed = (await api(socialFilesApi, { body: { urls: found } })).urls;
        const at = new Map(found.map((url, i) => [url, signed[i]!]));
        patch(key, ready(withAddresses(post, (url) => at.get(url)!)));
      } catch (err) {
        patch(key, { status: 'failed', reason: err instanceof SocialError ? err.reason : failureOf(err) });
      } finally {
        started.current.delete(key);
      }
    },
    [commit, patch],
  );
  /** Change the options an item is saved by: its own, or the ones its post shares. */
  const setOptions = useCallback(
    (key: string, at: number | ItemGroup, options: ItemOptions) => {
      const entry = ref.current.find((e) => e.key === key);
      if (!entry) return;
      patch(key, typeof at === 'number' ? { own: entry.own.map((o, i) => (i === at ? options : o)) } : { shared: { ...entry.shared, [at]: options } });
    },
    [patch],
  );
  /** Take other tracks of a video, or join them into another container. */
  const setStreams = useCallback(
    (key: string, index: number, change: StreamChange) => {
      const entry = ref.current.find((e) => e.key === key);
      const before = entry?.post?.items[index];
      if (!entry?.post || !before) return;
      const after = pickStreams(before, change);
      patch(key, {
        post: { ...entry.post, items: entry.post.items.map((item, i) => (i === index ? after : item)) },
        // A video's formats and crop mean nothing to its sound alone, and the other way round. The clip still does.
        ...(groupOf(before) === groupOf(after) ? {} : { own: entry.own.map((o, i) => (i === index ? { ...NEW_OPTIONS, trim: o.trim } : o)) }),
      });
    },
    [patch],
  );
  /** Give each item its own options, starting from the shared ones, or go back to sharing them. */
  const setEach = useCallback(
    (key: string, each: boolean) => {
      const entry = ref.current.find((e) => e.key === key);
      if (!entry?.post) return;
      const { items } = entry.post;
      patch(key, each ? { each, own: entry.own.map((o, i) => ({ ...entry.shared[groupOf(items[i]!)], trim: o.trim, fastCut: o.fastCut, crop: o.crop })) } : { each });
    },
    [patch],
  );
  const remove = useCallback((key: string) => commit(ref.current.filter((e) => e.key !== key)), [commit]);
  const clear = useCallback(() => commit([]), [commit]);

  return { entries, add, addPage, setOptions, setStreams, setEach, retry, retryUnlinked, remove, clear, patch };
}

export type SocialPosts = ReturnType<typeof useSocialPosts>;
