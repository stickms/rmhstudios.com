import { describe, expect, it, vi } from 'vitest';
import { keepPageNumbers } from '../epub-raster';

/** What `parse` is handed: the root of a section's document. */
const section = (bodyText: string) =>
  ({ ownerDocument: { querySelector: () => ({ textContent: bodyText }) } }) as unknown as Element;

describe('page numbers of an EPUB', () => {
  // A saved place, a bookmark and a note are all "page 40": giving the cover a page would move every one of them.
  it('gives a section with no text no page, and leaves the others alone', () => {
    const parse = vi.fn(() => ['epubcfi(/6/2!/4,/1:0,/1:9)']);
    const locations = { parse };
    keepPageNumbers(locations);
    const { parse: kept } = locations as { parse: (contents: Element, base: string, chars?: number) => string[] };
    expect(kept(section('\n  \n'), '/6/2', 1200)).toEqual([]);
    expect(parse).not.toHaveBeenCalled();

    const text = section('Chapter I');
    expect(kept(text, '/6/4', 1200)).toEqual(['epubcfi(/6/2!/4,/1:0,/1:9)']);
    expect(parse).toHaveBeenCalledWith(text, '/6/4', 1200);
  });
});
