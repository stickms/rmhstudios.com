import { runInNewContext } from 'node:vm';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
import type { DownloadError } from '@/lib/toolbox/convert/download';
import { buildJoinPlan } from '@/lib/toolbox/convert/ffmpeg-args';
import { groupOf, jobFor, NEW_OPTIONS } from '@/lib/toolbox/social/item-options';
import { findSocialLinks, parseSocialLink } from '@/lib/toolbox/social/links';
import { fetchPost } from '@/lib/toolbox/social/resolve.server';
import { containersFor, readJoinAddress, soundAddress } from '@/lib/toolbox/social/streams';
import { YouTubeError, pickStreams, playerRequest, readPlayer } from '@/lib/toolbox/social/youtube';
import { bookmarklet, connectTab, fetchTrack, readTabHash, type TabReply } from '@/lib/toolbox/social/youtube-tab';

const ID = 'dQw4w9WgXcQ';
const media = (itag: number, expire = 4_000_000_000) => `https://rr1.googlevideo.com/videoplayback?expire=${expire}&itag=${itag}`;
const picture = (itag: number, codec: string, height: number, qualityLabel = `${height}p`, more = {}) => ({
  url: media(itag),
  mimeType: `video/${codec.startsWith('vp') ? 'webm' : 'mp4'}; codecs="${codec}"`,
  width: (height * 16) / 9,
  height,
  qualityLabel,
  contentLength: String(height * 1000),
  ...more,
});
const sound = (itag: number, codec: string, averageBitrate: number, more = {}) => ({
  url: media(itag),
  mimeType: `audio/${codec === 'opus' ? 'webm' : 'mp4'}; codecs="${codec}"`,
  averageBitrate,
  audioChannels: 2,
  contentLength: String(averageBitrate),
  ...more,
});
const FORMATS = [
  picture(137, 'avc1.640028', 1080),
  picture(313, 'vp9', 2160),
  picture(401, 'av01.0.12M.08', 2160),
  picture(303, 'vp9', 1080, '1080p60'),
  sound(139, 'mp4a.40.5', 48_000),
  sound(140, 'mp4a.40.2', 129_000),
  sound(251, 'opus', 136_000),
];
const answer = (adaptiveFormats: object[] = FORMATS, more: object = {}) => ({
  playabilityStatus: { status: 'OK' },
  videoDetails: { videoId: ID, title: 'A song', author: 'A singer', lengthSeconds: '213', thumbnail: { thumbnails: [{ url: 'https://i.ytimg.com/a.jpg' }] } },
  streamingData: { adaptiveFormats },
  ...more,
});
const itemOf = (formats?: object[]) => readPlayer(answer(formats), ID).items[0]!;
const keyOf = (item: ReturnType<typeof itemOf>, itag: number) => [...item.streams!.video, ...item.streams!.audio].find((s) => s.url === media(itag))!.key;
const itags = (address: string) => {
  const { video, audio, container } = readJoinAddress(address)!;
  return [video?.url, audio?.url].map((url) => url?.split('itag=')[1] ?? null).concat(container);
};

describe('YouTube links', () => {
  it('reads every form of a video link, and only those', () => {
    for (const link of [
      `https://www.youtube.com/watch?v=${ID}&list=PL123&t=4s`,
      `https://m.youtube.com/watch?app=desktop&v=${ID}`,
      `https://music.youtube.com/watch?v=${ID}&si=x`,
      `youtu.be/${ID}?si=abc`,
      `https://www.youtube.com/shorts/${ID}`,
      `https://www.youtube.com/live/${ID}?feature=share`,
      `https://www.youtube-nocookie.com/embed/${ID}`,
    ]) {
      expect(parseSocialLink(link), link).toEqual({ platform: 'youtube', id: ID, url: `https://www.youtube.com/watch?v=${ID}` });
    }
    expect(findSocialLinks('https://www.youtube.com/@RickAstleyYT https://www.youtube.com/playlist?list=PL1 https://youtu.be/short').unsupported).toHaveLength(3);
    expect(parseSocialLink(`https://youtube.com.evil.com/watch?v=${ID}`)).toBeNull();
  });

  it('is never looked up by this server', async () => {
    const fetcher = vi.fn();
    await expect(fetchPost(parseSocialLink(`youtu.be/${ID}`)!, fetcher)).rejects.toMatchObject({ reason: 'unsupported' });
    expect(fetcher).not.toHaveBeenCalled();
  });
});

describe('readPlayer', () => {
  it('lists the tracks and starts on the ones that play anywhere', () => {
    const item = itemOf();
    expect(item.streams!.video.map((v) => `${v.label} ${v.codec}`)).toEqual(['2160p vp9', '2160p av1', '1080p60 vp9', '1080p h264']);
    expect(item.streams!.audio.map((a) => `${a.codec} ${a.bitrate}`)).toEqual(['opus 136000', 'aac 129000', 'aac 48000']);
    expect(itags(item.sources[0]!.url)).toEqual(['137', '140', 'mp4']);
    expect(item.sources[0]).toMatchObject({ width: 1920, height: 1080, bytes: 1_080_000 + 129_000 });
  });

  it('leaves out tracks that cannot be saved: protected, without an address, or an adjusted copy', () => {
    const item = itemOf([
      FORMATS[0]!,
      picture(1, 'avc1', 720, '720p', { url: undefined }),
      picture(2, 'avc1', 720, '720p', { drmFamilies: ['WIDEVINE'] }),
      picture(3, 'avc1', 720, '720p', { contentLength: undefined }),
      sound(4, 'ec-3', 384_000),
      sound(5, 'mp4a', 129_000, { isDrc: true }),
      sound(6, 'mp4a', 129_000, { isVb: true }),
    ]);
    expect(item.streams!.video).toHaveLength(1);
    expect(item.streams!.audio).toEqual([]);
    expect(itags(item.sources[0]!.url)).toEqual(['137', null, 'mp4']);
  });

  it('starts on the main language, not on a louder dub', () => {
    const track = (displayName: string, audioIsDefault: boolean) => ({ audioTrack: { displayName, audioIsDefault } });
    const item = itemOf([FORMATS[0]!, sound(1, 'mp4a', 200_000, track('Deutsch', false)), sound(2, 'opus', 130_000, track('English', true)), sound(3, 'mp4a', 120_000, track('English', true))]);
    expect(itags(item.sources[0]!.url)[1]).toBe('3');
  });

  it('says why a video cannot be had', () => {
    const reason = (body: unknown) => {
      try {
        readPlayer(body, ID);
      } catch (err) {
        return (err as YouTubeError).reason;
      }
      return 'none';
    };
    const status = (s: string, why = '') => reason({ playabilityStatus: { status: s, reason: why } });
    expect(status('LOGIN_REQUIRED', 'Sign in to confirm you’re not a bot')).toBe('check');
    expect(status('LOGIN_REQUIRED', 'Sign in to confirm your age')).toBe('private');
    expect(status('ERROR', 'Video unavailable')).toBe('withheld');
    expect(status('LIVE_STREAM_OFFLINE')).toBe('live');
    expect(reason(null)).toBe('refused');
    expect(reason(answer([]))).toBe('refused');
    // Another video in place of the one asked for.
    expect(reason(answer(FORMATS, { videoDetails: { videoId: 'aaaaaaaaaaa' } }))).toBe('refused');
  });
});

describe('pickStreams', () => {
  it('keeps the container able to hold what is picked', () => {
    let item = itemOf();
    item = pickStreams(item, { video: keyOf(item, 313) });
    expect(itags(item.sources[0]!.url)).toEqual(['313', '140', 'mp4']);
    item = pickStreams(item, { audio: keyOf(item, 251), container: 'webm' });
    expect(itags(item.sources[0]!.url)).toEqual(['313', '251', 'webm']);
    // H.264 does not go into a WebM. The visitor's choice comes back as soon as it fits again.
    item = pickStreams(item, { video: keyOf(item, 137) });
    expect(itags(item.sources[0]!.url)).toEqual(['137', '251', 'mkv']);
    expect(itags(pickStreams(item, { video: keyOf(item, 313) }).sources[0]!.url)[2]).toBe('webm');
    expect(containersFor('h264', 'opus')).not.toContain('webm');
  });

  it('goes back to the usual container after passing through a pair that needed another', () => {
    let item = itemOf();
    item = pickStreams(item, { audio: keyOf(item, 251) });
    expect(itags(item.sources[0]!.url)[2]).toBe('mkv');
    item = pickStreams(item, { audio: null });
    expect(itags(item.sources[0]!.url)).toEqual(['137', null, 'mp4']);
  });

  it('always takes something, and makes sound alone a sound', () => {
    let item = pickStreams(itemOf(), { video: null });
    expect(itags(item.sources[0]!.url)).toEqual([null, '140', 'm4a']);
    expect(groupOf(item)).toBe('audio');
    expect(jobFor('audio', { name: 'a.m4a', size: 1 }, NEW_OPTIONS)).toBeNull();
    item = pickStreams(item, { audio: null });
    expect(itags(item.sources[0]!.url)[0]).not.toBeNull();
    expect(groupOf(item)).toBe('video');
    // The sound can still be put over pictures after it was left out.
    expect(itags(soundAddress(item.streams!)!)).toEqual([null, '251', 'opus']);
  });
});

describe('buildJoinPlan', () => {
  it('copies one track of each file, and takes either alone', () => {
    expect(buildJoinPlan('mp4', 'webm', 'mkv')).toMatchObject({
      inputs: ['picture.mp4', 'sound.webm'],
      args: ['-i', 'picture.mp4', '-i', 'sound.webm', '-map', '0:v:0', '-map', '1:a:0', '-c', 'copy', 'output.mkv'],
    });
    expect(buildJoinPlan(null, 'mp4', 'm4a').args).toEqual(['-i', 'sound.mp4', '-map', '0:a:0', '-c', 'copy', '-movflags', '+faststart', 'output.m4a']);
  });
});

/** The bookmark, pressed on `href`: what it opened, and a way to send it a message as `source` at `origin`. */
function press(href: string) {
  const url = new URL(href);
  const tab = { postMessage: vi.fn() };
  const open = vi.fn(() => tab);
  const fetched = vi.fn(async (_url: string, _init: RequestInit) => new Response('ok', { headers: { 'content-type': 'video/mp4' } }));
  let listener: ((e: object) => Promise<void>) | undefined;
  const page = {
    location: url,
    open,
    fetch: fetched,
    alert: vi.fn(),
    URL,
    URLSearchParams,
    performance: { timeOrigin: 7 },
    ytcfg: { get: () => 'visitor' },
    addEventListener: (_: string, l: typeof listener) => (listener = l),
    removeEventListener: vi.fn(),
  };
  runInNewContext(decodeURIComponent(bookmarklet('https://rmhstudios.com', 'Blocked').slice('javascript:'.length)), { ...page, window: page });
  const send = async (data: object, origin = 'https://rmhstudios.com', source: object = tab) => listener?.({ data, origin, source });
  return { open, tab, fetched, send, listening: () => listener !== undefined };
}

describe('the bookmark', () => {
  const page = `https://www.youtube.com/watch?v=${ID}&t=3`;

  it('opens the downloader with the video, and only links to it from YouTube', () => {
    const { open } = press(page);
    expect(open).toHaveBeenCalledWith(`https://rmhstudios.com/tools/downloader#youtube=www.youtube.com/${ID}`, 'rmh-downloader');
    expect(readTabHash(`#youtube=www.youtube.com/${ID}`)).toEqual({ origin: 'https://www.youtube.com', id: ID });
    expect(readTabHash('#youtube=evil.com/x')).toBeNull();
    expect(press(`https://www.youtube.com/shorts/${ID}`).open).toHaveBeenCalledWith(expect.stringContaining(ID), 'rmh-downloader');
    const elsewhere = press('https://youtube.com.evil.com/watch?v=x');
    expect(elsewhere.open).toHaveBeenCalledWith('https://rmhstudios.com/tools/downloader');
    expect(elsewhere.listening()).toBe(false);
    // Clicked on the page it is dragged from.
    expect(press('https://rmhstudios.com/tools/downloader').open).not.toHaveBeenCalled();
  });

  it('answers the tab it opened, at this site, and nobody else', async () => {
    const { send, tab } = press(page);
    await send({ rmh: 1 }, 'https://evil.com');
    await send({ rmh: 1 }, 'https://rmhstudios.com', {});
    expect(tab.postMessage).not.toHaveBeenCalled();
    await send({ rmh: 1 });
    expect(tab.postMessage).toHaveBeenCalledWith({ rmh: 1, page: 7, visitor: 'visitor' }, 'https://rmhstudios.com', undefined);
  });

  it('asks YouTube for a video and its files, without cookies, and for nothing else', async () => {
    const { send, tab, fetched } = press(page);
    for (const url of [
      'https://www.youtube.com/youtubei/v1/account/account_menu',
      'https://www.youtube.com/account',
      'https://accounts.google.com/youtubei/v1/player',
      'https://googlevideo.com.evil.com/videoplayback',
      'http://rr1.googlevideo.com/videoplayback',
      'https://rr1.googlevideo.com/other',
      '/youtubei/v1/player/../account/account_menu',
    ]) {
      await send({ rmh: 2, url });
      expect(tab.postMessage, url).toHaveBeenLastCalledWith({ rmh: 2, status: 0 }, 'https://rmhstudios.com', undefined);
    }
    expect(fetched).not.toHaveBeenCalled();
    const { url, body } = playerRequest(ID, 'visitor');
    await send({ rmh: 3, url, body });
    await send({ rmh: 4, url: media(137) });
    expect(fetched.mock.calls.map(([, init]) => init.credentials)).toEqual(['omit', 'omit']);
    expect(fetched.mock.calls[0]![1]).toMatchObject({ method: 'POST', body });
    expect(tab.postMessage).toHaveBeenLastCalledWith(expect.objectContaining({ rmh: 4, status: 200, type: 'video/mp4' }), 'https://rmhstudios.com', [expect.anything()]);
  });
});

describe('connectTab', () => {
  /** This page's window, and a YouTube tab that answers as `reply` says. */
  const link = (reply: (id: number) => object | null) => {
    vi.useFakeTimers();
    const page = new EventTarget();
    vi.stubGlobal('window', page);
    onTestFinished(() => {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    });
    const tab = {
      closed: false,
      postMessage: vi.fn(({ rmh }: { rmh: number }) => {
        const data = reply(rmh);
        if (data) page.dispatchEvent(Object.assign(new Event('message'), { data, source: tab, origin: 'https://www.youtube.com' }));
      }),
    };
    const onGone = vi.fn();
    return { tab, onGone, connected: connectTab(tab as unknown as Window, 'https://www.youtube.com', onGone) };
  };

  it('is null for a tab that never answers', async () => {
    const { connected, onGone } = link(() => null);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(await connected).toBeNull();
    expect(onGone).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('says once that a tab has closed, and refuses what is asked after', async () => {
    const { connected, tab, onGone } = link((rmh) => ({ rmh, page: 7, visitor: 'visitor' }));
    await vi.advanceTimersByTimeAsync(0);
    const youtube = await connected;
    expect(youtube).toMatchObject({ page: 7, visitor: 'visitor' });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(onGone).not.toHaveBeenCalled();
    tab.closed = true;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(onGone).toHaveBeenCalledOnce();
    await expect(youtube!.fetch(media(137))).rejects.toBeInstanceOf(YouTubeError);
  });
});

describe('fetchTrack', () => {
  const bytes = 9 * 1024 * 1024;
  const part = { url: media(137), bytes, ext: 'mp4' as const };
  const text = (s: string): TabReply => ({ status: 200, type: 'text/plain', data: new TextEncoder().encode(s).buffer as ArrayBuffer });
  /** A server that has each byte say which megabyte it is in. */
  const serve = (url: string): TabReply => {
    const [from, to] = /&range=(\d+)-(\d+)/.exec(url)!.slice(1).map(Number) as [number, number];
    return { status: 200, type: 'video/mp4', data: Uint8Array.from({ length: to - from + 1 }, (_, i) => (from + i) >> 20).buffer };
  };

  it('goes on to the server YouTube names, and puts the pieces in order', async () => {
    const asked: string[] = [];
    let got = 0;
    const blob = await fetchTrack(
      {
        fetch: async (url) => {
          asked.push(url);
          return url.includes('//rr1.') ? text(`https://rr2.googlevideo.com/videoplayback?itag=137&range=0-1&alr=yes`) : serve(url);
        },
      },
      part,
      { onBytes: (n) => (got += n) },
    );
    const data = new Uint8Array(await blob.arrayBuffer());
    expect([data.length, got]).toEqual([bytes, bytes]);
    expect([0, 4, 8].map((mb) => data[mb << 20])).toEqual([0, 4, 8]);
    expect(asked.filter((url) => url.includes('//rr1.'))).toHaveLength(1);
    expect(asked.every((url) => url.match(/range=/g)!.length === 1)).toBe(true);
  });

  it('tries a piece again, and gives up with the reason', async () => {
    vi.useFakeTimers();
    onTestFinished(() => void vi.useRealTimers());
    const finish = async <T,>(run: Promise<T>) => {
      const settled = run.then(
        (value) => value,
        (err: DownloadError) => err.reason,
      );
      await vi.runAllTimersAsync();
      return settled;
    };
    let failures = 1;
    const flaky = { fetch: async (url: string) => (failures-- > 0 ? { status: 0, type: '', data: new ArrayBuffer(0) } : serve(url)) };
    expect(await finish(fetchTrack(flaky, part))).toMatchObject({ size: bytes });
    const closed = { fetch: async () => ({ status: 403, type: 'text/plain', data: new ArrayBuffer(0) }) };
    expect(await finish(fetchTrack(closed, part))).toBe('connection');
    expect(await finish(fetchTrack(closed, { ...part, url: media(137, 1_000_000_000) }))).toBe('missing');
  });

  it('asks the first server again when the one it named refuses', async () => {
    let named = 0;
    const tab = {
      fetch: async (url: string) => {
        if (url.includes('//rr1.')) return text(`https://rr2.googlevideo.com/videoplayback?itag=137&try=${++named}`);
        return url.includes('try=1') ? { status: 403, type: 'text/plain', data: new ArrayBuffer(0) } : serve(url);
      },
    };
    expect((await fetchTrack(tab, part)).size).toBe(bytes);
    expect(named).toBe(2);
  });

  it('stops when told to', async () => {
    const stop = new AbortController();
    stop.abort();
    await expect(fetchTrack({ fetch: async (url) => serve(url) }, part, { signal: stop.signal })).rejects.toMatchObject({ reason: 'cancelled' });
  });
});
