import { describe, expect, it } from 'vitest';
import { buildFfmpegPlan, redrawsPicture } from '@/lib/toolbox/convert/ffmpeg-args';
import { parseProbe } from '@/lib/toolbox/convert/ffmpeg-log';
import { REFERENCE_WHITE, hdrCube, hdrToSdr, hlgToScene, nitsToPq, pqToNits, rollOff, type HdrInfo } from '@/lib/toolbox/convert/hdr';
import { detectHdr } from '@/lib/toolbox/convert/hdr-detect';
import { DEFAULT_SETTINGS, parseConvertSettings, type ConvertSettings } from '@/lib/toolbox/convert/settings';

const PQ: HdrInfo = { transfer: 'pq', peak: 1000 };
const HLG: HdrInfo = { transfer: 'hlg', peak: null };
const grey = (signal: number, info: HdrInfo) => hdrToSdr([signal, signal, signal], info)[0];

describe('HDR to SDR colours', () => {
  it('follows the published curves', () => {
    // ST 2084 and BT.2408: 100 nits is 50.8% PQ, 203 nits is 58.1%, 1,000 nits is 75.2%.
    expect(nitsToPq(100)).toBeCloseTo(0.508, 3);
    expect(nitsToPq(203)).toBeCloseTo(0.5807, 3);
    expect(nitsToPq(1000)).toBeCloseTo(0.7518, 3);
    expect(pqToNits(nitsToPq(203))).toBeCloseTo(203, 6);
    // BT.2100: half signal is 1/12 of scene light, full signal is all of it.
    expect(hlgToScene(0.5)).toBeCloseTo(1 / 12, 6);
    expect(hlgToScene(1)).toBeCloseTo(1, 5);
  });

  it('keeps shadows and midtones as they are, and fits every highlight under white', () => {
    for (const nits of [0, 1, 10, 50, 85]) expect(rollOff(nits, 1000)).toBeCloseTo(nits, 6);
    expect(rollOff(1000, 1000)).toBeCloseTo(REFERENCE_WHITE, 3);
    let last = -1;
    for (let nits = 0; nits <= 1000; nits += 5) {
      const out = rollOff(nits, 1000);
      expect(out).toBeGreaterThan(last);
      last = out;
    }
  });

  it('puts black, middle grey and white where SDR video has them, from PQ and HLG alike', () => {
    for (const [info, white, max] of [[PQ, 0.5807, 0.7518], [HLG, 0.75, 1]] as const) {
      expect(grey(0, info)).toBe(0);
      expect(grey(white, info)).toBeGreaterThan(0.85);
      expect(grey(max, info)).toBeGreaterThan(0.99);
    }
    // 18% of reference white, in gamma 2.2.
    expect(grey(nitsToPq(0.18 * REFERENCE_WHITE), PQ)).toBeCloseTo(0.18 ** (1 / 2.2), 2);
  });

  it('keeps a neutral colour neutral, and every channel in range for a colour SDR cannot show', () => {
    const [r, g, b] = hdrToSdr([0.5, 0.5, 0.5], PQ);
    expect(Math.abs(r - g)).toBeLessThan(0.002);
    expect(Math.abs(g - b)).toBeLessThan(0.002);
    for (const pure of [[0.75, 0, 0], [0, 0.75, 0], [0, 0, 0.75], [1, 1, 0]] as [number, number, number][]) {
      for (const c of hdrToSdr(pure, PQ)) expect(c >= 0 && c <= 1).toBe(true);
    }
    const red = hdrToSdr([0.6, 0.1, 0.1], PQ);
    expect(red[0]).toBeGreaterThan(Math.max(red[1], red[2]) * 2);
  });

  it('writes the table with red changing fastest', () => {
    const lines = hdrCube(HLG).trim().split('\n');
    expect(lines[0]).toBe('LUT_3D_SIZE 33');
    expect(lines).toHaveLength(1 + 33 ** 3);
    expect(lines[1]).toBe('0.00000 0.00000 0.00000');
    expect(lines[33]).toBe(hdrToSdr([1, 0, 0], HLG).map((c) => c.toFixed(5)).join(' '));
  });
});

describe('the ffmpeg plan for an HDR file', () => {
  const vf = (args: string[]) => args[args.findIndex((a) => a === '-vf' || a === '-filter_complex') + 1]!;

  it('converts the colours last, and tags the video as standard', () => {
    const plan = buildFfmpegPlan('video', 'mov', 'mp4', { ...DEFAULT_SETTINGS, video: { ...DEFAULT_SETTINGS.video, resolution: 720 } }, { removeHdr: HLG });
    expect(plan.extra?.name).toBe('hdr.cube');
    expect(vf(plan.args)).toMatch(/^scale='if.*lut3d=file=hdr\.cube.*setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709$/);
  });

  it('covers GIFs and frames, and still writes every frame when all are asked for', () => {
    expect(vf(buildFfmpegPlan('video', 'mov', 'gif', DEFAULT_SETTINGS, { removeHdr: PQ }).args)).toMatch(/lut3d.*split\[a\]\[b\]/);
    expect(vf(buildFfmpegPlan('video', 'mov', 'frame', DEFAULT_SETTINGS, { removeHdr: PQ }).args)).toContain('lut3d');
    const all = { ...DEFAULT_SETTINGS, frames: { ...DEFAULT_SETTINGS.frames, fps: 0 } };
    const { args } = buildFfmpegPlan('video', 'mov', 'frames-png', all, { removeHdr: PQ });
    expect(args).toContain('passthrough');
    expect(vf(args)).toContain('lut3d');
  });

  it('leaves copied streams, sound and other files alone', () => {
    const copy: ConvertSettings = { ...DEFAULT_SETTINGS, video: { ...DEFAULT_SETTINGS.video, codec: 'copy' } };
    expect(redrawsPicture('mp4', copy, false)).toBe(false);
    expect(redrawsPicture('gif', copy, false)).toBe(true);
    for (const plan of [
      buildFfmpegPlan('video', 'mov', 'mp4', copy, { removeHdr: PQ }),
      buildFfmpegPlan('video', 'mov', 'mov', DEFAULT_SETTINGS, { removeHdr: PQ, fastCut: true }),
      buildFfmpegPlan('video', 'mov', 'mp3', DEFAULT_SETTINGS, { removeHdr: PQ }),
      buildFfmpegPlan('video', 'mov', 'mp4', DEFAULT_SETTINGS),
    ]) {
      expect(plan.extra).toBeUndefined();
      expect(plan.args.join(' ')).not.toContain('lut3d');
    }
  });

  it('is on until turned off', () => {
    expect(parseConvertSettings({}).video.removeHdr).toBe(true);
    expect(parseConvertSettings({ video: { removeHdr: false } }).video.removeHdr).toBe(false);
  });
});

describe('finding HDR', () => {
  const u8 = (...parts: (string | number[])[]) => new Uint8Array(parts.flatMap((p) => (typeof p === 'string' ? Array.from(p, (c) => c.charCodeAt(0)) : p)));
  const u32 = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];
  const zeros = (n: number) => new Array<number>(n).fill(0);
  /** An MP4 whose index comes after its media, as a phone writes it. */
  const mp4 = (...content: (string | number[])[]) => {
    const inner = u8(...content);
    return new Blob([u8(u32(16), 'ftypqt  ', zeros(4)), u8(u32(24), 'mdat', zeros(16)), u8(u32(inner.length + 8), 'moov'), inner]);
  };
  const colr = (transfer: number): (string | number[])[] => ['colrnclx', [0, 9, 0, transfer, 0, 9, 0]];
  const hvcC = (depthMinus8: number): (string | number[])[] => ['hvcC', zeros(17), [0xf8 | depthMinus8]];
  const mkv = (...content: (string | number[])[]) => new Blob([u8([0x1a, 0x45, 0xdf, 0xa3], zeros(12), ...content, zeros(24), [0x1f, 0x43, 0xb6, 0x75], [0x55, 0xba, 0x81, 16])]);

  it('reads it from an MP4 or MOV', async () => {
    expect(await detectHdr(mp4(...colr(18), ...hvcC(2)))).toEqual({ transfer: 'hlg', peak: null });
    expect(await detectHdr(mp4(...hvcC(2), ...colr(16), 'clli', [0x05, 0xdc, 0, 100]))).toEqual({ transfer: 'pq', peak: 1500 });
    expect(await detectHdr(mp4(...colr(16), 'mdcv', zeros(16), u32(40_000_000), u32(50)))).toEqual({ transfer: 'pq', peak: 4000 });
    expect(await detectHdr(mp4(...colr(1), ...hvcC(2)))).toBe('sdr');
  });

  it('rules it out for an 8-bit codec, and says when a 10-bit file leaves it unsaid', async () => {
    expect(await detectHdr(mp4('avcC', [1, 100, 0, 40]))).toBe('sdr');
    expect(await detectHdr(mp4('avcC', [1, 110, 0, 40]))).toBe('unknown');
    expect(await detectHdr(mp4(...hvcC(0)))).toBe('sdr');
    expect(await detectHdr(mp4(...hvcC(2)))).toBe('unknown');
  });

  it('reads it from an MKV or WebM, before its first frames only', async () => {
    expect(await detectHdr(mkv([0x55, 0xba, 0x81, 16], [0x55, 0xbc, 0x82, 0x03, 0xe8]))).toEqual({ transfer: 'pq', peak: 1000 });
    expect(await detectHdr(mkv([0x55, 0xba, 0x81, 18]))).toEqual({ transfer: 'hlg', peak: null });
    expect(await detectHdr(mkv('V_VP8'))).toBe('sdr');
    expect(await detectHdr(mkv('V_MPEG4/ISO/AVC', [0x63, 0xa2, 0xa0, 1, 100]))).toBe('sdr');
    expect(await detectHdr(mkv('V_MPEGH/ISO/HEVC', [0x63, 0xa2, 0x40, 0x70], zeros(17), [0xfa]))).toBe('unknown');
  });

  it('leaves a file it cannot read to ffmpeg, whose log says it', async () => {
    expect(await detectHdr(new Blob([u8([0x47], zeros(400))]))).toBe('unknown');
    expect(await detectHdr(new Blob([]))).toBe('unknown');
    expect(await detectHdr(new Blob([u8('RIFF', zeros(20))]))).toBe('sdr');
    const log = (colours: string) => `Input #0, mpegts, from 'input.ts':\n  Stream #0:0[0x100]: Video: hevc (Main 10), yuv420p10le(tv, ${colours}), 1920x1080, 30 fps`;
    expect(parseProbe(log('bt2020nc/bt2020/arib-std-b67')).hdr).toBe('hlg');
    expect(parseProbe(log('bt2020nc/bt2020/smpte2084')).hdr).toBe('pq');
    expect(parseProbe(log('bt709')).hdr).toBeNull();
  });
});
