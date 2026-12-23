/**
 * What a downloaded file is, from its first bytes. The platforms' own labels do not say: TikTok sends an MP3 as
 * `video/mp4`, and Instagram's addresses end in `.jpg` for a WebP. Pure and client-safe.
 */
const TYPES = {
  jpg: 'image/jpeg',
  png: 'image/png',
  webp: 'image/webp',
  gif: 'image/gif',
  avif: 'image/avif',
  heic: 'image/heic',
  mp4: 'video/mp4',
  webm: 'video/webm',
  m4a: 'audio/mp4',
  mp3: 'audio/mpeg',
  aac: 'audio/aac',
} as const;
export type MediaExtension = keyof typeof TYPES;

const ascii = (bytes: Uint8Array, from: number, to: number) => String.fromCharCode(...bytes.subarray(from, to));

/** The extension and MIME type for `bytes`; `sound` when it was asked for as music, so an MP4 of sound is an M4A. */
export function mediaType(bytes: Uint8Array, sound: boolean): { ext: MediaExtension; mime: string } {
  const ext = extensionFor(bytes, sound);
  return { ext, mime: TYPES[ext] };
}

function extensionFor(b: Uint8Array, sound: boolean): MediaExtension {
  if (b[0] === 0xff && b[1] === 0xd8) return 'jpg';
  if (ascii(b, 1, 4) === 'PNG') return 'png';
  if (ascii(b, 0, 4) === 'RIFF' && ascii(b, 8, 12) === 'WEBP') return 'webp';
  if (ascii(b, 0, 3) === 'GIF') return 'gif';
  if (ascii(b, 4, 8) === 'ftyp') {
    const brand = ascii(b, 8, 12);
    if (brand === 'avif' || brand === 'avis') return 'avif';
    if (/^(?:hei[cx]|hev[cx]|mif1|msf1)$/.test(brand)) return 'heic';
    return sound || brand.startsWith('M4A') ? 'm4a' : 'mp4';
  }
  if (b[0] === 0x1a && b[1] === 0x45 && b[2] === 0xdf && b[3] === 0xa3) return 'webm';
  if (ascii(b, 0, 3) === 'ID3') return 'mp3';
  // A bare MPEG frame: layer 0 is AAC's ADTS header, the others are MP3's.
  if (b[0] === 0xff && ((b[1] ?? 0) & 0xe0) === 0xe0) return ((b[1] ?? 0) & 0x06) === 0 ? 'aac' : 'mp3';
  return sound ? 'mp3' : 'mp4';
}

/**
 * Whether a file has a sound track. Only an MP4 is looked into: each of its tracks names its kind in four letters, and
 * Instagram serves some videos with no sound track at all. Anything else is taken to have one.
 */
export function hasSound(bytes: Uint8Array): boolean {
  if (ascii(bytes, 4, 8) !== 'ftyp') return true;
  // "hdlr", then its version and a reserved word (8 bytes), then the kind: "soun" or "vide".
  for (let i = bytes.indexOf(0x68); i !== -1; i = bytes.indexOf(0x68, i + 1)) {
    if (bytes[i + 1] === 0x64 && ascii(bytes, i, i + 4) === 'hdlr' && ascii(bytes, i + 12, i + 16) === 'soun') return true;
  }
  return false;
}
