/** A store page's head names the page itself: its own title, canonical, card and structured data. */
import { describe, expect, it } from 'vitest';
import type { StoreTitle } from '../store-types';
import { storeTitleHead } from '../store-title-head.server';

const title = (kind: 'game' | 'app'): StoreTitle => ({
  card: {
    id: 'altair',
    title: 'Altair',
    description: 'One line.',
    tags: ['Action'],
    kind,
    thumbnailUrl: null,
    bannerUrl: null,
    logoUrl: null,
    hue: 1,
    href: '/altair',
    players: 0,
    rating: null,
  },
  longDescription: 'Longer.',
  status: null,
  shots: [{ src: '/images/screens/altair/1.webp', thumb: '', alt: '' }],
  copy: null,
  achievements: [],
  similar: [],
  alsoPlayed: [],
});

describe('storeTitleHead', () => {
  it('names the page: title, description, canonical and its own card', () => {
    const head = storeTitleHead(title('game'), { average: 0, count: 0 });
    const text = JSON.stringify(head);
    expect(head.meta[0]).toEqual({ title: 'Altair: screenshots, features and reviews | RMH Studios' });
    expect(text).toContain('One line.');
    expect(JSON.stringify(head.links)).toContain('/games/store/altair');
    expect(text).toMatch(/og[^"]*altair/);
  });

  it('describes a game with its first screenshot, and a rating only once it has reviews', () => {
    const none = JSON.stringify(storeTitleHead(title('game'), { average: 0, count: 0 }).scripts);
    expect(none).toContain('VideoGame');
    expect(none).toContain('/images/screens/altair/1.webp');
    expect(none).not.toContain('aggregateRating');
    expect(JSON.stringify(storeTitleHead(title('game'), { average: 4.5, count: 2 }).scripts)).toContain(
      'aggregateRating',
    );
  });

  it('does not call an app a video game', () => {
    const app = JSON.stringify(storeTitleHead(title('app'), { average: 0, count: 0 }).scripts);
    expect(app).not.toContain('VideoGame');
    expect(app).toContain('BreadcrumbList');
  });
});
