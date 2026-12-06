import { describe, expect, it } from 'vitest';
import { zoomAllowed, ZOOM_MEDIA } from '../web/zoom';

/** A stand-in for the document's root, as the pre-paint script leaves it. */
function doc({ ios = false, motion }: { ios?: boolean; motion?: string } = {}): Document {
  const attrs: Record<string, string> = motion ? { 'data-jelly-motion': motion } : {};
  return {
    documentElement: {
      classList: { contains: (c: string) => ios && c === 'ios-webkit' },
      getAttribute: (n: string) => attrs[n] ?? null,
    },
  } as unknown as Document;
}

describe('the sections’ zoom gate', () => {
  it('is the same media query as the stylesheet’s', () => {
    expect(ZOOM_MEDIA).toBe('(min-width: 1024px) and (prefers-reduced-motion: no-preference)');
  });

  it('zooms on a wide window with motion on, not on iOS, not with Globe motion Still', () => {
    expect(zoomAllowed(true, doc())).toBe(true);
    expect(zoomAllowed(true, doc({ motion: 'full' }))).toBe(true);
    expect(zoomAllowed(false, doc())).toBe(false);
    expect(zoomAllowed(true, doc({ ios: true }))).toBe(false);
    expect(zoomAllowed(true, doc({ motion: 'still' }))).toBe(false);
  });
});
