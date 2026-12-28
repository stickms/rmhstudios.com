import { describe, expect, it } from 'vitest';
import { EpubPages, percentOfLoc, type EpubLayout } from '../epub-pages';

/**
 * A cover plate (no text), a chapter of 4 screens, a run of two plates, a chapter of 3 whose last screen is a few
 * lines. About three places start on each full screen, none on the plates or the short tail.
 */
const LAYOUT: EpubLayout = {
  sections: [
    { index: 0, screens: 1 },
    { index: 1, screens: 4 },
    { index: 3, screens: 2 },
    { index: 4, screens: 3 },
  ],
  starts: [2, 2, 2, 3, 3, 3, 4, 4, 5, 8, 8, 8, 9, 9],
  contents: [2, 8],
};
const pages = new EpubPages(LAYOUT);
const screens = Array.from({ length: pages.numPages }, (_, i) => i + 1);

describe('the pages of an EPUB', () => {
  it('has one page per screen, so no two pages show the same text and none is missed', () => {
    expect(pages.numPages).toBe(10);
    const seen = screens.map((n) => {
      const { index, at } = pages.sectionOf(n);
      return `${index}:${at}`;
    });
    expect(seen).toEqual(['0:0', '1:0', '1:1', '1:2', '1:3', '3:0', '3:1', '4:0', '4:1', '4:2']);
  });

  it('saves every page so that it opens again on that page', () => {
    for (const n of screens) {
      const { page, loc } = pages.placeOf(n);
      expect(pages.screenOf(page, loc), `page ${n}`).toBe(n);
    }
  });

  // What readers saved before 2026-12-28 is a place number and nothing else.
  it('opens an old saved place on the screen its text is on', () => {
    expect(LAYOUT.starts.map((_, i) => pages.screenOf(i + 1))).toEqual(LAYOUT.starts);
    expect(pages.screenOf(999)).toBe(9);
  });

  it('saves a number an older version of the reader opens on the same text, or just before it', () => {
    for (const n of screens) {
      const opens = pages.screenOf(pages.placeOf(n).page);
      if (LAYOUT.starts.includes(n)) expect(opens, `page ${n}`).toBe(n);
    }
    expect(pages.screenOf(pages.placeOf(10).page)).toBe(9);
    expect(pages.screenOf(pages.placeOf(7).page)).toBe(5);
  });

  it('believes the number when an older version moved it and left the exact place behind', () => {
    const { loc } = pages.placeOf(3);
    expect(pages.screenOf(13, loc)).toBe(9);
  });

  it('finds the same part of the chapter on a device that sets the text larger', () => {
    const larger = new EpubPages({
      sections: LAYOUT.sections.map((s) => ({ ...s, screens: s.index === 4 ? 6 : s.screens })),
      starts: [2, 2, 2, 3, 3, 3, 4, 4, 5, 8, 9, 10, 11, 12],
      contents: [2, 8],
    });
    const { page, loc } = pages.placeOf(8);
    expect(larger.screenOf(page, loc)).toBe(9); // the middle of the first third of six screens
    const tail = pages.placeOf(10);
    expect(larger.screenOf(tail.page, tail.loc)).toBe(13);
  });

  it('knows where a section starts, and the next one when it has no page', () => {
    expect(pages.screenOfSection(1)).toBe(2);
    expect(pages.screenOfSection(2)).toBe(6);
    expect(pages.screenOfSection(9)).toBe(10);
  });

  it('says how far through the book a place is', () => {
    expect(percentOfLoc(pages.placeOf(5).loc)).toBe(50);
    expect(percentOfLoc(pages.placeOf(10).loc)).toBe(100);
    for (const other of [null, undefined, '', 'c4:7']) expect(percentOfLoc(other)).toBeNull();
  });

  it('gives a book with no text at all its plates', () => {
    const plates = new EpubPages({ sections: [{ index: 0, screens: 3 }], starts: [], contents: [] });
    expect(plates.numPages).toBe(3);
    for (const n of [1, 2, 3]) {
      const { page, loc } = plates.placeOf(n);
      expect(page).toBe(1);
      expect(plates.screenOf(page, loc)).toBe(n);
    }
  });
});
