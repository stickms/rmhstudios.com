import { useEffect, type ComponentProps } from 'react';
import { useIdleReady } from '@/hooks/useIdleReady';
import { preloadable } from '@/components/ui/preloadable';
import type { ComposeModal } from './ComposeModal';

/**
 * The composer dialog, shared by every place that opens it (the margin's and the phone's "Write a post", the command
 * palette, the `n` shortcut, quote-repost, a vibe's Post button).
 *
 * The dialog is UI, not content: once someone presses "Write a post" it should be on screen in the same frame, with no
 * placeholder and no wait. Its code is still too heavy for the critical path (mentions, the AI draft, the GIF and emoji
 * pickers), so it loads in its own chunk, and the openers warm that chunk before the press: when the browser goes idle
 * for a signed-in viewer (`useWarmComposeModal`), and again on intent (pointer over, focus, touch start). Once warm it
 * renders without suspending (`preloadable`), so the press opens it at once.
 */
export const LazyComposeModal = preloadable<ComponentProps<typeof ComposeModal>>(() => import('./ComposeModal').then((m) => ({ default: m.ComposeModal })));

export const preloadComposeModal = LazyComposeModal.preload;

/** Spread on an opener: warms the chunk when the pointer, focus or a finger arrives. */
export const composeIntentProps = {
  onPointerEnter: () => void preloadComposeModal(),
  onFocus: () => void preloadComposeModal(),
  onTouchStart: () => void preloadComposeModal(),
} as const;

/** Warms the chunk once the browser is idle after first paint, for a viewer who can open the composer. */
export function useWarmComposeModal(enabled: boolean): void {
  const idle = useIdleReady();
  useEffect(() => {
    // Not on a connection the reader asked us to spare: intent still warms it there.
    const saveData = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection?.saveData;
    if (enabled && idle && !saveData) void preloadComposeModal();
  }, [enabled, idle]);
}
