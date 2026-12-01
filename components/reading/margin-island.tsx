/**
 * The desktop margin's two lists ("Trending", "Who to follow") on a page served without the app.
 *
 * In the app the margin (components/shell/MarginColumn.tsx) mounts `MarginLists` once the viewport is 1280px or wider, and
 * the lists fetch the Explore data when the browser is idle and fade in. A static article has no app to do that, so the
 * reading island does the same here: below 1280px it does nothing, at 1280px or wider it waits until the browser is idle,
 * puts a mount point after the margin's search field (where the app puts the lists) and renders `MarginLists` into its own
 * root. It is a plain client render, not a hydration: the server never draws these lists, in either variant.
 *
 * `MarginLists` is its own chunk, fetched only when the margin is displayed, so a phone downloads none of it. Its links
 * are real anchors (components/island/router-shim.tsx). If anything is missing (no margin on the page, the chunk fails to
 * load), the margin stays as the server drew it, without the lists.
 */
import { createRoot } from 'react-dom/client';
import { ReadingIslandProviders } from './ReadingIslandProviders';

/** The viewport width the margin is displayed from (components/shell/site-shell.css, MarginColumn). */
const MARGIN_QUERY = '(min-width: 1280px)';

const whenIdle = (run: () => void) =>
  typeof requestIdleCallback === 'function' ? requestIdleCallback(run, { timeout: 2000 }) : setTimeout(run, 200);

export function mountMarginLists(doc: Document = document): void {
  const margin = doc.querySelector('aside.site-margin');
  const after = margin?.querySelector('form.site-margin__search');
  if (!margin || !after) return;
  const query = window.matchMedia(MARGIN_QUERY);
  let started = false;

  const start = () => {
    if (started || !query.matches) return;
    started = true;
    query.removeEventListener('change', start);
    whenIdle(() => {
      void import('@/components/shell/MarginLists').then(({ default: MarginLists }) => {
        const host = doc.createElement('div');
        // The lists are the margin's own children (`site-margin__group`): the wrapper must not become a box.
        host.style.display = 'contents';
        host.setAttribute('data-rmh-margin-lists', '');
        after.after(host);
        createRoot(host).render(
          <ReadingIslandProviders monitor={false}>
            <MarginLists />
          </ReadingIslandProviders>,
        );
      });
    });
  };

  if (query.matches) start();
  else query.addEventListener('change', start);
}
