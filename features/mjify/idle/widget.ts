/**
 * The idle takeover on a page drawn by Rust (web-rs/): the same watch, built as a widget (vite.islands.config.ts) and
 * named by the bridge. Every such page is in the site's shell.
 */
import { stripUrlLocale } from '@/lib/i18n/url-locale';
import { idleRouteAllowed } from './routes';
import { watchIdle } from './watch';

const watch = () => (idleRouteAllowed(stripUrlLocale(window.location.pathname), true) ? watchIdle() : undefined);
let watching = watch();
// A page that takes this one's place in the same document (web-rs/crates/client/pages.js).
document.addEventListener('rmh:leave', () => watching?.interrupt());
document.addEventListener('rmh:page', () => {
  watching?.stop();
  watching = watch();
});
