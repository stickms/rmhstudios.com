/**
 * The markers keycaps, propped pictures and featured objects find their elements by (Sprint 16, 11): attributes only, no
 * other change to the markup. Rendered with `react-dom/server`; no jsdom. The question card fetches after mount and the
 * post's action group needs the whole session and router, so those two are held by their source: the attribute is there
 * and nothing else on the element changed (the characterization snapshots that include them are unchanged).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (k: string, o?: Record<string, unknown>) => String(o?.defaultValue ?? k) }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to }: { children: unknown; to: unknown }) => <a href={String(to)}>{children as never}</a>,
}));
vi.mock('@/components/feed/GifEmbedLazy', () => ({ GifEmbed: () => <span data-gif="" /> }));
vi.mock('@/components/ui/BlurImage', () => ({ BlurImage: ({ src }: { src: string }) => <img src={src} alt="" /> }));
vi.mock('@/hooks/useSitewideAnnouncement', () => ({
  useSitewideAnnouncement: () => ({
    data: {
      announcement: {
        slug: 'hello',
        title: 'Hello',
        description: 'A notice',
        image: null,
        business: 'rmh-studios',
        startsAt: '2000-01-01T00:00:00.000Z',
        endsAt: '2999-01-01T00:00:00.000Z',
      },
    },
  }),
}));
vi.mock('@/lib/sitewide-announcement', () => ({ isAnnouncementLive: () => true }));
vi.mock('@/lib/businesses', () => ({ getBusiness: () => ({ name: 'RMH Studios' }) }));
vi.mock('@/components/ui/arrive', () => ({ useArrival: () => undefined }));

import { FeedMedia } from '../FeedMedia';
import { SitewideAnnouncementRow } from '../SitewideAnnouncementRow';

const attrs = (html: string, name: string) =>
  [...html.matchAll(new RegExp(` ${name}="([^"]*)"`, 'g'))].map((m) => m[1]);

describe('the markers', () => {
  it("marks a post's pictures as media, once, on the block that holds them", () => {
    const html = renderToString(<FeedMedia imageUrls={['/a.png']} imageAlts={['a']} />);
    expect(attrs(html, 'data-fly')).toEqual(['media']);
    expect(html).toContain('<div class="mt-3" data-fly="media">');
  });

  it('marks covered (sensitive) media the same way, so the cover is a picture too', () => {
    const html = renderToString(<FeedMedia imageUrls={['/a.png']} sensitive />);
    expect(attrs(html, 'data-fly')).toEqual(['media']);
    expect(html).not.toContain('/a.png');
  });

  it('renders no marker where there is no media', () => {
    expect(renderToString(<FeedMedia imageUrls={[]} />)).toBe('');
  });

  it('marks the sitewide announcement as a feature of kind announcement', () => {
    const html = renderToString(<SitewideAnnouncementRow />);
    expect(attrs(html, 'data-fly')).toEqual(['feature']);
    expect(attrs(html, 'data-fly-feature')).toEqual(['announcement']);
    expect(html).toContain('spine-item');
    expect(html).toContain('Read full post');
  });

  it('is in the source of the question card and the post action group, on their roots', () => {
    const read = (p: string) => readFileSync(join(process.cwd(), p), 'utf8');
    const qotd = read('components/posts-plus/QotdCard.tsx');
    expect(qotd).toMatch(/data-fly="feature"\s+data-fly-feature="qotd"/);
    const actions = read('components/feed/RMHarkActions.tsx');
    expect(actions).toContain('<div className={cn(\'feed-actions\', className)} data-fly="key">');
  });
});
