import { renderToStaticMarkup } from 'react-dom/server';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, hash, children }: { to: string; params?: { gameId?: string }; hash?: string; children: ReactNode }) => (
    <a href={`${to.replace('$gameId', params?.gameId ?? '')}${hash ? `#${hash}` : ''}`}>{children}</a>
  ),
  lazyRouteComponent: () => () => null,
  useLocation: () => '/games/store/altair',
  useNavigate: () => () => {},
  useSearch: () => ({}),
  useParams: () => ({ gameId: 'altair' }),
}));

import { StoreTitlePending } from '../GamePagePending';
import { StoreTitlePage, type StoreTitleData } from '../StoreTitlePage';

const card: StoreTitleData['card'] = {
  id: 'altair',
  title: 'Altair',
  description: 'One line.',
  tags: ['Action', 'Roguelike'],
  kind: 'game',
  thumbnailUrl: null,
  bannerUrl: null,
  logoUrl: null,
  hue: 200,
  href: '/altair',
  players: 0,
  rating: null,
};
const base: StoreTitleData = {
  card,
  longDescription: 'The long description.',
  status: null,
  shots: [
    { src: '/a/1.webp', thumb: '/a/1-s.webp', alt: 'The first picture' },
    { src: '/a/2.webp', thumb: '/a/2-s.webp', alt: 'The second picture' },
  ],
  copy: { note: 'A note to players.', features: ['A feature'] },
  achievements: [],
  similar: [],
  alsoPlayed: [],
  signedIn: false,
  agg: { average: 0, count: 0 },
  reviews: [],
  updates: null,
};
const html = (over: Partial<StoreTitleData> = {}) => renderToStaticMarkup(<StoreTitlePage data={{ ...base, ...over }} />);

describe('StoreTitlePage', () => {
  it('names the title once as its h1 and shows its pictures, words and Play link', () => {
    const page = html();
    expect(page.match(/<h1/g)).toHaveLength(1);
    expect(page).toContain('<h1>Altair</h1>');
    for (const text of ['The long description.', 'A note to players.', 'A feature', 'The first picture', '/a/2-s.webp'])
      expect(page).toContain(text);
    expect(page).toContain('href="/altair"');
  });

  it('gives a game its reviews, and says so while it has none', () => {
    expect(html()).toContain('id="reviews"');
    expect(html()).toContain('No reviews yet');
  });

  it('sums the reviews up in words only once there are enough of them', () => {
    expect(html({ agg: { average: 5, count: 2, positive: 2 } })).not.toContain('Very Positive');
    expect(html({ agg: { average: 4.8, count: 10, positive: 9 } })).toContain('Very Positive');
  });

  it('draws no review section for an app, which takes none', () => {
    const page = html({ card: { ...card, kind: 'app' } });
    expect(page).not.toContain('id="reviews"');
    expect(page).toContain('About this app');
  });

  it('opens a title that lives elsewhere in a new tab', () => {
    const page = html({ card: { ...card, href: 'https://example.com/' } });
    expect(page).toContain('target="_blank"');
    expect(page).toContain('Opens its own site in a new tab.');
  });

  it('draws the catalog half at once while the rest loads', () => {
    const page = renderToStaticMarkup(<StoreTitlePending />);
    expect(page).toContain('<h1>Altair</h1>');
    expect(page).toContain('aria-busy="true"');
    expect(page).not.toContain('No reviews yet');
  });
});
