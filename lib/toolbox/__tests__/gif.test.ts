import { describe, expect, it } from 'vitest';
import { gifDuration } from '@/lib/toolbox/convert/gif';

/** A minimal GIF: header, a 1x1 screen with no colour table, then `delays` frames of one pixel each. */
function tinyGif(delays: number[]): Uint8Array {
  const out = [0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0, 0, 0, 0];
  for (const d of delays) {
    out.push(0x21, 0xf9, 4, 0, d & 0xff, d >> 8, 0, 0);
    out.push(0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 0x01, 0);
  }
  out.push(0x3b);
  return new Uint8Array(out);
}

describe('the length of a GIF', () => {
  it('adds up the frame delays, in hundredths of a second', () => {
    expect(gifDuration(tinyGif([10, 20, 30]))).toBeCloseTo(0.6);
  });

  it('plays a delay of 0 or 1 as 10, as browsers do', () => {
    expect(gifDuration(tinyGif([0, 1, 5]))).toBeCloseTo(0.25);
  });

  it('has no length for a still or for something that is not a GIF', () => {
    expect(gifDuration(tinyGif([10]))).toBeNull();
    expect(gifDuration(new Uint8Array([1, 2, 3]))).toBeNull();
  });
});
