import { beforeAll, describe, expect, it } from 'vitest';
import { findSocialLinks, parseSocialLink } from '@/lib/toolbox/social/links';
import { hasSound, mediaType } from '@/lib/toolbox/social/file-type';
import { MEDIA_TOKEN_MS, readMediaToken, signMedia } from '@/lib/toolbox/social/media-token.server';
import { SocialError, instagramPageCode, parseFxTweet, parseInstagramEmbed, parseTikTokPage } from '@/lib/toolbox/social/post';
import { NEW_OPTIONS, jobFor } from '@/lib/toolbox/social/item-options';
import { UPSTREAM_REFUSED, fetchPost, openMedia, signInstagramFiles, toWirePost, type Fetcher } from '@/lib/toolbox/social/resolve.server';

beforeAll(() => {
  process.env.BETTER_AUTH_SECRET ??= 'test-secret';
});

const reasonOf = (run: () => unknown) => {
  try {
    run();
  } catch (err) {
    return (err as SocialError).reason;
  }
  return 'none';
};

describe('findSocialLinks', () => {
  it('reads every form of a post link to its post', () => {
    const cases: [string, string, string][] = [
      ['https://x.com/SpaceX/status/1845442658397049011?s=20', 'x', '1845442658397049011'],
      ['mobile.twitter.com/a/statuses/20/photo/2', 'x', '20'],
      ['https://fxtwitter.com/i/status/99', 'x', '99'],
      ['https://www.instagram.com/p/DdHyaYAifb6/?img_index=2&igsh=abc', 'instagram', 'DdHyaYAifb6'],
      ['https://instagram.com/nasa/reel/Chunk8-jurw/', 'instagram', 'Chunk8-jurw'],
      ['https://www.instagram.com/reels/Chunk8-jurw', 'instagram', 'Chunk8-jurw'],
      ['https://www.tiktok.com/@scout2015/video/6718335390845095173?is_from_webapp=1', 'tiktok', '6718335390845095173'],
      ['https://m.tiktok.com/v/6718335390845095173.html', 'tiktok', '6718335390845095173'],
    ];
    for (const [text, platform, id] of cases) expect(parseSocialLink(text), text).toMatchObject({ platform, id });
  });

  it('asks for a TikTok photo post at its video address, where its data is', () => {
    expect(parseSocialLink('https://www.tiktok.com/@a.b/photo/7139980461132074283')?.url).toBe('https://www.tiktok.com/@a.b/video/7139980461132074283');
  });

  it('keeps TikTok share links short, to be opened by the server', () => {
    expect(parseSocialLink('https://vm.tiktok.com/ZMabc123/')).toMatchObject({ url: 'https://vm.tiktok.com/ZMabc123/', short: true });
    expect(parseSocialLink('https://www.tiktok.com/t/ZTabc123/')).toMatchObject({ url: 'https://www.tiktok.com/t/ZTabc123/', short: true });
  });

  it('finds links in a message, run together, in brackets and repeated', () => {
    const { links } = findSocialLinks(
      'look (https://x.com/a/status/11), and https://x.com/b/status/11?s=1https://www.instagram.com/p/ABCDE12/\ntiktok.com/@a/video/123456789.',
    );
    expect(links.map((l) => l.id)).toEqual(['11', 'ABCDE12', '123456789']);
  });

  it('leaves other sites alone, and names links there that are not a post', () => {
    expect(findSocialLinks('https://netflix.com/title/1 https://notx.com/a/status/1 me@x.com/status/1')).toEqual({ links: [], unsupported: [] });
    expect(findSocialLinks('https://evil.com/?u=https%3A%2F%2Fx.com%2Fa%2Fstatus%2F1').links).toEqual([]);
    expect(parseSocialLink('https://x.com.evil.com/a/status/1')).toBeNull();
    expect(findSocialLinks('https://www.instagram.com/nasa/ https://www.instagram.com/reels/audio/123456/').unsupported).toHaveLength(2);
  });
});

describe('parseFxTweet', () => {
  const tweet = (all: unknown[]) => ({ code: 200, tweet: { id: '7', text: 'hi', author: { screen_name: 'nasa' }, media: { all } } });

  it('lists each picture and video, the largest H.264 copy first', () => {
    const post = parseFxTweet(
      tweet([
        { type: 'photo', url: 'https://pbs.twimg.com/media/a.jpg?name=orig', width: 1200, height: 800, altText: 'A dog' },
        {
          type: 'video', url: 'https://video.twimg.com/v/1920x1080/b.mp4', thumbnail_url: 'https://pbs.twimg.com/t.jpg', duration: 5,
          formats: [
            { url: 'https://video.twimg.com/v.m3u8', container: 'm3u8' },
            { url: 'https://video.twimg.com/v/480x270/b.mp4', container: 'mp4', bitrate: 288000, codec: 'h264' },
            { url: 'https://video.twimg.com/v/1920x1080/b.mp4', container: 'mp4', bitrate: 10368000, codec: 'h264' },
          ],
        },
        { type: 'gif', url: 'https://video.twimg.com/tweet_video/c.mp4', width: 300, height: 200 },
      ]),
      '7',
    );
    expect(post.url).toBe('https://x.com/nasa/status/7');
    expect(post.items.map((i) => [i.kind, i.sources.map((s) => s.width)])).toEqual([['photo', [1200]], ['video', [1920, 480]], ['gif', [300]]]);
    expect(post.items[0]!.thumb).toBe('https://pbs.twimg.com/media/a.jpg?name=small');
  });

  it('says why there is nothing to download', () => {
    expect(reasonOf(() => parseFxTweet({ code: 404 }, '1'))).toBe('not-found');
    expect(reasonOf(() => parseFxTweet({ code: 401 }, '1'))).toBe('private');
    expect(reasonOf(() => parseFxTweet(tweet([]), '7'))).toBe('no-media');
    expect(reasonOf(() => parseFxTweet('<html>', '7'))).toBe('refused');
  });
});

describe('parseInstagramEmbed', () => {
  const embed = (media: unknown) => `<script>x({"isGuideEmbed":false,"contextJSON":${JSON.stringify(JSON.stringify({ gql_data: { shortcode_media: media } }))}})</script>`;
  const node = (extra: object) => ({
    is_video: false, display_url: 'https://scontent.cdninstagram.com/full.jpg', dimensions: { width: 1440, height: 1800 },
    display_resources: [
      { src: 'https://scontent.cdninstagram.com/full.jpg', config_width: 1440, config_height: 1800 },
      { src: 'https://scontent.cdninstagram.com/320.jpg', config_width: 320, config_height: 400 },
      { src: 'https://scontent.cdninstagram.com/square.jpg', config_width: 320, config_height: 320 },
    ],
    ...extra,
  });

  it('splits a carousel into its pictures and videos, in order', () => {
    const post = parseInstagramEmbed(
      embed({
        shortcode: 'ABC', owner: { username: 'nasa' }, edge_media_to_caption: { edges: [{ node: { text: 'A "quoted" \\ caption 🎉' } }] },
        edge_sidecar_to_children: { edges: [{ node: node({}) }, { node: node({ is_video: true, video_url: 'https://scontent.cdninstagram.com/v.mp4' }) }] },
      }),
      'ABC',
    );
    expect(post).toMatchObject({ author: 'nasa', text: 'A "quoted" \\ caption 🎉', sound: null });
    expect(post.items.map((i) => [i.kind, i.sources[0]!.url, i.thumb])).toEqual([
      ['photo', 'https://scontent.cdninstagram.com/full.jpg', 'https://scontent.cdninstagram.com/320.jpg'],
      ['video', 'https://scontent.cdninstagram.com/v.mp4', 'https://scontent.cdninstagram.com/320.jpg'],
    ]);
  });

  it('keeps a video Instagram holds back in the list, with nothing to download, and names its song', () => {
    const post = parseInstagramEmbed(embed({ shortcode: 'ABC', ...node({ is_video: true }), clips_music_attribution_info: { song_name: 'Song', artist_name: 'Band' } }), 'ABC');
    expect(post.items[0]).toMatchObject({ kind: 'video', sources: [] });
    expect(post.sound).toEqual({ title: 'Song', artist: 'Band', duration: null, url: null });
  });

  it('reads a single picture from the markup, which has no data beside it', () => {
    const html =
      '<div data-media-type="GraphImage"><span class="UsernameText">egg</span><img class="EmbeddedMediaImage" alt="x" src="https://scontent.cdninstagram.com/a.jpg?a=1&amp;b=2" srcset="…"/></div>' +
      '<div class="Caption"><a class="CaptionUsername" href="#">egg</a>Let&#x2019;s go<br/>now <a href="#">#tag</a><div class="CaptionComments">';
    const post = parseInstagramEmbed(html, 'ABC');
    expect(post.items[0]!.sources[0]!.url).toBe('https://scontent.cdninstagram.com/a.jpg?a=1&b=2');
    expect(post.text).toBe('Let’s go\nnow #tag');
  });

  it('tells a missing post from a page that is something else', () => {
    expect(reasonOf(() => parseInstagramEmbed('{"contextJSON":null}', 'ABC'))).toBe('not-found');
    expect(reasonOf(() => parseInstagramEmbed('<title>Login</title>', 'ABC'))).toBe('refused');
  });
});

const tiktokPage = (detail: unknown) =>
  `<html><script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">${JSON.stringify({ __DEFAULT_SCOPE__: { 'webapp.video-detail': detail } })}</script>`;
const tiktokPost = (extra: object) => ({ statusCode: 0, itemInfo: { itemStruct: { id: '123456789', desc: 'hi', author: { uniqueId: 'me' }, ...extra } } });
const copy = (w: number, h: number, codec: string) => ({
  CodecType: codec, Bitrate: 1000, PlayAddr: { Width: w, Height: h, DataSize: '500', UrlList: [`https://v16.tiktokcdn.com/${codec}-${w}`] },
});

describe('parseTikTokPage', () => {
  it('puts the copies that play everywhere before the H.265 ones', () => {
    const post = parseTikTokPage(
      tiktokPage(tiktokPost({ video: { playAddr: 'https://v16.tiktokcdn.com/p', duration: 10, bitrateInfo: [copy(720, 1280, 'h265_hvc1'), copy(480, 854, 'h264'), copy(576, 1024, 'h264')] } })),
    );
    expect(post.items[0]!.sources.map((s) => [s.width, s.hevc, s.bytes])).toEqual([[576, false, 500], [480, false, 500], [720, true, 500]]);
  });

  it('splits a photo post into its pictures, with its music', () => {
    const image = (n: number) => ({ imageURL: { urlList: [`https://p16.tiktokcdn.com/${n}.jpeg`] }, imageWidth: 1080, imageHeight: 1920 });
    const post = parseTikTokPage(
      tiktokPage(tiktokPost({ imagePost: { images: [image(1), image(2)] }, video: { playAddr: '' }, music: { title: 'Song', authorName: 'Band', duration: 60, playUrl: 'https://v16.tiktokcdn.com/song' } })),
    );
    expect(post.items.map((i) => i.kind)).toEqual(['photo', 'photo']);
    expect(post.sound).toEqual({ title: 'Song', artist: 'Band', duration: 60, url: 'https://v16.tiktokcdn.com/song' });
    expect(post.url).toBe('https://www.tiktok.com/@me/photo/123456789');
  });

  it('says why there is no post', () => {
    expect(reasonOf(() => parseTikTokPage(tiktokPage({ statusCode: 10204 })))).toBe('not-found');
    expect(reasonOf(() => parseTikTokPage(tiktokPage({ statusCode: 10222 })))).toBe('private');
    expect(reasonOf(() => parseTikTokPage('<html>captcha</html>'))).toBe('refused');
  });
});

describe('fetchPost', () => {
  it('opens a share link to a photo post at the address that has its data, and keeps the cookie', async () => {
    const asked: string[] = [];
    const fetcher: Fetcher = async (url) => {
      asked.push(url);
      if (url.includes('vm.tiktok.com')) return new Response('<link rel="canonical" href="https://www.tiktok.com/@me/photo/123456789">');
      return new Response(tiktokPage(tiktokPost({ video: { playAddr: 'https://v16.tiktokcdn.com/p' } })), {
        headers: [['set-cookie', 'ttwid=1; Path=/'], ['set-cookie', 'tt_chain_token=abc; Path=/']],
      });
    };
    const post = await fetchPost(parseSocialLink('https://vm.tiktok.com/ZMabc123/')!, fetcher);
    expect(asked[1]).toBe('https://www.tiktok.com/@_/video/123456789');
    expect(post.cookie).toBe('tt_chain_token=abc');
  });

  it('reports a platform that fails or limits as one that refused', async () => {
    const link = parseSocialLink('https://x.com/a/status/1')!;
    await expect(fetchPost(link, async () => new Response('', { status: 429 }))).rejects.toMatchObject({ reason: 'refused' });
    await expect(fetchPost(link, () => Promise.reject(new Error('down')))).rejects.toMatchObject({ reason: 'refused' });
  });
});

describe('media tokens', () => {
  it('give the page this site’s own addresses, never the platform’s or the cookie', () => {
    const wire = toWirePost({ ...parseTikTokPage(tiktokPage(tiktokPost({ video: { playAddr: 'https://v16.tiktokcdn.com/p', cover: 'https://p16.tiktokcdn.com/c' } }))), cookie: 'tt_chain_token=abc' });
    expect(wire).not.toHaveProperty('cookie');
    const { url } = wire.items[0]!.sources[0]!;
    expect(url).toMatch(/^\/api\/toolbox\/social\/media\?t=[\w.-]+$/);
    expect(readMediaToken(url.split('t=')[1]!)).toEqual({ url: 'https://v16.tiktokcdn.com/p', cookie: 'tt_chain_token=abc' });
  });

  it('refuse a changed address and an old one', () => {
    const token = signMedia({ url: 'https://pbs.twimg.com/a.jpg' }, 1000);
    const forged = `${Buffer.from(JSON.stringify(['https://tiktok.com/x', 9e15, ''])).toString('base64url')}.${token.split('.')[1]}`;
    expect(readMediaToken(forged)).toBe('bad');
    expect(readMediaToken('nonsense')).toBe('bad');
    expect(readMediaToken(token, 1000 + MEDIA_TOKEN_MS + 1)).toBe('expired');
  });
});

describe('a post opened by hand', () => {
  it('knows the source of an Instagram embed page from a message with a link in it', () => {
    expect(instagramPageCode('<a href="https://www.instagram.com/p/DdHyaYAifb6/?utm_source=ig_embed">…"contextJSON":"{}"')).toBe('DdHyaYAifb6');
    expect(instagramPageCode('{"contextJSON":"{\\"url\\":\\"https:\\/\\/www.instagram.com\\/reel\\/BA-pQFBG8HZ\\/\\"}"}')).toBe('BA-pQFBG8HZ');
    expect(instagramPageCode('look https://www.instagram.com/p/DdHyaYAifb6/')).toBeNull();
  });

  it('signs for Instagram’s file servers and nothing else', () => {
    const signed = signInstagramFiles(['https://scontent.cdninstagram.com/a.jpg?x=1'])!;
    expect(readMediaToken(signed[0]!.split('t=')[1]!)).toMatchObject({ url: 'https://scontent.cdninstagram.com/a.jpg?x=1' });
    for (const url of ['http://scontent.cdninstagram.com/a', 'https://cdninstagram.com.evil.test/a', 'https://evilcdninstagram.com/a', 'https://x.fbcdn.net:8080/a', 'https://www.tiktok.com/a', 'nonsense']) {
      expect(signInstagramFiles(['https://a.fbcdn.net/ok', url]), url).toBeNull();
    }
  });
});

describe('jobFor', () => {
  const photo = { name: 'a.jpg', size: 700_000 };
  const video = { name: 'a.mp4', size: 3_000_000 };

  it('saves a file as it came until something is asked of it', () => {
    expect(jobFor('image', photo, NEW_OPTIONS)).toBeNull();
    expect(jobFor('image', photo, { ...NEW_OPTIONS, target: 'jpg' })).toBeNull();
    expect(jobFor('video', video, { ...NEW_OPTIONS, maxMb: '5' })).toBeNull();
    expect(jobFor('video', video, { ...NEW_OPTIONS, maxMb: 'abc' })).toBeNull();
  });

  it('keeps the format when only the size changes, and never hands back a larger copy', () => {
    expect(jobFor('video', video, { ...NEW_OPTIONS, maxMb: '1.5' })).toMatchObject({ target: 'mp4', maxBytes: 1_500_000, neverLarger: true });
    expect(jobFor('image', { name: 'a.heic', size: 9 }, { ...NEW_OPTIONS, crop: { x: 0, y: 0, w: 0.5, h: 1 } })).toMatchObject({ target: 'jpg' });
  });

  it('converts, clips and crops', () => {
    expect(jobFor('video', video, { ...NEW_OPTIONS, target: 'gif' })).toMatchObject({ target: 'gif', maxBytes: null, neverLarger: false });
    expect(jobFor('video', video, { ...NEW_OPTIONS, trim: { start: 1, end: null }, fastCut: true, maxMb: '1' })).toMatchObject({ target: 'mp4', fastCut: true, maxBytes: null });
    // One frame has no size to fit.
    expect(jobFor('video', video, { ...NEW_OPTIONS, target: 'frame', maxMb: '1' })).toMatchObject({ target: 'frame', maxBytes: null });
  });
});

describe('openMedia', () => {
  const open = (res: Response) => openMedia({ url: 'https://pbs.twimg.com/a.jpg' }, new AbortController().signal, async () => res);

  it('passes media on, marked as a download that can run nothing', async () => {
    const res = await open(new Response('abc', { headers: { 'content-type': 'image/jpeg', 'content-length': '3' } }));
    expect(await res.text()).toBe('abc');
    expect(res.headers.get('content-length')).toBe('3');
    expect(res.headers.get('x-content-type-options')).toBe('nosniff');
    expect(res.headers.get('content-disposition')).toBe('attachment');
  });

  it('refuses a page, an SVG and a file past the limit', async () => {
    expect((await open(new Response('<html>', { headers: { 'content-type': 'text/html' } }))).status).toBe(UPSTREAM_REFUSED);
    expect((await open(new Response('<svg>', { headers: { 'content-type': 'image/svg+xml' } }))).status).toBe(UPSTREAM_REFUSED);
    expect((await open(new Response('x', { headers: { 'content-type': 'video/mp4', 'content-length': '9999999999' } }))).status).toBe(413);
  });
});

describe('mediaType', () => {
  const bytes = (...parts: (string | number)[]) => Uint8Array.from(parts.flatMap((p) => (typeof p === 'number' ? [p] : [...p].map((c) => c.charCodeAt(0)))));
  it('finds an MP4 with no sound track', () => {
    const track = (kind: string) => ['hdlr', 0, 0, 0, 0, 0, 0, 0, 0, kind];
    expect(hasSound(bytes(0, 0, 0, 24, 'ftypisom', ...track('vide')))).toBe(false);
    expect(hasSound(bytes(0, 0, 0, 24, 'ftypisom', ...track('vide'), ...track('soun')))).toBe(true);
    expect(hasSound(bytes('ID3', 4))).toBe(true);
  });

  it('names a file by its bytes', () => {
    expect(mediaType(bytes(0xff, 0xd8, 0xff), false).ext).toBe('jpg');
    expect(mediaType(bytes('RIFF', 0, 0, 0, 0, 'WEBP'), false).ext).toBe('webp');
    expect(mediaType(bytes(0, 0, 0, 24, 'ftypisom'), false)).toEqual({ ext: 'mp4', mime: 'video/mp4' });
    expect(mediaType(bytes(0, 0, 0, 24, 'ftypisom'), true)).toEqual({ ext: 'm4a', mime: 'audio/mp4' });
    expect(mediaType(bytes('ID3', 4), true).ext).toBe('mp3');
    expect(mediaType(bytes(0xff, 0xfb, 0x90), true).ext).toBe('mp3');
    expect(mediaType(bytes(0xff, 0xf1, 0x50), true).ext).toBe('aac');
  });
});
