/**
 * The HTTP `Range` header of a request for a stored PDF, read against the file's size (RFC 9110 section 14.2).
 * pdf.js asks for one range at a time, so one range is all this serves:
 *
 *   - no header, another unit, a malformed header or a list of ranges: the whole file (a server may ignore a Range
 *     header it will not honour, and answering a list with one part would be wrong);
 *   - `bytes=a-b`, `bytes=a-` and `bytes=-n`: that range, its end clamped to the file;
 *   - a range that starts past the end, a zero-length suffix, or any range of an empty file: unsatisfiable (416).
 *
 * Pure and client-safe, so the parser is tested on its own.
 */

export type ByteRangeRequest =
  | { kind: 'full' }
  /** `start` and `end` are inclusive byte offsets inside the file. */
  | { kind: 'range'; start: number; end: number }
  | { kind: 'unsatisfiable' };

const FULL: ByteRangeRequest = { kind: 'full' };
const UNSATISFIABLE: ByteRangeRequest = { kind: 'unsatisfiable' };
const SPEC = /^\s*bytes\s*=\s*(\d*)\s*-\s*(\d*)\s*$/i;

function offset(text: string): number | null {
  if (text === '') return null;
  const n = Number(text);
  return Number.isSafeInteger(n) ? n : null;
}

export function parseByteRange(header: string | null | undefined, size: number): ByteRangeRequest {
  if (!header || !Number.isSafeInteger(size) || size < 0) return FULL;
  if (header.includes(',')) return FULL;
  const m = SPEC.exec(header);
  if (!m) return FULL;
  const first = m[1] ?? '';
  const last = m[2] ?? '';
  if (first === '' && last === '') return FULL;

  if (first === '') {
    // `bytes=-n`: the last n bytes.
    const suffix = offset(last);
    if (suffix === null) return FULL;
    if (suffix === 0 || size === 0) return UNSATISFIABLE;
    return { kind: 'range', start: Math.max(0, size - suffix), end: size - 1 };
  }

  const start = offset(first);
  if (start === null) return FULL;
  const end = last === '' ? null : offset(last);
  if (last !== '' && end === null) return FULL;
  // A last position before the first is not a range at all, so the header is ignored rather than refused.
  if (end !== null && end < start) return FULL;
  if (start >= size) return UNSATISFIABLE;
  return { kind: 'range', start, end: end === null ? size - 1 : Math.min(end, size - 1) };
}

/** `Content-Range` of a 206 answer. */
export function contentRange(start: number, end: number, size: number): string {
  return `bytes ${start}-${end}/${size}`;
}

/** `Content-Range` of a 416 answer: the size the client may ask within. */
export function unsatisfiedRange(size: number): string {
  return `bytes */${size}`;
}
