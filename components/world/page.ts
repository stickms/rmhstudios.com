/**
 * The page as the world reads it (docs/world.md): blocks in the page's own pixels, read from the DOM by `collect.ts`
 * and laid on the bent sheet by `engine.ts`. `y` grows down the page, as in the DOM. A page that loads more as it is
 * read grows its world with `World.extend` (the blocks `collectPage` finds with the same `seen` set, and the new length).
 */
export type BlockKind = 'heading' | 'media' | 'text' | 'link';

export interface WorldBlock {
  /** Its place among the page's blocks; a later collect counts from 0, so blocks for `extend` continue the page's. */
  id: number;
  kind: BlockKind;
  /** The block's rectangle on the page, from the column's start edge and the page's top. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** A post's author's name (its `title`), handle and time, and its text; anything else's heading line and the rest. */
  title: string;
  meta?: string;
  body: string;
  /** How many lines the page sets a post's body on, so its tile keeps room for them (face.ts `fitFace`). */
  lines?: number;
  words: number;
  /** The block's own picture (a post's photo, a story's thumbnail), and its author's avatar when it has one. */
  image?: string;
  avatar?: string;
  href?: string;
  /** The post this block belongs to (its `data-feed-post` id), so a later collect can tell a row it already holds. */
  key?: string;
  /** A heading's font size in px, and whether it is the page's own title (h1), which lies flat. */
  fontSize?: number;
  level?: 1 | 2;
}

export interface WorldPage {
  /** The column's width, and its start edge's distance from the window's left. */
  width: number;
  left: number;
  /** The height of the part of the page the world covers; `extend` moves it on as the page grows. */
  length: number;
  title: string;
  /** The site's sections, in the index's order. */
  sections: string[];
  blocks: WorldBlock[];
  /** Where the middle of the window was on the page when the world opened: the camera starts there. */
  view?: number;
}
