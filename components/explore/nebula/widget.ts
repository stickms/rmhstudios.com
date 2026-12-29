/**
 * The nebula on the Explore that Rust draws (web-rs/crates/ui/src/pages/explore_map.rs): the server draws the stage and
 * its links as `ExploreNebula` does, with the model beside them as data, and this starts the same painter behind them.
 * Built as a widget of the island build (vite.islands.config.ts) and asked for by the page when the browser is idle;
 * never under Still motion, which keeps the CSS sky. The host paints nothing while the stage is out of sight or the tab
 * is hidden (./host.ts).
 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { NebulaHost } from './host';
import { takeFog, takeRender } from './warm';

function mount(stage: HTMLElement): void {
  const canvas = stage.querySelector('canvas');
  const data = stage.querySelector('script[type="application/json"]')?.textContent;
  if (!canvas || !data) return;
  const host = new NebulaHost(canvas, stage, JSON.parse(data) as ExploreIndexModel, takeRender(), takeFog);
  host.open();
  // Leaving from the stage closes it into the black hole first, as React's page does.
  document.addEventListener('click', (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
    const link = (event.target as Element).closest<HTMLAnchorElement>('a[href]');
    if (!link || !stage.isConnected || link.origin !== location.origin || link.target) return;
    if (link.pathname === location.pathname) return;
    event.preventDefault();
    void host.collapse(link.pathname).then(() => location.assign(link.href));
  });
  // Back from the next page to this one, kept alive by the browser: nothing is left flooded.
  window.addEventListener('pageshow', (event) => {
    if (event.persisted) location.reload();
  });
}

const stage = document.querySelector<HTMLElement>('[data-xn]');
if (stage) mount(stage);
