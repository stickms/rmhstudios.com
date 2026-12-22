/** Client-safe shapes for the games Store front and its title pages. */

import type { AchievementTier } from '@/lib/achievements/catalog';

export type StoreCard = {
  id: string;
  title: string;
  description: string;
  tags: string[];
  kind: 'game' | 'app';
  thumbnailUrl: string | null;
  bannerUrl: string | null;
  /** The title as a wordmark, drawn over the banner; null shows the banner alone. */
  logoUrl: string | null;
  hue: number;
  href: string;
  /** Distinct players over the last two weeks (public players only). */
  players: number;
  rating: {
    average: number;
    count: number;
  } | null;
};

export type StoreData = {
  featured: StoreCard[];
  trending: StoreCard[];
  topRated: StoreCard[];
  /** Every game, and every app: most played first, then by title. */
  games: StoreCard[];
  apps: StoreCard[];
  tags: {
    tag: string;
    count: number;
  }[];
  /** Present when a tag or search is active. */
  results: StoreCard[] | null;
  tag: string | null;
  q: string | null;
};

/** One screenshot on a title's store page: 1280x720, with a 240x135 copy for the strip. */
export type StoreShot = {
  src: string;
  thumb: string;
  alt: string;
};

/** What a title's store page shows besides reviews and patch notes (`/games/store/{id}`). */
export type StoreTitle = {
  card: StoreCard;
  longDescription: string;
  /** "Early access", "Beta" and so on; null when there is nothing a reader would not expect. */
  status: string | null;
  shots: StoreShot[];
  /** From the developers, and the key features; null for a title with no store copy yet. */
  copy: { note: string; features: string[] } | null;
  /** The title's achievements by name, without anyone's progress. */
  achievements: { id: string; name: string; tier: AchievementTier; target: number }[];
  similar: StoreCard[];
  alsoPlayed: AlsoPlayed[];
};

export type AlsoPlayed = {
  id: string;
  title: string;
  thumbnailUrl: string | null;
  hue: number;
  players: number;
};
