/**
 * Whether a video file is HDR, from the first bytes of its container, before anything is downloaded or decoded. MP4 and
 * MOV say it in the track's `colr` box and MKV and WebM in the track's Colour element. A file can be HDR and leave that
 * out (the video stream itself then says it), so the answer has a third value: `unknown`, which ffmpeg settles when the
 * file is converted. A codec that is 8-bit in this file cannot be HDR, which keeps `unknown` rare. Pure but for reading.
 */
import type { HdrInfo } from './hdr';

export type HdrCheck = HdrInfo | 'sdr' | 'unknown';

/** The most read to find the answer: a long recording's index is a few megabytes. */
const MAX_HEADER = 32 * 1024 * 1024;
/** MKV and WebM put their tracks before the first frames, well inside this. */
const MKV_HEADER = 1024 * 1024;

const latin = (text: string) => Array.from(text, (c) => c.charCodeAt(0));

/** Where `pattern` starts in `data`, or -1. */
function find(data: Uint8Array, pattern: readonly number[]): number {
  for (let i = data.indexOf(pattern[0]!); i >= 0; i = data.indexOf(pattern[0]!, i + 1)) {
    if (i + pattern.length > data.length) return -1;
    if (pattern.every((byte, k) => data[i + k] === byte)) return i;
  }
  return -1;
}

/** ISO/IEC 23091-2 transfer characteristics: 16 is PQ, 18 is HLG and 2 means "not said". */
function fromTransfer(code: number, peak: number | null): HdrCheck {
  if (code === 16) return { transfer: 'pq', peak };
  if (code === 18) return { transfer: 'hlg', peak: null };
  return code === 0 || code === 2 ? 'unknown' : 'sdr';
}

/** H.264 in a profile that holds 10 bits a channel. The others are 8-bit. */
const DEEP_AVC = new Set([110, 122, 244]);

/** From an MP4 or MOV index (`moov`). */
export function hdrFromMoov(moov: Uint8Array): HdrCheck {
  const view = new DataView(moov.buffer, moov.byteOffset, moov.byteLength);
  /** Where the content of the box named `name` starts, when `length` bytes of it are there. */
  const box = (name: string, length: number) => {
    const at = find(moov, latin(name));
    return at >= 0 && at + name.length + length <= moov.length ? at + name.length : -1;
  };
  const colr = box('colrnclx', 6);
  const colrQt = colr < 0 ? box('colrnclc', 6) : colr;
  const vpc = box('vpcC', 12);
  const code = colrQt >= 0 ? view.getUint16(colrQt + 2) : vpc >= 0 ? moov[vpc + 8]! : 2;
  const clli = box('clli', 4);
  const mdcv = box('mdcv', 24);
  const said = fromTransfer(code, (clli >= 0 && view.getUint16(clli)) || (mdcv >= 0 && Math.round(view.getUint32(mdcv + 16) / 10_000)) || null);
  if (said !== 'unknown') return said;

  const hvc = box('hvcC', 18);
  if (hvc >= 0) return (moov[hvc + 17]! & 7) === 0 ? 'sdr' : 'unknown';
  const av1 = box('av1C', 3);
  if (av1 >= 0) return (moov[av1 + 2]! & 0x40) === 0 ? 'sdr' : 'unknown';
  if (vpc >= 0) return moov[vpc + 6]! >> 4 === 8 ? 'sdr' : 'unknown';
  const avc = box('avcC', 2);
  if (avc >= 0) return DEEP_AVC.has(moov[avc + 1]!) ? 'unknown' : 'sdr';
  return 'unknown';
}

/** From the start of an MKV or WebM file, up to its first frames. */
export function hdrFromMatroska(head: Uint8Array): HdrCheck {
  const cluster = find(head, [0x1f, 0x43, 0xb6, 0x75]);
  const data = cluster >= 0 ? head.subarray(0, cluster) : head;
  /** The content of the element with this two-byte ID, if it is as short as a number is. */
  const element = (id: readonly [number, number], lengths: readonly number[]) => {
    for (const length of lengths) {
      const at = find(data, [...id, 0x80 | length]);
      if (at >= 0 && at + 3 + length <= data.length) return new DataView(data.buffer, data.byteOffset + at + 3, length);
    }
    return null;
  };
  const transfer = element([0x55, 0xba], [1]);
  const maxCll = element([0x55, 0xbc], [2, 1]);
  const luminance = element([0x55, 0xd9], [4, 8]);
  const peak =
    (maxCll && (maxCll.byteLength === 2 ? maxCll.getUint16(0) : maxCll.getUint8(0))) ||
    (luminance && Math.round(luminance.byteLength === 8 ? luminance.getFloat64(0) : luminance.getFloat32(0))) ||
    null;
  const said = fromTransfer(transfer ? transfer.getUint8(0) : 2, peak);
  if (said !== 'unknown') return said;
  if (find(data, latin('V_VP8')) >= 0) return 'sdr';
  // CodecPrivate holds the same bytes as MP4's `avcC` and `hvcC`, after a length whose first byte says how long it is.
  const priv = find(data, [0x63, 0xa2]) + 2;
  const from = priv >= 2 ? priv + Math.clz32(data[priv] ?? 0) - 23 : data.length;
  if (from + 18 > data.length) return 'unknown';
  if (find(data, latin('V_MPEG4/ISO/AVC')) >= 0) return DEEP_AVC.has(data[from + 1]!) ? 'unknown' : 'sdr';
  if (find(data, latin('V_MPEGH/ISO/HEVC')) >= 0) return (data[from + 17]! & 7) === 0 ? 'sdr' : 'unknown';
  return 'unknown';
}

const bytes = async (file: Blob, from: number, length: number) => new Uint8Array(await file.slice(from, from + length).arrayBuffer());

/** The index of an MP4 or MOV, wherever in the file it is, or null. */
async function readMoov(file: Blob): Promise<Uint8Array | null> {
  let at = 0;
  // A fragmented recording has a box or two per second; its index is near the start all the same.
  for (let boxes = 0; boxes < 64 && at + 8 <= file.size; boxes++) {
    const head = await bytes(file, at, 16);
    const view = new DataView(head.buffer);
    let size = view.getUint32(0);
    if (size === 1 && head.length === 16) size = Number(view.getBigUint64(8));
    else if (size === 0) size = file.size - at;
    if (size < 8) return null;
    if (String.fromCharCode(...head.subarray(4, 8)) === 'moov') return bytes(file, at, Math.min(size, MAX_HEADER));
    at += size;
  }
  return null;
}

/** Whether the video in `file` is HDR. A file that cannot be read here is `unknown`; the conversion will say why. */
export async function detectHdr(file: Blob): Promise<HdrCheck> {
  try {
    const head = await bytes(file, 0, 12);
    if (find(head, [0x1a, 0x45, 0xdf, 0xa3]) === 0) return hdrFromMatroska(await bytes(file, 0, MKV_HEADER));
    // AVI and Flash video are older than HDR and have no way to say it.
    if (find(head, latin('RIFF')) === 0 || find(head, latin('FLV')) === 0) return 'sdr';
    const moov = await readMoov(file);
    return moov ? hdrFromMoov(moov) : 'unknown';
  } catch {
    return 'unknown';
  }
}
