import { describe, expect, it } from 'vitest';
import { contentRange, parseByteRange, unsatisfiedRange } from '../scholar/range';

const SIZE = 1000;

describe('parseByteRange', () => {
  it('serves the whole file without a header', () => {
    expect(parseByteRange(null, SIZE)).toEqual({ kind: 'full' });
    expect(parseByteRange(undefined, SIZE)).toEqual({ kind: 'full' });
    expect(parseByteRange('', SIZE)).toEqual({ kind: 'full' });
  });

  it('reads a closed range, the two-byte probe pdf.js and browsers send first', () => {
    expect(parseByteRange('bytes=0-1', SIZE)).toEqual({ kind: 'range', start: 0, end: 1 });
    expect(parseByteRange('bytes=262144-524287', 600_000)).toEqual({ kind: 'range', start: 262144, end: 524287 });
    expect(parseByteRange(' Bytes = 10 - 19 ', SIZE)).toEqual({ kind: 'range', start: 10, end: 19 });
  });

  it('reads an open-ended range to the end of the file', () => {
    expect(parseByteRange('bytes=500-', SIZE)).toEqual({ kind: 'range', start: 500, end: 999 });
    expect(parseByteRange('bytes=999-', SIZE)).toEqual({ kind: 'range', start: 999, end: 999 });
  });

  it('reads a suffix range as the last bytes, the whole file when it asks for more', () => {
    expect(parseByteRange('bytes=-100', SIZE)).toEqual({ kind: 'range', start: 900, end: 999 });
    expect(parseByteRange('bytes=-5000', SIZE)).toEqual({ kind: 'range', start: 0, end: 999 });
  });

  it('clamps an end past the file', () => {
    expect(parseByteRange('bytes=900-5000', SIZE)).toEqual({ kind: 'range', start: 900, end: 999 });
  });

  it('answers a list of ranges with the whole file rather than one part of it', () => {
    expect(parseByteRange('bytes=0-1,5-9', SIZE)).toEqual({ kind: 'full' });
    expect(parseByteRange('bytes=0-1, -5', SIZE)).toEqual({ kind: 'full' });
  });

  it('ignores another unit and a malformed header', () => {
    for (const header of ['items=0-1', 'bytes=abc', 'bytes=1-2-3', 'bytes=-', 'bytes 0-1', 'bytes=5-2', 'bytes=0x10-20']) {
      expect(parseByteRange(header, SIZE), header).toEqual({ kind: 'full' });
    }
    expect(parseByteRange('bytes=99999999999999999999-', SIZE)).toEqual({ kind: 'full' });
  });

  it('refuses a range that starts past the end (416)', () => {
    expect(parseByteRange('bytes=1000-', SIZE)).toEqual({ kind: 'unsatisfiable' });
    expect(parseByteRange('bytes=1000-1001', SIZE)).toEqual({ kind: 'unsatisfiable' });
    expect(parseByteRange('bytes=5000-6000', SIZE)).toEqual({ kind: 'unsatisfiable' });
  });

  it('refuses a zero-length suffix and any range of an empty file', () => {
    expect(parseByteRange('bytes=-0', SIZE)).toEqual({ kind: 'unsatisfiable' });
    expect(parseByteRange('bytes=0-1', 0)).toEqual({ kind: 'unsatisfiable' });
    expect(parseByteRange('bytes=-10', 0)).toEqual({ kind: 'unsatisfiable' });
  });

  it('writes Content-Range for a part and for a refusal', () => {
    expect(contentRange(0, 1, SIZE)).toBe('bytes 0-1/1000');
    expect(unsatisfiedRange(SIZE)).toBe('bytes */1000');
  });
});
