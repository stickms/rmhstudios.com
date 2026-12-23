import { gunzipSync, inflateSync, unzipSync, unzlibSync } from 'fflate';
import { describe, expect, it } from 'vitest';
import { buildArchive, safeEntryName, uniqueName } from '@/lib/toolbox/convert/archive';
import { FULL_CROP, clampCrop, cropFilter, cropPixels, dragCrop, fitAspect, isFullCrop } from '@/lib/toolbox/convert/crop';
import {
  animationStep,
  compressTarget,
  fitAudioBitrate,
  fitVideoBitrates,
  parseSize,
  retryFactor,
  sameFormatTarget,
} from '@/lib/toolbox/convert/size-target';
import { convertDataText, guardCell } from '@/lib/toolbox/convert/data';
import { buildCombinePlan, buildFfmpegPlan, buildSoundtrackPlan, resolveVideoCodec } from '@/lib/toolbox/convert/ffmpeg-args';
import {
  TARGETS,
  defaultTarget,
  detectKind,
  engineFor,
  outputFileName,
  targetsFor,
} from '@/lib/toolbox/convert/formats';
import { encodeBmp, encodeIco, targetSize } from '@/lib/toolbox/convert/image-encode';
import { DEFAULT_SETTINGS, formatClock, parseConvertSettings, parseTime, type ConvertSettings } from '@/lib/toolbox/convert/settings';

const withSettings = (patch: (s: ConvertSettings) => void): ConvertSettings => {
  const s = structuredClone(DEFAULT_SETTINGS);
  patch(s);
  return s;
};

describe('file kinds and targets', () => {
  it('reads a kind from the extension first, then the MIME type', () => {
    expect(detectKind('Clip.MOV')).toBe('video');
    expect(detectKind('song.flac')).toBe('audio');
    expect(detectKind('cat.gif')).toBe('animation');
    expect(detectKind('IMG_0001.HEIC')).toBe('image');
    expect(detectKind('config.yml')).toBe('data');
    expect(detectKind('noext', 'audio/x-whatever')).toBe('audio');
    expect(detectKind('report.docx', 'application/vnd.openxmlformats')).toBeNull();
  });

  it('crosses kinds only where it makes sense', () => {
    expect(targetsFor('video')).toEqual(expect.arrayContaining(['mp4', 'gif', 'mp3', 'frames-png', 'frame']));
    expect(targetsFor('animation')).toEqual(expect.arrayContaining(['mp4', 'webp-anim', 'frames-png']));
    expect(targetsFor('animation')).not.toContain('mp3');
    expect(targetsFor('audio').every((id) => TARGETS[id].output === 'audio')).toBe(true);
    expect(targetsFor('image').every((id) => TARGETS[id].output === 'image')).toBe(true);
    expect(targetsFor('data')).toEqual(['json', 'yaml', 'toml', 'csv']);
  });

  it('starts a file on a change of format, preferring the last choice for its kind', () => {
    expect(defaultTarget('video', 'a.mov')).toBe('mp4');
    expect(defaultTarget('video', 'a.mp4')).toBe('webm');
    expect(defaultTarget('video', 'a.mov', 'mp3')).toBe('mp3');
    expect(defaultTarget('video', 'a.mp3', 'mp3')).toBe('mp4');
    expect(defaultTarget('audio', 'a.wav')).toBe('mp3');
    expect(defaultTarget('image', 'IMG.heic')).toBe('jpg');
    expect(defaultTarget('image', 'a.png')).toBe('jpg');
    expect(defaultTarget('image', 'a.webp')).toBe('png');
    expect(defaultTarget('animation', 'a.gif')).toBe('mp4');
    expect(defaultTarget('data', 'a.json')).toBe('yaml');
    // A remembered choice from another kind does not leak in.
    expect(defaultTarget('audio', 'a.wav', 'mp4')).toBe('mp3');
  });

  it('uses the canvas for pictures and ffmpeg for time-based media', () => {
    expect(engineFor('image', 'webp')).toBe('canvas');
    expect(engineFor('image', 'gif-still')).toBe('ffmpeg');
    expect(engineFor('video', 'mp3')).toBe('ffmpeg');
    expect(engineFor('data', 'yaml')).toBe('data');
  });

  it('names the output after the input, and never the same name as it', () => {
    expect(outputFileName('holiday.mov', 'mp4')).toBe('holiday.mp4');
    expect(outputFileName('holiday.mp4', 'mp4')).toBe('holiday-converted.mp4');
    expect(outputFileName('holiday.mp4', 'frames-jpg')).toBe('holiday-frames.zip');
    expect(outputFileName('holiday.mp4', 'frame')).toBe('holiday-frame.png');
    expect(outputFileName('my.cat.gif', 'webp-anim')).toBe('my.cat.webp');
  });
});

describe('ffmpeg plans', () => {
  it('makes a small, widely playable MP4 by default', () => {
    const plan = buildFfmpegPlan('video', 'mov', 'mp4', DEFAULT_SETTINGS);
    expect(plan.inputs).toEqual(['input.mov']);
    expect(plan.args).toEqual([
      '-i', 'input.mov',
      '-map', '0:v:0', '-map', '0:a:0?',
      '-vf', 'scale=trunc(iw/2)*2:trunc(ih/2)*2',
      '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '23',
      '-pix_fmt', 'yuv420p',
      '-c:a', 'aac', '-b:a', '128k',
      '-movflags', '+faststart',
      '-map_metadata', '-1',
      'output.mp4',
    ]);
    expect(plan.output).toEqual({ kind: 'file', name: 'output.mp4' });
  });

  it('applies the trim, size, frame rate and codec choices', () => {
    const s = withSettings((x) => {
      x.video.resolution = 720;
      x.video.fps = 30;
      x.video.quality = 'high';
      x.video.removeAudio = true;
      x.video.stripMetadata = false;
    });
    const plan = buildFfmpegPlan('video', 'mkv', 'mp4', s, { trim: { start: 5, end: 15 } });
    expect(plan.args.slice(0, 6)).toEqual(['-ss', '5', '-i', 'input.mkv', '-t', '10']);
    expect(plan.span).toBe(10);
    expect(plan.args).toContain("fps=30,scale='if(gt(iw,ih),-2,min(720,iw))':'if(gt(iw,ih),min(720,ih),-2)',scale=trunc(iw/2)*2:trunc(ih/2)*2");
    expect(plan.args).toEqual(expect.arrayContaining(['-c:v', 'libx264', '-crf', '18', '-an']));
    expect(plan.args).not.toContain('0:a:0?');
    expect(plan.args).not.toContain('-map_metadata');
  });

  it('writes WebM as VP8 and Opus (VP9 crashed the tab), and can copy the streams', () => {
    expect(resolveVideoCodec('webm', 'h264')).toBe('vp8');
    expect(resolveVideoCodec('webm', 'auto')).toBe('vp8');
    expect(resolveVideoCodec('avi', 'auto')).toBe('mpeg4');
    expect(resolveVideoCodec('mkv', 'vp8')).toBe('vp8');
    expect(resolveVideoCodec('mp4', 'vp8')).toBe('h264');
    const webm = buildFfmpegPlan('video', 'mp4', 'webm', DEFAULT_SETTINGS).args;
    expect(webm).toEqual(expect.arrayContaining(['libvpx', '-deadline', 'realtime', '-cpu-used', '-5', 'libopus', '-ar', '48000']));
    expect(webm.join(' ')).not.toMatch(/vp9/);
    const copy = buildFfmpegPlan('video', 'mkv', 'mp4', withSettings((x) => (x.video.codec = 'copy'))).args;
    expect(copy).toEqual(expect.arrayContaining(['-c', 'copy']));
    expect(copy).not.toContain('-vf');
  });

  it('turns a GIF into a video without asking for sound it does not have', () => {
    const args = buildFfmpegPlan('animation', 'gif', 'mp4', DEFAULT_SETTINGS).args;
    expect(args).not.toContain('0:a:0?');
    expect(args).toContain('-an');
    expect(args).toContain('yuv420p');
  });

  it('extracts the sound from a video', () => {
    const args = buildFfmpegPlan('video', 'mp4', 'mp3', DEFAULT_SETTINGS).args;
    expect(args).toEqual(['-i', 'input.mp4', '-vn', '-map', '0:a:0', '-c:a', 'libmp3lame', '-b:a', '192k', '-id3v2_version', '3', 'output.mp3']);
    const flac = buildFfmpegPlan('audio', 'wav', 'flac', withSettings((x) => {
      x.audio.bitDepth = 24;
      x.audio.normalize = true;
      x.audio.channels = 'mono';
    })).args;
    expect(flac).toEqual(expect.arrayContaining(['flac', 's32', 'loudnorm=I=-16:TP=-1.5:LRA=11', '-ar', '48000', '-ac', '1']));
    const opus = buildFfmpegPlan('audio', 'wav', 'opus', withSettings((x) => {
      x.audio.sampleRate = 44100;
      x.audio.channels = 'stereo';
    })).args;
    // Opus is 48 kHz whatever was asked, and libopus refuses 5.1(side) and other layouts unless they are converted.
    expect(opus).toEqual(expect.arrayContaining(['-c:a', 'libopus', '-ar', '48000', '-ac', '2']));
    expect(opus[opus.indexOf('-af') + 1]).toContain('aformat=channel_layouts=mono|stereo|');
    expect(opus).not.toContain('44100');
  });

  it('makes a GIF with its own palette, and a frame sequence capped in length', () => {
    const gif = buildFfmpegPlan('video', 'mp4', 'gif', DEFAULT_SETTINGS).args;
    const filter = gif[gif.indexOf('-filter_complex') + 1];
    expect(filter).toBe(
      "[0:v]fps=12,scale='min(480,iw)':-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=256:stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle",
    );
    expect(gif.slice(-3)).toEqual(['-loop', '0', 'output.gif']);
    const frames = buildFfmpegPlan('video', 'mp4', 'frames-jpg', DEFAULT_SETTINGS);
    expect(frames.args).toEqual(['-i', 'input.mp4', '-vf', 'fps=1', '-frames:v', '500', '-q:v', '2', 'frame_%05d.jpg']);
    expect(frames.output).toEqual({ kind: 'sequence', prefix: 'frame_', ext: 'jpg' });
    const all = buildFfmpegPlan('animation', 'gif', 'frames-png', withSettings((x) => (x.frames.fps = 0))).args;
    expect(all).toEqual(expect.arrayContaining(['-fps_mode', 'passthrough']));
  });

  it('cuts without re-encoding when asked, and fits a size with bitrates', () => {
    const fast = buildFfmpegPlan('video', 'mp4', 'mp4', DEFAULT_SETTINGS, { trim: { start: 2, end: null }, fastCut: true }).args;
    expect(fast.slice(0, 4)).toEqual(['-ss', '2', '-i', 'input.mp4']);
    expect(fast).toEqual(expect.arrayContaining(['-c', 'copy', '-avoid_negative_ts', 'make_zero']));
    const audioCut = buildFfmpegPlan('audio', 'mp3', 'mp3', DEFAULT_SETTINGS, { trim: { start: null, end: 30 }, fastCut: true }).args;
    expect(audioCut).toEqual(['-i', 'input.mp3', '-t', '30', '-vn', '-map', '0:a:0', '-c:a', 'copy', '-avoid_negative_ts', 'make_zero', 'input.mp3'.replace('input', 'output')]);
    const fit = buildFfmpegPlan('video', 'mov', 'mp4', DEFAULT_SETTINGS, { videoKbps: 900.4, audioKbps: 64 }).args;
    expect(fit).toEqual(expect.arrayContaining(['-b:v', '900k', '-maxrate', '900k', '-bufsize', '1800k', '-b:a', '64k']));
    expect(fit).not.toContain('-crf');
    const song = buildFfmpegPlan('audio', 'wav', 'ogg', DEFAULT_SETTINGS, { audioKbps: 80 }).args;
    expect(song).toEqual(expect.arrayContaining(['libvorbis', '-b:a', '80k']));
    const small = buildFfmpegPlan('video', 'mp4', 'gif', DEFAULT_SETTINGS, { animation: { width: 320, fps: 8 } }).args;
    expect(small.join(' ')).toContain("fps=8,scale='min(320,iw)'");
  });

  it('takes a single frame at the chosen time', () => {
    const plan = buildFfmpegPlan('video', 'mp4', 'frame', withSettings((x) => (x.frames.at = 2.5)));
    expect(plan.args).toEqual(['-ss', '2.5', '-i', 'input.mp4', '-frames:v', '1', 'output.png']);
  });

  it('crops every frame before anything else, with even sides, and never on a fast cut', () => {
    const crop = { x: 0.1, y: 0.2, w: 0.5, h: 0.25 };
    const filter = 'crop=max(2\\,trunc(iw*0.5/2)*2):max(2\\,trunc(ih*0.25/2)*2):trunc(iw*0.1):trunc(ih*0.2)';
    expect(cropFilter(crop)).toBe(filter);
    expect(cropFilter(null)).toBeNull();
    expect(cropFilter(FULL_CROP)).toBeNull();
    const video = buildFfmpegPlan('video', 'mov', 'mp4', DEFAULT_SETTINGS, { crop }).args;
    expect(video[video.indexOf('-vf') + 1]).toBe(`${filter},scale=trunc(iw/2)*2:trunc(ih/2)*2`);
    const gif = buildFfmpegPlan('animation', 'gif', 'gif', DEFAULT_SETTINGS, { crop }).args;
    expect(gif[gif.indexOf('-filter_complex') + 1]).toMatch(new RegExp(`^\\[0:v\\]${filter.replace(/[\\()*.]/g, '\\$&')},fps=12,`));
    const frames = buildFfmpegPlan('video', 'mp4', 'frames-png', DEFAULT_SETTINGS, { crop }).args;
    expect(frames[frames.indexOf('-vf') + 1]).toBe(`${filter},fps=1`);
    const still = buildFfmpegPlan('video', 'mp4', 'frame', DEFAULT_SETTINGS, { crop }).args;
    expect(still).toEqual(['-i', 'input.mp4', '-vf', filter, '-frames:v', '1', 'output.png']);
    const fast = buildFfmpegPlan('video', 'mp4', 'mp4', DEFAULT_SETTINGS, { crop, fastCut: true }).args;
    expect(fast.join(' ')).not.toContain('crop=');
  });

  it('combines pictures into an animation at the chosen pace', () => {
    const plan = buildCombinePlan(3, 'gif', DEFAULT_SETTINGS);
    expect(plan.inputs).toEqual(['frame_00001.png', 'frame_00002.png', 'frame_00003.png']);
    expect(plan.args.slice(0, 4)).toEqual(['-framerate', '2', '-i', 'frame_%05d.png']);
    expect(plan.args[plan.args.indexOf('-filter_complex') + 1]).toMatch(/^\[0:v\]null,split/);
    const mp4 = buildCombinePlan(3, 'mp4', DEFAULT_SETTINGS).args;
    expect(mp4).toEqual(expect.arrayContaining(['libx264', '-an', '-r', '30']));
  });

  it('shows pictures over the chosen part of a sound, for exactly its length', () => {
    const cut = { start: 12.5, seconds: 10, fadeOut: true };
    const plan = buildSoundtrackPlan(3, 'mp3', cut, 'mp4', { ...DEFAULT_SETTINGS, video: { ...DEFAULT_SETTINGS.video, removeAudio: true, codec: 'copy' } });
    expect(plan.inputs).toEqual(['frame_00001.png', 'frame_00002.png', 'frame_00003.png', 'sound.mp3']);
    expect(plan.span).toBe(10);
    expect(plan.args.slice(0, 10)).toEqual(['-framerate', '3000/10000', '-i', 'frame_%05d.png', '-ss', '12.5', '-t', '10', '-i', 'sound.mp3']);
    // The sound is the second input's, and settings that would drop or copy it do not apply.
    expect(plan.args.join(' ')).toContain('-map 0:v:0 -map 1:a:0');
    expect(plan.args).toEqual(expect.arrayContaining(['libx264', 'aac', 'afade=t=out:st=8.5:d=1.5']));
    expect(plan.args.slice(-3)).toEqual(['-t', '10', 'output.mp4']);
    const webm = buildSoundtrackPlan(1, 'm4a', { start: 0, seconds: 2, fadeOut: true }, 'webm', DEFAULT_SETTINGS).args;
    expect(webm[webm.indexOf('-af') + 1]).toMatch(/^afade=t=out:st=1:d=1,aformat=/);
    expect(webm).not.toContain('-ss');
  });

  it('never writes an input name ffmpeg could read as an option or a path', () => {
    expect(buildFfmpegPlan('video', '../x', 'mp4', DEFAULT_SETTINGS).inputs).toEqual(['input.bin']);
  });
});

describe('settings', () => {
  it('reads a stored copy field by field and never remembers a trim', () => {
    const s = parseConvertSettings({
      video: { quality: 'high', resolution: 721, codec: 'h265', crf: 99, speed: 'slow' },
      audio: { bitrate: 320, channels: 'surround' },
      image: { background: 'red', icoSizes: [256, 16, 16, 17] },
    });
    expect(s.video.quality).toBe('high');
    expect(s.video.resolution).toBe(0);
    // H.265 was offered once and never finished in this build: a stored choice of it reads as the default.
    expect(s.video.codec).toBe('auto');
    expect(s.video.speed).toBe('slow');
    expect(s.video.crf).toBeNull();
    expect(s.audio.bitrate).toBe(320);
    expect(s.audio.channels).toBe('original');
    expect(s.image.background).toBe('#ffffff');
    expect(s.image.icoSizes).toEqual([16, 256]);
    expect(parseConvertSettings('junk')).toEqual(DEFAULT_SETTINGS);
  });

  it('reads times as seconds and writes them back as a clock', () => {
    expect(parseTime('')).toBeNull();
    expect(parseTime('90')).toBe(90);
    expect(parseTime('1:30')).toBe(90);
    expect(parseTime('01:02:03.5')).toBe(3723.5);
    expect(parseTime('1:2:3:4')).toBeNaN();
    expect(parseTime('soon')).toBeNaN();
    expect(formatClock(59.6)).toBe('1:00');
    expect(formatClock(3723)).toBe('1:02:03');
  });
});

describe('pictures', () => {
  it('sizes a picture without enlarging it unless asked', () => {
    expect(targetSize({ width: 4000, height: 3000 }, { maxSide: 1920, width: 0, height: 0 })).toEqual({ width: 1920, height: 1440 });
    expect(targetSize({ width: 800, height: 600 }, { maxSide: 1920, width: 0, height: 0 })).toEqual({ width: 800, height: 600 });
    expect(targetSize({ width: 800, height: 600 }, { maxSide: 0, width: 1600, height: 0 })).toEqual({ width: 1600, height: 1200 });
    expect(targetSize({ width: 800, height: 600 }, { maxSide: 0, width: 100, height: 100 })).toEqual({ width: 100, height: 100 });
  });

  it('writes a BMP with padded rows, bottom row first, over the background', () => {
    // 1×2: a transparent top pixel and an opaque red bottom one.
    const bmp = encodeBmp(new Uint8ClampedArray([0, 0, 0, 0, 255, 0, 0, 255]), 1, 2, [0, 0, 255]);
    expect(bmp.length).toBe(54 + 4 * 2);
    expect(String.fromCharCode(bmp[0]!, bmp[1]!)).toBe('BM');
    expect([...bmp.slice(54, 57)]).toEqual([0, 0, 255]); // bottom row: red, as BGR
    expect([...bmp.slice(58, 61)]).toEqual([255, 0, 0]); // top row: the blue background, as BGR
  });

  it('writes an ICO directory that points at each PNG', () => {
    const ico = encodeIco([
      { size: 16, png: new Uint8Array([1, 2, 3]) },
      { size: 256, png: new Uint8Array([4, 5]) },
    ]);
    const view = new DataView(ico.buffer);
    expect(view.getUint16(4, true)).toBe(2);
    expect(ico[6]).toBe(16);
    expect(ico[22]).toBe(0);
    expect(view.getUint32(6 + 12, true)).toBe(38);
    expect([...ico.slice(38)]).toEqual([1, 2, 3, 4, 5]);
  });
});

describe('data files', () => {
  const data = DEFAULT_SETTINGS.data;

  it('converts between JSON, YAML and TOML', () => {
    expect(convertDataText('{"a":1,"b":[true]}', 'x.json', 'yaml', data)).toEqual({ ok: true, text: 'a: 1\nb:\n  - true\n' });
    const toml = convertDataText('a: 1\n', 'x.yml', 'toml', data);
    expect(toml.ok && toml.text.trim()).toBe('a = 1');
    expect(convertDataText('[1]', 'x.json', 'toml', data)).toEqual({ ok: false, reason: 'toml-root' });
    expect(convertDataText('{', 'x.json', 'yaml', data)).toMatchObject({ ok: false, reason: 'parse' });
  });

  it('reads and writes CSV, with types and a wrapped list', () => {
    expect(convertDataText('name;age\nAda;36\n', 'p.csv', 'json', data)).toEqual({
      ok: true,
      text: '[\n  {\n    "name": "Ada",\n    "age": 36\n  }\n]\n',
    });
    expect(convertDataText('{"people":[{"n":"A"},{"n":"B"}]}', 'p.json', 'csv', data)).toEqual({ ok: true, text: 'n\r\nA\r\nB' });
    expect(convertDataText('{"a":1}', 'p.json', 'csv', data)).toEqual({ ok: false, reason: 'csv-shape' });
    expect(convertDataText('{"a":1}', 'p.json', 'json', { ...data, indent: 0 })).toEqual({ ok: true, text: '{"a":1}' });
  });

  it('keeps a spreadsheet from running a formula from the data, and leaves numbers alone', () => {
    expect(guardCell('=HYPERLINK("http://x")')).toBe(`'=HYPERLINK("http://x")`);
    expect(guardCell('@SUM(A1)')).toBe(`'@SUM(A1)`);
    expect(guardCell('+cmd')).toBe(`'+cmd`);
    expect(guardCell('\t=1')).toBe(`'\t=1`);
    expect(guardCell('-5')).toBe('-5');
    expect(guardCell('+1.5e3')).toBe('+1.5e3');
    expect(guardCell('plain')).toBe('plain');
    const json = '[{"a":"=1+1","b":-2}]';
    expect(convertDataText(json, 'p.json', 'csv', data)).toEqual({ ok: true, text: `a,b\r\n'=1+1,-2` });
    expect(convertDataText(json, 'p.json', 'csv', { ...data, csvGuard: false })).toEqual({ ok: true, text: 'a,b\r\n=1+1,-2' });
  });
});

describe('fitting a size', () => {
  it('splits a budget between picture and sound, and refuses one too small to watch', () => {
    // 10 MB over 60 s is 1333 kbps; less 4% is just under 1280.
    expect(fitVideoBitrates(10_000_000, 60, 128, true)).toEqual({ videoKbps: 1151, audioKbps: 128 });
    expect(fitVideoBitrates(10_000_000, 60, 128, false)).toEqual({ videoKbps: 1279, audioKbps: 0 });
    // A tight budget gives the sound a sixth.
    expect(fitVideoBitrates(1_000_000, 60, 128, true)).toEqual({ videoKbps: 104, audioKbps: 24 });
    expect(fitVideoBitrates(100_000, 60, 128, true)).toBeNull();
    expect(fitAudioBitrate(5_000_000, 180)).toBe(213);
    expect(fitAudioBitrate(50_000_000, 180)).toBe(320);
    expect(fitAudioBitrate(100_000, 600)).toBeNull();
    expect(retryFactor(12_000_000, 10_000_000)).toBeCloseTo(0.767, 3);
  });

  it('walks a GIF down in width, frame rate and colours', () => {
    const base = DEFAULT_SETTINGS.animation;
    expect(animationStep(base, 1280, 0)).toEqual({});
    expect(animationStep(base, 1280, 1)).toEqual({ width: 360, fps: 10, colors: 256, quality: 60 });
    expect(animationStep(base, 1280, 3)).toMatchObject({ width: 202, colors: 64 });
    expect(animationStep(base, 200, 1)).toMatchObject({ width: 150 });
  });

  it('keeps a file in its own format when that can shrink, else the nearest that can', () => {
    expect(compressTarget('video', 'a.mov')).toBe('mov');
    expect(compressTarget('video', 'a.avi')).toBe('mp4');
    expect(compressTarget('audio', 'a.flac')).toBe('mp3');
    expect(compressTarget('audio', 'a.opus')).toBe('opus');
    expect(compressTarget('image', 'a.bmp')).toBe('jpg');
    expect(compressTarget('image', 'a.webp')).toBe('webp');
    expect(compressTarget('animation', 'a.gif')).toBe('gif');
    expect(sameFormatTarget('video', 'a.wmv')).toBeNull();
    expect(sameFormatTarget('audio', 'a.wav')).toBe('wav');
  });

  it('reads sizes as people write them', () => {
    expect(parseSize('8')).toBe(8_000_000);
    expect(parseSize('8 MB')).toBe(8_000_000);
    expect(parseSize('750kb')).toBe(750_000);
    expect(parseSize('1.5 GB')).toBe(1_500_000_000);
    expect(parseSize('0')).toBeNull();
    expect(parseSize('big')).toBeNull();
  });
});

describe('archives', () => {
  const text = new TextEncoder().encode('hello hello hello hello hello hello');

  it('bundles files into one ZIP with distinct names, each round-tripping', () => {
    const [zip] = buildArchive([{ name: 'a.txt', data: text }, { name: 'a.txt', data: text }, { name: 'x/y.txt', data: text }], 'zip', 9);
    expect(zip!.name).toBe('archive.zip');
    const files = unzipSync(zip!.data);
    expect(Object.keys(files)).toEqual(['a.txt', 'a (2).txt', 'x_y.txt']);
    expect(new TextDecoder().decode(files['a (2).txt'])).toBe('hello hello hello hello hello hello');
  });

  it('compresses each file on its own with GZIP, zlib or raw Deflate', () => {
    const [gz] = buildArchive([{ name: 'a.txt', data: text }], 'gzip', 6);
    expect(gz!.name).toBe('a.txt.gz');
    expect(new TextDecoder().decode(gunzipSync(gz!.data))).toBe('hello hello hello hello hello hello');
    expect(gz!.data.length).toBeLessThan(text.length);
    expect(new TextDecoder().decode(unzlibSync(buildArchive([{ name: 'a', data: text }], 'zlib', 6)[0]!.data))).toContain('hello');
    expect(new TextDecoder().decode(inflateSync(buildArchive([{ name: 'a', data: text }], 'deflate', 1)[0]!.data))).toContain('hello');
    expect(uniqueName('b', new Set(['b']))).toBe('b (2)');
  });

  it('writes entry names that cannot climb out of the folder or upset a file system', () => {
    expect(safeEntryName('../../etc/passwd')).toBe('.._.._etc_passwd');
    expect(safeEntryName('..')).toBe('file');
    expect(safeEntryName('  ')).toBe('file');
    expect(safeEntryName('C:\\a\u0000b\nc.txt')).toBe('C__abc.txt');
    expect(safeEntryName('a<b>|?.png')).toBe('a_b___.png');
    const long = safeEntryName(`${'x'.repeat(300)}.jpeg`);
    expect(long).toHaveLength(200);
    expect(long.endsWith('.jpeg')).toBe(true);
    const [zip] = buildArchive([{ name: '../evil.txt', data: text }, { name: '.', data: text }], 'zip', 1);
    expect(Object.keys(unzipSync(zip!.data))).toEqual(['.._evil.txt', 'file']);
    expect(buildArchive([{ name: 'a/b.txt', data: text }], 'gzip', 1)[0]!.name).toBe('a_b.txt.gz');
  });
});

describe('crop', () => {
  it('holds a crop inside the frame and no smaller than a grabbable box', () => {
    expect(clampCrop({ x: 0.9, y: -0.2, w: 0.5, h: 0.001 })).toEqual({ x: 0.5, y: 0, w: 0.5, h: 0.02 });
    expect(isFullCrop(null)).toBe(true);
    expect(isFullCrop({ x: 0, y: 0, w: 0.99, h: 1 })).toBe(false);
  });

  it('fits a shape in pixels, not in fractions', () => {
    // A 1600 × 900 frame cropped square: 900 px wide is 0.5625 of the width.
    const square = fitAspect(FULL_CROP, 1, 16 / 9);
    expect(square).toEqual({ x: 0.2188, y: 0, w: 0.5625, h: 1 });
    expect(cropPixels(square, 1600, 900)).toEqual({ x: 350, y: 0, width: 900, height: 900 });
  });

  it('drags a corner against the opposite one, and moves without resizing', () => {
    const start = { x: 0.25, y: 0.25, w: 0.5, h: 0.5 };
    expect(dragCrop(start, 'se', 0.1, 0.05)).toEqual({ x: 0.25, y: 0.25, w: 0.6, h: 0.55 });
    expect(dragCrop(start, 'nw', -0.5, -0.5)).toEqual({ x: 0, y: 0, w: 0.75, h: 0.75 });
    expect(dragCrop(start, 'move', 0.5, 0)).toEqual({ x: 0.5, y: 0.25, w: 0.5, h: 0.5 });
    // Held square on a square frame: the larger move leads.
    expect(dragCrop(start, 'se', 0.2, 0.05, 1, 1)).toEqual({ x: 0.25, y: 0.25, w: 0.7, h: 0.7 });
  });

  it('never cuts outside the frame or to nothing', () => {
    expect(cropPixels({ x: 0.999, y: 0.999, w: 0.02, h: 0.02 }, 10, 10)).toEqual({ x: 9, y: 9, width: 1, height: 1 });
  });
});
