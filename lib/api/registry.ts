/**
 * Central registry of every public v1 endpoint.
 *
 * This is the single source of truth that drives BOTH the machine-readable
 * OpenAPI document (`/api/v1/openapi.json`) AND the human-readable wiki
 * reference pages. Keeping one list means the spec, the docs, and the routes
 * never drift apart. It is a pure module (no server imports) so it can be
 * imported on the client (wiki) and unit-tested.
 *
 * The endpoints live in `registry/`, one module per area. Their order here is the order of the docs and the SDK.
 */
import { ACCOUNT_ENDPOINTS } from './registry/account';
import { CHARACTERS_ENDPOINTS } from './registry/characters';
import { COMMUNITIES_ENDPOINTS } from './registry/communities';
import { CONTENT_ENDPOINTS } from './registry/content';
import { EVENTS_ENDPOINTS } from './registry/events';
import { EVENT_HOSTING_ENDPOINTS } from './registry/event-hosting';
import { EXCHANGE_ENDPOINTS } from './registry/exchange';
import { FEEDS_ENDPOINTS } from './registry/feeds';
import { GAMES_ENDPOINTS } from './registry/games';
import { GAME_WEBHOOKS_AND_STUDY_ENDPOINTS } from './registry/study';
import { HOMES_ENDPOINTS } from './registry/homes';
import { LADDER_ENDPOINTS } from './registry/ladder';
import { MODERATION_ENDPOINTS } from './registry/moderation';
import { NOTIFICATIONS_ENDPOINTS } from './registry/notifications';
import { POSTS_ENDPOINTS } from './registry/posts';
import { READING_ENDPOINTS } from './registry/reading';
import { REVIEWS_ENDPOINTS } from './registry/reviews';
import { RMHTUBE_ENDPOINTS } from './registry/rmhtube';
import { SCHEDULED_ENDPOINTS } from './registry/scheduled';
import { SEARCH_ENDPOINTS } from './registry/search';
import { SLICE_IT_ENDPOINTS } from './registry/slice-it';
import { TOURNAMENTS_ENDPOINTS } from './registry/tournaments';
import { USERS_ENDPOINTS } from './registry/users';
import { WEBHOOKS_ENDPOINTS } from './registry/webhooks';
import type { ApiEndpoint } from './registry/types';

export type { ApiEndpoint, ApiParam } from './registry/types';

export const API_BASE_URL = 'https://rmhstudios.com';
export const API_VERSION = 'v1';

export const ENDPOINTS: ApiEndpoint[] = [
  ...ACCOUNT_ENDPOINTS,
  ...POSTS_ENDPOINTS,
  ...USERS_ENDPOINTS,
  ...CONTENT_ENDPOINTS,
  ...GAMES_ENDPOINTS,
  ...WEBHOOKS_ENDPOINTS,
  ...GAME_WEBHOOKS_AND_STUDY_ENDPOINTS,
  ...EVENTS_ENDPOINTS,
  ...COMMUNITIES_ENDPOINTS,
  ...READING_ENDPOINTS,
  ...TOURNAMENTS_ENDPOINTS,
  ...SCHEDULED_ENDPOINTS,
  ...SEARCH_ENDPOINTS,
  ...FEEDS_ENDPOINTS,
  ...EVENT_HOSTING_ENDPOINTS,
  ...MODERATION_ENDPOINTS,
  ...RMHTUBE_ENDPOINTS,
  ...REVIEWS_ENDPOINTS,
  ...CHARACTERS_ENDPOINTS,
  ...LADDER_ENDPOINTS,
  ...HOMES_ENDPOINTS,
  ...SLICE_IT_ENDPOINTS,
  ...NOTIFICATIONS_ENDPOINTS,
  ...EXCHANGE_ENDPOINTS,
];

/** Group endpoints in declared order for wiki rendering. */
export function endpointsByGroup(): {
  group: string;
  endpoints: ApiEndpoint[];
}[] {
  const out: {
    group: string;
    endpoints: ApiEndpoint[];
  }[] = [];
  for (const ep of ENDPOINTS) {
    let bucket = out.find((g) => g.group === ep.group);
    if (!bucket) {
      bucket = {
        group: ep.group,
        endpoints: [],
      };
      out.push(bucket);
    }
    bucket.endpoints.push(ep);
  }
  return out;
}
