/**
 * HDR video to SDR ("Remove HDR"). HDR frames hold brightness as PQ or HLG and colour in BT.2020; written into an
 * ordinary 8-bit file as they are, they look grey and washed out wherever HDR is not understood. The conversion here is
 * one lookup table (a `.cube` for ffmpeg's `lut3d`) made from the published curves:
 *
 * 1. The signal to light, in nits: PQ (SMPTE ST 2084), or HLG with its 1,000-nit system gamma (BT.2100).
 * 2. The brightness range to SDR's with the BT.2390 roll-off, SDR white being HDR's reference white (203 nits, BT.2408).
 *    Shadows and midtones (under about 85 nits) are kept exactly, and only highlights are compressed.
 * 3. BT.2020 colour to BT.709. A colour BT.709 cannot show loses saturation until it fits, so its hue holds and no
 *    channel is cut off.
 *
 * A table, and not ffmpeg's `zscale` and `tonemap` filters: those need three passes in floating point, refuse a file
 * whose colour tags are incomplete, and their curves darken the whole picture. Pure.
 */

export type HdrTransfer = 'pq' | 'hlg';

export interface HdrInfo {
  transfer: HdrTransfer;
  /** The brightest light in the file, in nits, when it says (MaxCLL, or the mastering display's maximum). */
  peak: number | null;
}

/** The name the table is written under, beside the input. */
export const HDR_LUT_NAME = 'hdr.cube';

/** HDR's reference white, in nits (BT.2408): what SDR calls 100%. */
export const REFERENCE_WHITE = 203;
const DEFAULT_PEAK = 1000;
/** Points per side of the table. PQ and HLG are close to even steps for the eye, so 33 leaves no visible banding. */
const LUT_SIZE = 33;

const M1 = 2610 / 16384;
const M2 = (2523 / 4096) * 128;
const C1 = 3424 / 4096;
const C2 = (2413 / 4096) * 32;
const C3 = (2392 / 4096) * 32;

/** A PQ signal (0 to 1) as light in nits. */
export function pqToNits(signal: number): number {
  const p = Math.max(0, signal) ** (1 / M2);
  return 10_000 * (Math.max(0, p - C1) / (C2 - C3 * p)) ** (1 / M1);
}

/** Light in nits as a PQ signal (0 to 1). */
export function nitsToPq(nits: number): number {
  const y = (Math.max(0, nits) / 10_000) ** M1;
  return ((C1 + C2 * y) / (1 + C3 * y)) ** M2;
}

/** An HLG signal (0 to 1) as scene light (0 to 1). */
export function hlgToScene(signal: number): number {
  const a = 0.17883277;
  const b = 1 - 4 * a;
  const c = 0.5 - a * Math.log(4 * a);
  return signal <= 0.5 ? (signal * signal) / 3 : (Math.exp((signal - c) / a) + b) / 12;
}

/** The BT.2390 roll-off from a display of `peak` nits to one of {@link REFERENCE_WHITE}, in nits. */
export function rollOff(nits: number, peak: number): number {
  if (peak <= REFERENCE_WHITE) return Math.min(nits, REFERENCE_WHITE);
  const top = nitsToPq(peak);
  const e = Math.min(1, nitsToPq(nits) / top);
  const max = nitsToPq(REFERENCE_WHITE) / top;
  const knee = 1.5 * max - 0.5;
  if (e < knee) return nits;
  const t = (e - knee) / (1 - knee);
  const out = (2 * t ** 3 - 3 * t ** 2 + 1) * knee + (t ** 3 - 2 * t ** 2 + t) * (1 - knee) + (-2 * t ** 3 + 3 * t ** 2) * max;
  return pqToNits(out * top);
}

type Rgb = [number, number, number];

/** Pull a linear BT.709 colour toward grey of the same brightness, just far enough for every channel to fit 0 to 1. */
function fitGamut([r, g, b]: Rgb): Rgb {
  const y = Math.min(1, Math.max(0, 0.2126 * r + 0.7152 * g + 0.0722 * b));
  let keep = 1;
  for (const c of [r, g, b]) {
    if (c < 0) keep = Math.min(keep, y / (y - c));
    else if (c > 1) keep = Math.min(keep, (1 - y) / (c - y));
  }
  return [y + (r - y) * keep, y + (g - y) * keep, y + (b - y) * keep];
}

/** One HDR colour (its R'G'B' signal, each 0 to 1) as the SDR signal that shows it. */
export function hdrToSdr(signal: Rgb, info: HdrInfo): Rgb {
  // A file mastered darker than reference white has nothing to compress; one that claims more than PQ holds is wrong.
  const peak = info.transfer === 'hlg' ? 1000 : Math.min(10_000, Math.max(REFERENCE_WHITE, info.peak ?? DEFAULT_PEAK));
  let light: Rgb;
  if (info.transfer === 'pq') {
    light = signal.map(pqToNits) as Rgb;
  } else {
    const scene = signal.map(hlgToScene) as Rgb;
    const y = 0.2627 * scene[0] + 0.678 * scene[1] + 0.0593 * scene[2];
    const gain = y > 0 ? 1000 * y ** 0.2 : 0;
    light = scene.map((c) => c * gain) as Rgb;
  }
  // Rolling off the three channels together keeps a highlight's colour, which looks neon; rolling each off alone turns
  // it white, which shifts its hue. Halfway is close to what film and cameras do.
  const max = Math.max(...light);
  const together = max > 0 ? rollOff(max, peak) / max : 0;
  const [r, g, b] = light.map((c) => (c * together + rollOff(c, peak)) / 2 / REFERENCE_WHITE) as Rgb;
  const sdr = fitGamut([
    1.660491 * r - 0.587641 * g - 0.07285 * b,
    -0.12455 * r + 1.1329 * g - 0.008349 * b,
    -0.018151 * r - 0.100579 * g + 1.11873 * b,
  ]);
  // Gamma 2.2: what the phones and computers these files are watched on use.
  return sdr.map((c) => Math.min(1, Math.max(0, c)) ** (1 / 2.2)) as Rgb;
}

/** The whole conversion as a `.cube` file, red changing fastest. */
export function hdrCube(info: HdrInfo): string {
  const lines = [`LUT_3D_SIZE ${LUT_SIZE}`];
  const at = (i: number) => i / (LUT_SIZE - 1);
  for (let b = 0; b < LUT_SIZE; b++) {
    for (let g = 0; g < LUT_SIZE; g++) {
      for (let r = 0; r < LUT_SIZE; r++) {
        lines.push(
          hdrToSdr([at(r), at(g), at(b)], info)
            .map((c) => c.toFixed(5))
            .join(' '),
        );
      }
    }
  }
  return `${lines.join('\n')}\n`;
}

/**
 * The filters that apply {@link hdrCube}, to go after any crop and resize (fewer pixels to convert). `video` ends in
 * BT.709 limited-range 4:2:0, tagged as such; otherwise the frames are left as 8-bit RGB for a picture or a GIF.
 */
export function hdrFilters(video: boolean): string[] {
  const rgb = [
    // The matrix is given, because a file that leaves it out would be read as standard-definition video.
    'scale=in_color_matrix=bt2020:flags=bicubic+accurate_rnd+full_chroma_int',
    'format=gbrp10le',
    `lut3d=file=${HDR_LUT_NAME}:interp=tetrahedral`,
  ];
  return video
    ? [...rgb, 'scale=out_color_matrix=bt709:out_range=tv:flags=bicubic+accurate_rnd', 'format=yuv420p', 'setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709']
    : [...rgb, 'format=rgb24', 'setparams=color_primaries=bt709:color_trc=iec61966-2-1'];
}
