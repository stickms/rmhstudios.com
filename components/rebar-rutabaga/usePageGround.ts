import { useLayoutEffect } from 'react';

/**
 * Paint the document behind a page in the page's own ground, so an overscroll bounce or a short page shows the page's
 * colour and not the old velvet. `!important` because the old stylesheet and the site's theme script both write it.
 */
export function usePageGround(bg: string): void {
  useLayoutEffect(() => {
    const el = document.documentElement;
    const prev = el.style.getPropertyValue('background-color');
    const prevPriority = el.style.getPropertyPriority('background-color');
    el.style.setProperty('background-color', bg, 'important');
    document.body.style.setProperty('background-color', bg, 'important');
    return () => {
      if (prev) el.style.setProperty('background-color', prev, prevPriority);
      else el.style.removeProperty('background-color');
      document.body.style.removeProperty('background-color');
    };
  }, [bg]);
}
