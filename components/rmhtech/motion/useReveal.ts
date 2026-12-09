import { useEffect } from 'react';
import type { RefObject } from 'react';
import { useStill } from './prefers';

/**
 * First sight for `[data-rise]` children of a page, once: the page's CSS plots them in (home.css clips each open from the
 * inline start, models.css draws its traces). Elements already on screen at mount are
 * shown at once (no flash), the rest are armed and released by an IntersectionObserver. Nothing is armed when stillness
 * is wanted (reduced motion or the Globe motion setting), so the still path is the complete page.
 */
export function useReveal(root: RefObject<HTMLElement | null>) {
  const still = useStill();
  useEffect(() => {
    const el = root.current;
    if (!el || still || typeof IntersectionObserver === 'undefined') return;
    const items = Array.from(el.querySelectorAll<HTMLElement>('[data-rise]'));
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          e.target.classList.add('is-in');
          io.unobserve(e.target);
        }
      },
      { rootMargin: '0px 0px -8% 0px' },
    );
    for (const item of items) {
      if (item.getBoundingClientRect().top < window.innerHeight) item.classList.add('is-in');
      else {
        item.classList.add('is-armed');
        io.observe(item);
      }
    }
    return () => {
      io.disconnect();
      for (const item of items) item.classList.remove('is-armed');
    };
  }, [root, still]);
}
