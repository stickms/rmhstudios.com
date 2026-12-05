/**
 * The page as the world reads it (docs/world.md): blocks in the page's own pixels, read from the DOM by `collect.ts`
 * and laid on the road by `engine.ts`. `y` grows down the page, as in the DOM; the camera travels toward larger `y`.
 */
export type BlockKind = 'heading' | 'media' | 'text' | 'link';

export interface WorldBlock {
  id: number;
  kind: BlockKind;
  /** The block's rectangle on the page, from the column's start edge and the page's top. */
  x: number;
  y: number;
  w: number;
  h: number;
  title: string;
  body: string;
  words: number;
  image?: string;
  href?: string;
}

export interface WorldPage {
  /** The column's width: the road's. */
  width: number;
  /** The height of the part of the page the road covers. */
  length: number;
  title: string;
  /** The site's sections, in the index's order. */
  sections: string[];
  blocks: WorldBlock[];
  /** Where the middle of the window was on the page when the world opened: the camera starts there. */
  view?: number;
}
