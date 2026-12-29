/** The planet on a page drawn by Rust (web-rs/): built as a widget (vite.islands.config.ts) and named by the bridge. */
import { mountPlanet } from './planet';

// The browser's own chrome takes the page's ground (web-rs/crates/ui/sheets/ground.css); the script in the head only knew
// the plain one. iOS has no such tag.
const bar = document.querySelector<HTMLMetaElement>('meta[name="theme-color"][data-rmh-theme]');
if (bar && document.documentElement.dataset.set)
  bar.content = getComputedStyle(document.documentElement).backgroundColor;

const root = document.querySelector<HTMLElement>('.globe-nav');
if (root) mountPlanet(root);
