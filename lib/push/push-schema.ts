/** Request schemas for /api/push/subscribe. Client-safe. */
import { z } from 'zod';
import { isAllowedPushEndpoint } from './push-endpoint';

export const subscribePushBody = z.object({
  // Only a browser push service's own endpoint (lib/push/push-endpoint.ts): web-push connects to whatever host this
  // names, outside the SSRF guard.
  endpoint: z.string().url().max(1024).refine(isAllowedPushEndpoint, { message: 'Unsupported push service' }),
  keys: z.object({
    p256dh: z.string().min(1).max(512),
    auth: z.string().min(1).max(512),
  }),
});

// Left permissive on purpose, so a row stored before the endpoint check can still be removed by its owner.
export const unsubscribePushBody = z.object({
  endpoint: z.string().url().max(1024),
});
