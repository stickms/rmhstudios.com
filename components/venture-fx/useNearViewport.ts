import { useEffect, useState } from 'react';
import type { RefObject } from 'react';

/**
 * True once `ref`'s element has come within `rootMargin` of the viewport, and it stays true (use it to start a lazy
 * import). With `{ live: true }` it tracks the element in and out instead. False on the server and on the first
 * client render. Without IntersectionObserver it turns true at once.
 */
export function useNearViewport(
  ref: RefObject<Element | null>,
  { rootMargin = '300px 0px', live = false }: { rootMargin?: string; live?: boolean } = {},
): boolean {
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (typeof IntersectionObserver === 'undefined') {
      setNear(true);
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        const entry = entries[entries.length - 1];
        if (!entry) return;
        if (entry.isIntersecting) {
          setNear(true);
          if (!live) io.disconnect();
        } else if (live) {
          setNear(false);
        }
      },
      { rootMargin },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [ref, rootMargin, live]);
  return near;
}
