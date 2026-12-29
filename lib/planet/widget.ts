/** The planet on a page drawn by Rust (web-rs/): built as a widget (vite.islands.config.ts) and named by the bridge. */
import { mountPlanet } from './planet';

const root = document.querySelector<HTMLElement>('.globe-nav');
if (root) mountPlanet(root);
