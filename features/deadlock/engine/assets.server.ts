/**
 * Hero, rank and item assets for the tracker, read from the community API twice a day and cached in every process
 * (L1 and Redis). Pictures the repo holds (`art.ts`) are served from `public/sprites/deadlock/`; anything newer than
 * that copy goes through the tracker's proxy. Server-only.
 */
import { cached } from '@/lib/cached.server';
import { ART_BASE, HERO_ART, ITEM_ART, RANK_ART_TIERS } from './art';
import { proxied } from './img';
import { fetchAssets } from './upstream.server';
import type { DeadlockAssets, HeroAsset } from './types';

const TTL_MS = 12 * 60 * 60 * 1000;

/** The rank tiers as of Deadlock's ranked seasons, for when the assets endpoint cannot be reached. */
const FALLBACK_RANKS = [
  'Obscurus',
  'Initiate',
  'Seeker',
  'Acolyte',
  'Sentinel',
  'Mystic',
  'Ritualist',
  'Emissary',
  'Oracle',
  'Phantom',
  'Ascendant',
  'Eternus',
];

/** The repo's own badge files for a tier, or null when it holds none. */
function localRankImages(tier: number): (string | null)[] | null {
  if (!RANK_ART_TIERS.includes(tier)) return null;
  return [0, 1, 2, 3, 4, 5, 6].map((sub) => (tier === 0 && sub > 0 ? null : `${ART_BASE}/ranks/${tier}-${sub}.webp`));
}

function localHero(id: number, name?: string): HeroAsset | null {
  const art = HERO_ART[id];
  if (!art) return null;
  const [artName, slug] = art;
  const base = `${ART_BASE}/heroes/${slug}`;
  return {
    id,
    name: name ?? artName,
    small: `${base}-icon.webp`,
    card: `${base}-card.webp`,
    bg: `${base}-bg.webp`,
    nameArt: `${base}-name.svg`,
  };
}

/** Everything the repo holds, for when the upstream is down and nothing is cached. */
function empty(): DeadlockAssets {
  const heroes: Record<number, HeroAsset> = {};
  for (const id of Object.keys(HERO_ART).map(Number)) heroes[id] = localHero(id)!;
  return {
    heroes,
    ranks: FALLBACK_RANKS.map((name, tier) => ({ tier, name, color: '#7c7c7c', images: localRankImages(tier) ?? [] })),
    items: {},
  };
}

async function load(): Promise<DeadlockAssets> {
  const raw = await fetchAssets();
  for (const h of Object.values(raw.heroes)) {
    const local = localHero(h.id, h.name);
    if (local) {
      raw.heroes[h.id] = local;
    } else {
      h.small = proxied(h.small);
      h.card = proxied(h.card);
    }
  }
  for (const r of raw.ranks) r.images = localRankImages(r.tier) ?? r.images.map((u) => proxied(u));
  for (const it of Object.values(raw.items)) {
    it.image = ITEM_ART.has(it.id) ? `${ART_BASE}/items/${it.id}.webp` : proxied(it.image);
  }
  return raw;
}

/** The assets, or the repo's own copy when the upstream is down and nothing is cached. */
export async function getAssets(): Promise<DeadlockAssets> {
  try {
    return await cached('deadlock:assets:v2', TTL_MS, load, {
      shouldCache: (v) => Object.keys((v as DeadlockAssets).heroes).length > 0,
    });
  } catch (err) {
    console.warn('[deadlock] assets unavailable', (err as Error).message);
    return empty();
  }
}

export function heroName(assets: DeadlockAssets, heroId: number): string {
  return assets.heroes[heroId]?.name ?? `Hero ${heroId}`;
}

export function rankName(assets: DeadlockAssets, badge: number): string | null {
  if (!badge) return null;
  const tier = Math.floor(badge / 10);
  const sub = badge % 10;
  const name = assets.ranks.find((r) => r.tier === tier)?.name ?? FALLBACK_RANKS[tier];
  if (!name) return null;
  return sub ? `${name} ${sub}` : name;
}
