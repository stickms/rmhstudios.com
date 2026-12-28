/**
 * The look of the book being read: the saved choices, and the colours they give the reader around the pages.
 */
import { useCallback, useEffect, useRef, useState, type CSSProperties } from 'react';
import type { Texture } from 'three';
import { colorSchemeForBackground, contrastRatio } from '@/lib/appearance/contrast';
import { fontEntry } from '@/lib/appearance/fonts';
import {
  averageColor,
  blurredBackdrop,
  inkPixels,
  pagePixels,
  type PictureBox,
  type Pixels,
} from '@/lib/library/page-ambience';
import {
  groundTokens,
  lookColors,
  normalizeLook,
  readLook,
  writeLook,
  type BookKind,
  type PaperColors,
  type ReaderLook,
} from '@/lib/library/reader-look';

export function useReaderLook(kind: BookKind) {
  const [look, setLook] = useState(() => readLook(kind));
  const latest = useRef(look);
  const change = useCallback(
    (patch: Partial<ReaderLook>) => {
      latest.current = normalizeLook({ ...latest.current, ...patch }, kind);
      setLook(latest.current);
      writeLook(kind, latest.current);
    },
    [kind],
  );
  return { look, change };
}

/** The site's tokens, for everything drawn on `ground`. */
function onGround(ground: string, ink?: string): CSSProperties {
  return {
    ...groundTokens(ground, ink && contrastRatio(ink, ground) >= 7 ? ink : undefined),
    colorScheme: colorSchemeForBackground(ground),
  };
}

const small = new WeakMap<Texture, Pixels | null>();

function pixelsOf(page: Texture, ink: PaperColors | undefined): Pixels | null {
  let own = small.get(page);
  if (own === undefined) {
    own = pagePixels(page.image as ImageBitmap);
    small.set(page, own);
  }
  if (!own || !ink) return own;
  const inked = { ...own, data: own.data.slice() };
  inkPixels(inked, ink, (page.userData.pictures ?? []) as PictureBox[]);
  return inked;
}

/**
 * What surrounds the book. `left` and `right` are the pages on show as the store holds them, and `ink` the colours the
 * stage shows them in, when it does. While the next pages are being drawn the last surroundings stay.
 */
export function useAround(
  look: ReaderLook,
  left: Texture | undefined,
  right: Texture | undefined,
  ink: PaperColors | undefined,
): { style: CSSProperties | undefined; backdrop: Pixels | null } {
  const { page, text } = lookColors(look);
  const { around, aroundColor } = look;
  const fromPages = around === 'average' || around === 'blur';
  const inkPage = ink?.page;
  const inkText = ink?.text;
  const [seen, setSeen] = useState<{ color: string; backdrop: Pixels } | null>(null);
  useEffect(() => {
    if (!fromPages) return;
    const inked = inkPage && inkText ? { page: inkPage, text: inkText } : undefined;
    const pages = [left, right].flatMap((tex) => (tex && pixelsOf(tex, inked)) || []);
    const color = averageColor(pages);
    if (color) setSeen({ color, backdrop: blurredBackdrop(pages, color) });
  }, [fromPages, left, right, inkPage, inkText]);

  if (around === 'site') return { style: undefined, backdrop: null };
  if (around === 'custom') return { style: onGround(aroundColor), backdrop: null };
  if (around === 'page' || !seen) return { style: onGround(page, text), backdrop: null };
  return { style: onGround(seen.color), backdrop: around === 'blur' ? seen.backdrop : null };
}

/** The look as the text view takes it (`components/reading/reading.css`). Nothing, for a book left as it is. */
export function textViewStyle(look: ReaderLook): CSSProperties {
  const { page, text } = lookColors(look);
  const font = look.font === 'book' ? undefined : fontEntry(look.font);
  const generic = font?.kind === 'serif' ? 'serif' : 'sans-serif';
  const type: Record<`--rf-text-${string}`, string | number> = { '--rf-text-size': look.size };
  if (font) type['--rf-text-font'] = `'${font.family}', ${generic}`;
  if (look.line) type['--rf-text-line'] = look.line;
  return { ...(look.theme === 'original' ? {} : onGround(page, text)), ...type };
}
