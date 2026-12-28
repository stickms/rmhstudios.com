/**
 * The pages of an EPUB, and the numbers a reader's place is saved under.
 *
 * A page is a SCREEN: what one page of the 3D book shows. How many there are depends on the device's fonts, so a screen
 * number cannot be saved or synced. What is saved is the PLACE number: the book's text cut every 1,200 characters, the
 * same on every device. The reader used to show place numbers as pages, and as a screen holds about three of them, most
 * pages repeated the one before (2026-12-28).
 *
 * Saved places, bookmarks and notes keep their place number, and beside it the exact screen (`loc`), because two screens
 * can share a place: the short last screen of a chapter, or a run of plates. A place saved before `loc` existed opens
 * the screen its text starts on, which is the screen it always opened.
 *
 * Pure: numbers in, numbers out. `epub-layout.ts` measures them.
 */

/** What laying the book out once tells us. Kept on the device, so a book is measured once. */
export interface EpubLayout {
  /** The sections that have pages, in reading order: spine index and number of screens. */
  sections: { index: number; screens: number }[];
  /** The 1-based screen each place starts on; place 1 is the first entry. */
  starts: number[];
  /** The 1-based screen of each entry of the book's own contents, flattened. */
  contents: number[];
}

/** A page as it is saved: the place number, and the screen itself. */
export interface EpubPlace {
  page: number;
  loc: string;
}

/** `e1:<spine index>:<screen in section, from 0>/<screens in section>:<thousandths of the book read>` */
const LOC = /^e1:(\d+):(\d+)\/(\d+):(\d+)$/;

/** How far through the book a saved EPUB place is, 0 to 100, or null when it does not say. */
export function percentOfLoc(loc: string | null | undefined): number | null {
  const read = LOC.exec(loc ?? '')?.[4];
  return read === undefined ? null : Math.min(100, Math.round(Number(read) / 10));
}

export class EpubPages {
  readonly numPages: number;
  /** How many places the book has: the unit of a saved `page`. */
  readonly numPlaces: number;
  /** The first screen of each section, 1-based. */
  private readonly firsts: number[] = [];

  constructor(private readonly layout: EpubLayout) {
    let next = 1;
    for (const section of layout.sections) {
      this.firsts.push(next);
      next += section.screens;
    }
    this.numPages = Math.max(1, next - 1);
    this.numPlaces = Math.max(1, layout.starts.length);
  }

  /** The section a screen is in, and which of that section's screens it is, from 0. */
  sectionOf(screen: number): { index: number; at: number; screens: number } {
    let i = this.firsts.findLastIndex((first) => first <= screen);
    if (i < 0) i = 0;
    const section = this.layout.sections[i] ?? { index: 0, screens: 1 };
    return { ...section, at: Math.max(0, Math.min(screen - (this.firsts[i] ?? 1), section.screens - 1)) };
  }

  /** The first screen of a section, or of the next one that has any. */
  screenOfSection(index: number): number {
    const i = this.layout.sections.findIndex((section) => section.index >= index);
    return i < 0 ? this.numPages : (this.firsts[i] ?? 1);
  }

  screenOfContents(entry: number): number {
    return this.layout.contents[entry] ?? 1;
  }

  /** The place number of a screen: the first place that starts on it, or the one still running when it begins. */
  private pageOf(screen: number): number {
    const { starts } = this.layout;
    const next = starts.findIndex((start) => start >= screen);
    if (next >= 0 && starts[next] === screen) return next + 1;
    return Math.max(1, next < 0 ? starts.length : next);
  }

  /** What to save for a screen. */
  placeOf(screen: number): EpubPlace {
    const { index, at, screens } = this.sectionOf(screen);
    const read = Math.round((Math.min(screen, this.numPages) / this.numPages) * 1000);
    return { page: this.pageOf(screen), loc: `e1:${index}:${at}/${screens}:${read}` };
  }

  /** The screen a saved place opens. */
  screenOf(page: number, loc?: string | null): number {
    const { starts } = this.layout;
    const byPage = starts.length ? starts[Math.max(1, Math.min(page, starts.length)) - 1]! : 1;
    const [, index, at, screens] = LOC.exec(loc ?? '') ?? [];
    const i = index === undefined ? -1 : this.layout.sections.findIndex((section) => section.index === Number(index));
    if (i < 0) return byPage;
    // The other device may have set the section in more or fewer screens: the same way through it, then.
    const here = this.layout.sections[i]!.screens;
    const total = Math.max(1, Number(screens));
    const exact = here === total ? Number(at) : Math.floor(((Number(at) + 0.5) / total) * here);
    const byLoc = this.firsts[i]! + Math.max(0, Math.min(exact, here - 1));
    // An older version of the site moves `page` and leaves `loc` behind. Then the number is the newer of the two.
    return this.pageOf(byLoc) === page || Math.abs(byLoc - byPage) <= 1 ? byLoc : byPage;
  }
}
