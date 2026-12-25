import { useEffect, useRef, useSyncExternalStore } from 'react';
import type { SocialPost } from '@/lib/toolbox/social/post';
import type { JoinPart } from '@/lib/toolbox/social/streams';
import { YouTubeError, playerRequest, readPlayer } from '@/lib/toolbox/social/youtube';
import { connectTab, fetchTrack, readTabHash, type YouTubeTab } from '@/lib/toolbox/social/youtube-tab';

/** The YouTube tab that opened this page. A page has one opener, so it has one of these. */
let tab: YouTubeTab | null = null;

export async function lookUpYouTube(id: string): Promise<SocialPost> {
  if (!tab) throw new YouTubeError('tab');
  const { url, body } = playerRequest(id, tab.visitor);
  const reply = await tab.fetch(url, body);
  let answer: unknown;
  try {
    answer = JSON.parse(new TextDecoder().decode(reply.data));
  } catch {
    // A page in place of an answer: YouTube is checking for robots.
    throw new YouTubeError('refused');
  }
  return readPlayer(answer, id);
}

export async function fetchFromYouTube(part: JoinPart, opts: { signal?: AbortSignal; onBytes?: (n: number) => void }): Promise<Blob> {
  if (!tab) throw new YouTubeError('tab');
  return fetchTrack(tab, part, opts);
}

const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
function setTab(next: YouTubeTab | null): void {
  tab = next;
  for (const listener of listeners) listener();
}

/** Connect to the tab the bookmark was pressed in. One pressed again on the same page keeps what is on its way. */
async function connect(origin: string): Promise<void> {
  const opener = window.opener as Window | null;
  if (!opener) return;
  const next: YouTubeTab | null = await connectTab(opener, origin, () => {
    if (tab === next) setTab(null);
  });
  if (next && tab?.page === next.page && tab.origin === next.origin) return next.close();
  tab?.close();
  setTab(next);
}

/**
 * Connects to the YouTube tab whenever its bookmark opens this page, or comes back to it with another video. `onVideo`
 * is told the video once the tab has answered or has been given up on. The connection outlives the tool, so leaving it
 * for another page of the site and coming back needs no second press.
 */
export function useYouTubeTab(onVideo: (id: string) => void): boolean {
  const told = useRef(onVideo);
  told.current = onVideo;
  useEffect(() => {
    const arrive = async () => {
      const from = readTabHash(location.hash);
      if (!from) return;
      // Back to the plain address, so a reload or a shared link does not wait for a tab that is not there.
      history.replaceState(history.state, '', location.pathname + location.search);
      await connect(from.origin);
      told.current(from.id);
    };
    void arrive();
    const onHash = () => void arrive();
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);
  return useSyncExternalStore(
    subscribe,
    () => tab !== null,
    () => false,
  );
}
