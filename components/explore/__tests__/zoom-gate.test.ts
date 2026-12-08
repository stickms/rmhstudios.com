import { describe, expect, it } from 'vitest';
import { dragAllowed, DRAG_MEDIA } from '../web/zoom';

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

describe('the map’s drag gate', () => {
  it('drags wherever motion is on, on any width and on iOS, not with Globe motion Still', () => {
    expect(DRAG_MEDIA).toBe('(prefers-reduced-motion: no-preference)');
    expect(dragAllowed(true, doc())).toBe(true);
    expect(dragAllowed(true, doc({ motion: 'full' }))).toBe(true);
    expect(dragAllowed(true, doc({ ios: true }))).toBe(true);
    expect(dragAllowed(false, doc())).toBe(false);
    expect(dragAllowed(true, doc({ motion: 'still' }))).toBe(false);
  });
});
