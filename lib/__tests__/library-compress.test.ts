import { describe, test, expect } from 'vitest';
import { gunzipSync, gzipSync } from 'node:zlib';
import { compressPdfForStorage, isGzipped, decompressStored, InflateLimitError } from '@/lib/library/compress.server';

describe('compressPdfForStorage', () => {
  test('gzips a compressible PDF and round-trips back to the original', () => {
    // Highly repetitive bytes compress well, so the gzipped copy is kept.
    const pdf = Buffer.concat([Buffer.from('%PDF-1.7\n'), Buffer.alloc(64 * 1024, 0x41)]);
    const stored = compressPdfForStorage(pdf);
    expect(isGzipped(stored)).toBe(true);
    expect(stored.length).toBeLessThan(pdf.length);
    expect(gunzipSync(stored).equals(pdf)).toBe(true);
  });

  test('keeps the original bytes when gzip would not be smaller', () => {
    // Already-incompressible data: gzip overhead makes it grow, so we keep raw.
    const pdf = Buffer.from('%PDF-1.7 tiny');
    const stored = compressPdfForStorage(pdf);
    expect(stored.equals(pdf)).toBe(true);
    expect(isGzipped(stored)).toBe(false);
  });
});

describe('decompressStored', () => {
  test('inflates a gzipped object back to the original bytes', () => {
    const pdf = Buffer.concat([Buffer.from('%PDF-1.7\n'), Buffer.alloc(64 * 1024, 0x41)]);
    const stored = compressPdfForStorage(pdf);
    expect(isGzipped(stored)).toBe(true);
    expect(decompressStored(stored).equals(pdf)).toBe(true);
  });

  test('returns non-gzipped bytes untouched', () => {
    const raw = Buffer.from('%PDF-1.7 stored raw');
    expect(decompressStored(raw).equals(raw)).toBe(true);
  });
});

describe('decompressStored bounds the inflate', () => {
  test('refuses (throws) a stored gzip that inflates past the ceiling instead of serving it', () => {
    // 64 KB of zeros gzips to well under 1 KB: a miniature decompression bomb.
    const bomb = gzipSync(Buffer.alloc(64 * 1024));
    expect(() => decompressStored(bomb, 4096)).toThrow(InflateLimitError);
  });

  test('inflates normally when the output fits the ceiling', () => {
    const pdf = Buffer.concat([Buffer.from('%PDF-1.7\n'), Buffer.alloc(4096, 0x41)]);
    expect(decompressStored(gzipSync(pdf), pdf.length).equals(pdf)).toBe(true);
  });

  test('defaults the ceiling to the largest book an admin may upload', () => {
    const pdf = Buffer.concat([Buffer.from('%PDF-1.7\n'), Buffer.alloc(1024, 0x41)]);
    expect(decompressStored(gzipSync(pdf)).equals(pdf)).toBe(true);
  });
});

describe('isGzipped', () => {
  test('detects the gzip magic bytes', () => {
    expect(isGzipped(Buffer.from([0x1f, 0x8b, 0x08]))).toBe(true);
    expect(isGzipped(Buffer.from('%PDF'))).toBe(false);
    expect(isGzipped(Buffer.alloc(0))).toBe(false);
  });
});
