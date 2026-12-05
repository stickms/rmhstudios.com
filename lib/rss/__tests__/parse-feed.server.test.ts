import { describe, expect, it } from 'vitest';
import { parseFeedXml } from '../parse-feed.server';

const RSS = `<?xml version="1.0"?>
<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:dc="http://purl.org/dc/elements/1.1/">
<channel><title>Wire &amp; Co</title>
<item>
  <title><![CDATA[Senate race & recount - The Post]]></title>
  <link>https://example.com/a?x=1&amp;y=2</link>
  <guid isPermaLink="false">abc-1</guid>
  <pubDate>Mon, 02 Nov 2026 14:00:00 GMT</pubDate>
  <dc:creator>Jo Writer</dc:creator>
  <category>Politics</category><category>Elections</category>
  <description>&lt;p&gt;Hello &lt;b&gt;world&lt;/b&gt;&lt;/p&gt;</description>
  <content:encoded><![CDATA[<p>Body <img src="https://example.com/i.jpg"></p>]]></content:encoded>
  <media:content url="https://example.com/s.jpg" width="100"/>
  <media:content url="https://example.com/l.jpg" width="900"/>
  <media:thumbnail url="https://example.com/t.jpg"/>
  <enclosure url="https://example.com/e.jpg" type="image/jpeg" length="1"/>
  <source url="https://thepost.example">The Post</source>
</item>
<item><title>Second</title><link>https://example.com/b</link></item>
</channel></rss>`;

const ATOM = `<feed xmlns="http://www.w3.org/2005/Atom"><title>Atom Feed</title>
<entry><title type="html">Entry one</title><id>tag:x,1</id>
<link rel="self" href="https://example.com/self"/><link rel="alternate" href="https://example.com/one"/>
<updated>2026-11-02T10:00:00Z</updated><summary>Short</summary><author><name>Ann</name></author></entry></feed>`;

describe('parseFeedXml', () => {
  it('reads an RSS 2.0 feed the way the feed readers expect', () => {
    const feed = parseFeedXml(RSS);
    expect(feed.title).toBe('Wire & Co');
    expect(feed.items).toHaveLength(2);
    const [a, b] = feed.items;
    expect(a.title).toBe('Senate race & recount - The Post');
    expect(a.link).toBe('https://example.com/a?x=1&y=2');
    expect(a.guid).toBe('abc-1');
    expect(a.isoDate).toBe('2026-11-02T14:00:00.000Z');
    expect(a.creator).toBe('Jo Writer');
    expect(a.categories).toEqual(['Politics', 'Elections']);
    expect(a.content).toBe('<p>Hello <b>world</b></p>');
    expect(a.contentSnippet).toBe('Hello world');
    expect(a.contentEncoded).toContain('i.jpg');
    expect(a.mediaContent?.map((m) => m.$?.url)).toEqual(['https://example.com/s.jpg', 'https://example.com/l.jpg']);
    expect(a.mediaThumbnail?.[0].$?.url).toBe('https://example.com/t.jpg');
    expect(a.enclosure).toEqual({ url: 'https://example.com/e.jpg', type: 'image/jpeg', length: '1' });
    expect(a.source).toEqual({ _: 'The Post', $: { url: 'https://thepost.example' } });
    expect(b.title).toBe('Second');
    expect(b.isoDate).toBeUndefined();
  });

  it('reads Atom entries, taking the alternate link', () => {
    const [e] = parseFeedXml(ATOM).items;
    expect(e.title).toBe('Entry one');
    expect(e.link).toBe('https://example.com/one');
    expect(e.id).toBe('tag:x,1');
    expect(e.isoDate).toBe('2026-11-02T10:00:00.000Z');
    expect(e.summary).toBe('Short');
    expect(e.creator).toBe('Ann');
  });

  it('refuses a document that is not a feed', () => {
    expect(() => parseFeedXml('<html><body>no</body></html>')).toThrow();
    expect(() => parseFeedXml('')).toThrow();
  });
});
