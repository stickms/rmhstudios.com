import type { ReactNode } from 'react';
import { render } from 'takumi-js';
import { Renderer } from 'takumi-js/node';
import type { CardFont } from './fonts.server';

/**
 * The one way to draw a picture from a React tree. Every OG card, the Discord activity images and the PWA icons go
 * through here, never `import … from 'takumi-js'`.
 *
 * Takumi lays the tree out and paints it in native code, off the event loop. It took over from satori (React to SVG)
 * and resvg (SVG to PNG): the same cards in about a quarter of the time.
 */

/**
 * One renderer for the process. It keeps the parsed faces and the drawn glyphs, which every card shares. It does not
 * keep pictures: each is a member's avatar or an attachment, drawn once, and the finished PNG is cached by the caller.
 */
const renderer = new Renderer({ cache: { maxBytes: 32 * 1024 * 1024, images: 'none' } });

/** The cards are written for border-box, as the site's own CSS is. An element's own `boxSizing` still wins. */
const BORDER_BOX = '* { box-sizing: border-box }';

/**
 * Emoji are drawn as pictures (`./fallback-glyphs.server`). Imported at the first one, so a render that is all Latin
 * (the PWA icons, most cards) never loads the cache module. A script no face covers draws as empty boxes.
 */
async function emojiPictures(missing: { type: 'emoji' | 'text'; grapheme: string }[]) {
  const emoji = missing.filter((m) => m.type === 'emoji');
  if (emoji.length === 0) return [];
  const { emojiDataUri } = await import('./fallback-glyphs.server');
  const pictures = await Promise.all(
    emoji.map(async ({ grapheme }) => ({ type: 'image' as const, grapheme, src: await emojiDataUri(grapheme) })),
  );
  return pictures.filter((p) => p.src !== '');
}

/**
 * A card carries its pictures as `data:` URIs (`./media.server` fetched them, with its own limits). Takumi would fetch
 * any other address it finds in the tree, so it is told to leave those out.
 */
const NO_NETWORK = { allowUrl: () => false, throwOnError: false };

export interface CardOptions {
  width: number;
  height: number;
  fonts: CardFont[];
  /** Pixels drawn per layout pixel: 2 draws a 480×240 card as 960×480. */
  scale?: number;
}

/** Draws `node` as a PNG. */
export async function renderCard(node: ReactNode, { width, height, fonts, scale = 1 }: CardOptions): Promise<Buffer> {
  const png = await render(node, {
    renderer,
    width: width * scale,
    height: height * scale,
    devicePixelRatio: scale,
    fonts,
    css: BORDER_BOX,
    images: NO_NETWORK,
    loadFallbacks: emojiPictures,
  });
  return Buffer.isBuffer(png) ? png : Buffer.from(png);
}
