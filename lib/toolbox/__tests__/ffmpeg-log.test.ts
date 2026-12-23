import { describe, expect, it } from 'vitest';
import { classifyFailure, clockToSeconds, logTail, parseProbe } from '@/lib/toolbox/convert/ffmpeg-log';

const BANNER = `Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'input.mp4':
  Metadata:
    major_brand     : isom
  Duration: 00:01:02.50, start: 0.000000, bitrate: 1200 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 1280x720 [SAR 1:1 DAR 16:9], 1000 kb/s, 30 fps
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 128 kb/s
At least one output file must be specified`;

const MP3_WITH_COVER = `Input #0, mp3, from 'input.mp3':
  Duration: 00:03:00.00, start: 0.025057, bitrate: 320 kb/s
  Stream #0:0: Audio: mp3, 44100 Hz, stereo, fltp, 320 kb/s
  Stream #0:1: Video: mjpeg (Baseline), yuvj420p(pc, bt470bg/unknown/unknown), 500x500 [SAR 1:1 DAR 1:1], 90k tbr, 90k tbn (attached pic)
Output #0, null, to 'pipe:':
  Stream #0:0: Video: wrapped_avframe, 640x480`;

describe('reading the ffmpeg log', () => {
  it('turns clock times into seconds', () => {
    expect(clockToSeconds('00:01:02.50')).toBe(62.5);
    expect(clockToSeconds('1:00:00')).toBe(3600);
    expect(clockToSeconds('N/A')).toBeNull();
  });

  it('reads the length, size and streams of the first input', () => {
    expect(parseProbe(BANNER)).toEqual({ duration: 62.5, width: 1280, height: 720, hasVideo: true, hasAudio: true, hdr: null });
  });

  it('does not take cover art for a video, or read the output streams', () => {
    expect(parseProbe(MP3_WITH_COVER)).toEqual({ duration: 180, width: null, height: null, hasVideo: false, hasAudio: true, hdr: null });
  });

  it('puts a failure into a reason the page can explain', () => {
    expect(classifyFailure("Stream map '0:a:0' matches no streams.")).toBe('no-audio');
    expect(classifyFailure("Stream map '0:v:0' matches no streams.")).toBe('no-video');
    // FFmpeg 9 leaves the stream out of that line and names it in the next.
    const missing = (stream: string) =>
      `Stream map '' matches no streams.\nTo ignore this, add a trailing '?' to the map.\nFailed to set value '${stream}' for option 'map': Invalid argument`;
    expect(classifyFailure(missing('0:a:0'))).toBe('no-audio');
    // Pictures over a sound take it from the second input.
    expect(classifyFailure(missing('1:a:0'))).toBe('no-audio');
    expect(classifyFailure(missing('0:v:0'))).toBe('no-video');
    expect(classifyFailure('Cannot enlarge memory arrays')).toBe('memory');
    expect(classifyFailure('Could not find tag for codec vp8 in stream #0, codec not currently supported in container')).toBe('copy-unsupported');
    expect(classifyFailure('input.mp4: Invalid data found when processing input')).toBe('unreadable');
    expect(classifyFailure('moov atom not found')).toBe('unreadable');
    expect(classifyFailure('Conversion failed!')).toBe('unknown');
  });
});

describe('the log shown on a failed row', () => {
  it('leaves out the banner every run prints and keeps the last lines', () => {
    const lines = [
      'ffmpeg version 5.1.4 Copyright (c) 2000-2023 the FFmpeg developers',
      '  built with emcc (Emscripten gcc/clang-like replacement)',
      '  configuration: --target-os=none --arch=x86_32',
      '  libavutil      57. 28.100 / 57. 28.100',
      '  libswresample   4.  7.100 /  4.  7.100',
      'in.mp4: Invalid data found when processing input',
    ];
    expect(logTail(lines)).toBe('in.mp4: Invalid data found when processing input');
    expect(logTail(['a', 'b', 'c'], 2)).toBe('b\nc');
  });
});
