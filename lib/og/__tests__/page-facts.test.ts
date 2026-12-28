import { describe, expect, it } from 'vitest';
import { pageFactsFrom, picturesIn } from '../page-facts.server';

const page = (body: string, head = '') =>
  `<html><head><title>Bread &amp; Roses | RMH Studios</title><meta name="description" content="It&#x27;s &quot;good&quot;."/>${head}</head><body>${body}</body></html>`;

describe('what a page says about itself', () => {
  it('reads the title and the description, decoded', () => {
    expect(pageFactsFrom('/x', page(''))).toEqual({
      title: 'Bread & Roses | RMH Studios',
      description: 'It\'s "good".',
      pictures: [],
    });
    expect(pageFactsFrom('/x', '<html></html>')).toBeNull();
  });

  it('takes the preloaded picture first, at its largest, and then the ones on the page', () => {
    const html = page(
      '<img src="/a/two.webp"/>',
      '<link rel="preload" as="image" href="/a/one-640.webp" imageSrcSet="/a/one-320.webp 320w, /a/one-1280.webp 1280w"/>',
    );
    expect(picturesIn(html)).toEqual(['/a/one-1280.webp', '/a/one-640.webp', '/a/two.webp']);
  });

  it('leaves out marks, page furniture, small sizes, uploads and other sites', () => {
    const not = [
      '/favicon-32.png',
      '/chrome/x.webp',
      '/images/logos/x.png',
      '/medschools/crests/duke.webp',
      '/a/icon-x.png',
      '/a/x-160.webp',
      '/uploads/x.png',
      '/api/files/x.png',
      '//evil.example/x.png',
      'https://evil.example/x.png',
      '/a/x.svg',
      '/../secret.png',
    ];
    expect(picturesIn(page(not.map((src) => `<img src="${src}"/>`).join('')))).toEqual([]);
  });

  it("gives a game's pages the game's own art, and never a neighbour's", () => {
    const html = page('<img src="/images/games/another.webp"/>');
    const store = pageFactsFrom('/games/store/altair', html)!.pictures;
    expect(store).toHaveLength(1);
    expect(store[0]).toMatch(/altair/);
    expect(pageFactsFrom('/altair', html)!.pictures).toEqual(store);
    expect(pageFactsFrom('/rmh-fashion/studio', html)!.pictures).toEqual(['/images/games/another.webp']);
    expect(pageFactsFrom('/games/membership', html)!.pictures).toEqual([]);
  });
});
