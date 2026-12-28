import type { RateLimitSpec } from '@/lib/api/handler.server';

/**
 * The limit every rendered Open Graph card route shares. A card is a layout, a paint and some sharp work on a cache miss, and the
 * routes are anonymous, so each one needs a ceiling per address. One bucket for all of them, so rotating between
 * card kinds does not multiply it; the `read` policy's size, so a link-unfurl crawler fetching many cards still fits.
 */
export const OG_RATE_LIMIT: RateLimitSpec = { policy: 'read', prefix: 'og-render' };
