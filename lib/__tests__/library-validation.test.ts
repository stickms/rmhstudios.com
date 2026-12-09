import { describe, test, expect } from 'vitest';
import { gzipSync } from 'node:zlib';
import {
  validatePdfBuffer,
  validateBookBuffer,
  validateBookFields,
  sanitizePages,
} from '@/lib/library/upload-validation';

/**
 * A gzip stream whose header names the file `%PDF-1.7.pdf` (the FNAME field): `%PDF` sits in its first kilobyte, so
 * a substring check alone accepted it as a PDF, and the serve route then inflated it without limit.
 */
function gzipNamedLikeAPdf(payload: Buffer): Buffer {
  const deflated = gzipSync(payload);
  const header = Buffer.from([0x1f, 0x8b, 0x08, 0x08, 0, 0, 0, 0, 0x00, 0x03]); // FLG.FNAME set
  return Buffer.concat([header, Buffer.from('%PDF-1.7.pdf\0', 'latin1'), deflated.subarray(10)]);
}

describe('compressed containers are never accepted as books', () => {
  test('a gzip stream carrying %PDF in its header is refused', () => {
    const bomb = gzipNamedLikeAPdf(Buffer.alloc(256 * 1024));
    expect(bomb.subarray(0, 1024).toString('latin1')).toContain('%PDF');
    expect(validateBookBuffer(bomb).ok).toBe(false);
    expect(validatePdfBuffer(bomb).ok).toBe(false);
  });

  test('a ZIP that mentions %PDF is not a PDF (and without EPUB markers is nothing)', () => {
    const zip = Buffer.concat([Buffer.from([0x50, 0x4b, 0x03, 0x04]), Buffer.from('....%PDF-1.7.pdf....', 'latin1')]);
    expect(validateBookBuffer(zip).ok).toBe(false);
  });

  test('a real PDF, with or without a little leading junk, is still a PDF', () => {
    expect(validateBookBuffer(Buffer.from('%PDF-1.7\n1 0 obj\n'))).toEqual({ ok: true, format: 'pdf' });
    expect(validateBookBuffer(Buffer.from('\r\n\xef\xbb\xbf%PDF-1.4\n', 'latin1'))).toEqual({
      ok: true,
      format: 'pdf',
    });
  });

  test('an EPUB is still an EPUB', () => {
    const epub = Buffer.concat([
      Buffer.from([0x50, 0x4b, 0x03, 0x04]),
      Buffer.alloc(26),
      Buffer.from('mimetypeapplication/epub+zip', 'latin1'),
    ]);
    expect(validateBookBuffer(epub)).toEqual({ ok: true, format: 'epub' });
  });
});

describe('validatePdfBuffer', () => {
  test('accepts a buffer with a %PDF header', () => {
    const buf = Buffer.from('%PDF-1.7\n1 0 obj\n');
    expect(validatePdfBuffer(buf)).toEqual({
      ok: true,
    });
  });

  test('rejects a buffer without a PDF header', () => {
    const res = validatePdfBuffer(Buffer.from('not a pdf at all'));
    expect(res.ok).toBe(false);
    if (!res.ok) expect(res.error).toMatch(/pdf/i);
  });

  test('rejects an empty buffer', () => {
    expect(validatePdfBuffer(Buffer.alloc(0)).ok).toBe(false);
  });
});

describe('validateBookFields', () => {
  test('accepts a normal title and page count', () => {
    expect(
      validateBookFields({
        title: 'Field Manual',
        pages: 12,
      }),
    ).toEqual({
      ok: true,
    });
  });

  test('rejects an empty/whitespace title', () => {
    const res = validateBookFields({
      title: '   ',
      pages: 12,
    });
    expect(res.ok).toBe(false);
    if (!res.ok) expect(res.error).toMatch(/title/i);
  });

  test('rejects a title longer than 200 characters', () => {
    expect(
      validateBookFields({
        title: 'x'.repeat(201),
        pages: 12,
      }).ok,
    ).toBe(false);
  });

  test('accepts any page count — it is cosmetic and uncapped', () => {
    expect(
      validateBookFields({
        title: 'ok',
        pages: 0,
      }).ok,
    ).toBe(true);
    expect(
      validateBookFields({
        title: 'ok',
        pages: 1_000_000,
      }).ok,
    ).toBe(true);
  });
});

describe('sanitizePages', () => {
  test('floors and zeroes out unknown values, with no upper bound', () => {
    expect(sanitizePages(12)).toBe(12);
    expect(sanitizePages(3.5)).toBe(3);
    expect(sanitizePages(0)).toBe(0);
    expect(sanitizePages(-4)).toBe(0);
    expect(sanitizePages(NaN)).toBe(0);
    expect(sanitizePages('17')).toBe(17);
    expect(sanitizePages(1_000_000)).toBe(1_000_000);
  });
});
