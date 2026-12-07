/**
 * Sitemap entries for the Adaptive Intelligence `$param` pages
 * (`/models/$model`, `/simulations/$simulation`). Read by the `pages` section in
 * `lib/sitemap.server.ts`: the lists are checked in, not the database. The
 * microsite's fixed pages come from `lib/verticals.ts`.
 */
import { MODEL_IDS } from './models';
import { SIMULATION_IDS } from './simulations';

export interface AiSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function aiSitemapRoutes(): AiSitemapEntry[] {
  return [
    ...MODEL_IDS.map((id) => ({
      loc: `/adaptive-intelligence/models/${id}`,
      changefreq: 'monthly' as const,
      priority: 0.5,
    })),
    ...SIMULATION_IDS.map((id) => ({
      loc: `/adaptive-intelligence/simulations/${id}`,
      changefreq: 'monthly' as const,
      priority: 0.5,
    })),
  ];
}
