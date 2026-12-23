import { useCallback, useEffect, useRef, useState } from 'react';
import { api, errorField } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { linkKey, type SocialLink } from '@/lib/toolbox/social/links';
import type { SocialFailure, SocialPost } from '@/lib/toolbox/social/post';
import { socialPostApi } from '@/lib/toolbox/social/social.contract';

export type LookupFailure = SocialFailure | 'busy' | 'connection';

/** A pasted link and what became of it. `picked` and `quality` are per item of the post, in its order. */
export interface PostEntry {
  key: string;
  link: SocialLink;
  status: 'loading' | 'ready' | 'failed';
  post?: SocialPost;
  picked: boolean[];
  /** Which of an item's sources to take. */
  quality: number[];
  reason?: LookupFailure;
}

/** Posts looked up at once: a long list is polite to the platforms and stays inside the rate limit. */
const AT_ONCE = 3;

function failureOf(err: unknown): LookupFailure {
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
      void api(socialPostApi, { body: { url: link.url }, timeoutMs: 30_000 })
        .then(
          (post) => {
            // A share link can turn out to be a post that is already listed.
            const twin = ref.current.some((e) => e.key !== key && e.post?.platform === post.platform && e.post.id === post.id);
            if (twin) commit(ref.current.filter((e) => e.key !== key));
            else patch(key, { status: 'ready', post, picked: post.items.map((i) => i.sources.length > 0), quality: post.items.map(() => 0) });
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
      commit([...ref.current, ...fresh.map((link): PostEntry => ({ key: linkKey(link), link, status: 'loading', picked: [], quality: [] }))]);
      pump();
    },
    [commit, pump],
  );
  const retry = useCallback(
    (key: string) => {
      patch(key, { status: 'loading', reason: undefined, post: undefined, picked: [], quality: [] });
      pump();
    },
    [patch, pump],
  );
  const remove = useCallback((key: string) => commit(ref.current.filter((e) => e.key !== key)), [commit]);
  const clear = useCallback(() => commit([]), [commit]);

  return { entries, add, retry, remove, clear, patch };
}

export type SocialPosts = ReturnType<typeof useSocialPosts>;
