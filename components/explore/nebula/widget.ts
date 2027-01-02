/**
 * The nebula on the Explore that Rust draws (web-rs/crates/pages/people/src/explore_map.rs): the server draws the stage and
 * its links as `ExploreNebula` does, with the model beside them as data, and this starts the same painter behind them.
 * Built as a widget of the island build (vite.islands.config.ts) and asked for by the page when the browser is idle;
 * never under Still motion, which keeps the CSS sky. The host paints nothing while the stage is out of sight or the tab
 * is hidden (./host.ts).
 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { liftDusk } from '@/lib/orbit-dusk';
import { NebulaHost } from './host';
import { takeFog, takeRender } from './warm';

const go = (to: string) => {
  const { __rmhGo } = window as Window & { __rmhGo?: (to: string) => void };
  if (__rmhGo) __rmhGo(to);
  else location.assign(to);
};

function mount(stage: HTMLElement): void {
  const canvas = stage.querySelector('canvas');
  const data = stage.querySelector('script[type="application/json"]')?.textContent;
  if (!canvas || !data) return;
  const host = new NebulaHost(canvas, stage, JSON.parse(data) as ExploreIndexModel, takeRender(), takeFog);
  host.open();
  // Leaving from the stage closes it into the black hole first, as React's page does.
  const stop = new AbortController();
  document.addEventListener('click', press, { signal: stop.signal });
  function press(event: MouseEvent): void {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
    const link = (event.target as Element).closest<HTMLAnchorElement>('a[href]');
    if (!link || !stage.isConnected || link.origin !== location.origin || link.target) return;
    if (link.pathname === location.pathname) return;
    event.preventDefault();
    // Flooded, it is no page to go back to.
    stage.setAttribute('data-no-keep', '');
    void host.collapse(link.pathname).then(() => go(link.href));
  }
  // Another page took this one's place in the same document and the back button will not bring this one back as it was
  // (web-rs/crates/client/pages.js). One that may come back is out of sight, and paints nothing.
  const gone = (event: Event) => {
    if (!(event as CustomEvent<Node[]>).detail.some((node) => node.contains(stage))) return;
    stop.abort();
    host.destroy();
    liftDusk();
  };
  document.addEventListener('rmh:gone', gone, { signal: stop.signal });
  // Back from the next page to this one, kept alive by the browser: nothing is left flooded.
  window.addEventListener('pageshow', (event) => {
    if (event.persisted && stage.isConnected) location.reload();
  });
}

const mounted = new WeakSet<HTMLElement>();
function start(): void {
  const stage = document.querySelector<HTMLElement>('[data-xn]');
  if (!stage || mounted.has(stage)) return;
  mounted.add(stage);
  mount(stage);
}
start();
// Explore again in the same document, whose browser runs this file only once. When it is idle, as the first time.
document.addEventListener('rmh:page', () => {
  if (document.documentElement.dataset.jellyMotion === 'still') return;
  if ('requestIdleCallback' in window) requestIdleCallback(start, { timeout: 2000 });
  else setTimeout(start, 200);
});
