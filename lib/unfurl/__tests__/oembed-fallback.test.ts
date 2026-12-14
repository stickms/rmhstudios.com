import { describe, expect, it } from 'vitest';
import { isWallTitle, knownOembedEndpoint, metaFromOembed, oembedEndpoint } from '@/lib/unfurl/parse';

describe('link card fallbacks', () => {
  it('treats a bot wall title as no title', () => {
    expect(isWallTitle('Just a moment...')).toBe(true);
    expect(isWallTitle('Attention Required! | Cloudflare')).toBe(true);
    expect(isWallTitle('Just a moment with the team')).toBe(true);
    expect(isWallTitle('A moment of calm')).toBe(false);
    expect(isWallTitle(null)).toBe(false);
  });

  it('finds the oEmbed endpoint a page declares', () => {
    const html = '<head><link rel="alternate" type="application/json+oembed" href="/oembed?url=x" title="t"></head>';
    expect(oembedEndpoint(html, 'https://example.com/post/1')).toBe('https://example.com/oembed?url=x');
    expect(oembedEndpoint('<link rel="icon" href="/a.png">', 'https://example.com/')).toBeNull();
  });

  it('knows the providers whose pages give a bot nothing', () => {
    expect(knownOembedEndpoint('https://www.youtube.com/watch?v=abc')).toBe(
      'https://www.youtube.com/oembed?format=json&url=' + encodeURIComponent('https://www.youtube.com/watch?v=abc'),
    );
    expect(knownOembedEndpoint('https://x.com/someone/status/1')).toMatch(/^https:\/\/publish\.twitter\.com\/oembed/);
    expect(knownOembedEndpoint('https://notyoutube.com/watch')).toBeNull();
  });

  it("reads a title, or a post's first paragraph, from an oEmbed answer", () => {
    expect(
      metaFromOembed({
        title: 'A video',
        author_name: 'Chan',
        thumbnail_url: 'https://i/1.jpg',
        provider_name: 'YouTube',
      }),
    ).toEqual({
      title: 'A video',
      description: 'Chan',
      image: 'https://i/1.jpg',
      siteName: 'YouTube',
    });
    expect(
      metaFromOembed({
        author_name: 'Someone',
        provider_name: 'X',
        html: '<blockquote class="twitter-tweet"><p lang="en" dir="ltr">Hello <a href="#">world</a></p>&mdash; Someone</blockquote>',
      }),
    ).toEqual({ title: 'Someone', description: 'Hello world', image: null, siteName: 'X' });
  });
});
