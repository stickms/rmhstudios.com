import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { readJsonLimited, RequestTooLargeError } from '@/lib/request-limits';
import { recordClientError } from '@/lib/ops/error-inbox.server';
import { scrubReportedUrl } from '@/lib/feedback-scrub';

/**
 * POST /api/client-error — sink for client-side error reports.
 *
 * Receives compact payloads from `lib/client-errors.ts` (uncaught errors,
 * unhandled rejections, and React error-boundary reports), rate-limits per IP,
 * and logs them server-side. `console.error` is preserved in production bundles
 * (only console.log/debug are stripped, and only from the client build: `vite.config.ts`
 * `manualPureFunctions`), so these surface in the server logs and
 * are ready to forward to a hosted error tracker later.
 */

/**
 * The largest report body read. The schema's strings come to about 9.4 KB before JSON escaping; the cap keeps
 * an anonymous caller from making the server buffer and parse a body of any size.
 */
const MAX_REPORT_BYTES = 32_768;

const ErrorSchema = z.object({
  message: z.string().max(500),
  stack: z.string().max(4000).optional(),
  componentStack: z.string().max(4000).optional(),
  source: z.string().max(64).optional(),
  url: z.string().max(500).optional(),
  userAgent: z.string().max(300).optional(),
  ts: z.string().max(40).optional(),
});

export const Route = createFileRoute('/api/client-error')({
  server: {
    handlers: {
      POST: async ({ request }) => {
        const ip = getClientIp(request);
        const { allowed } = rateLimit(ip, {
          limit: 30,
          windowMs: 60_000,
          prefix: 'client-error',
        });
        if (!allowed) return new Response(null, { status: 429 });

        let body: unknown;
        try {
          body = await readJsonLimited(request, MAX_REPORT_BYTES);
        } catch (err) {
          return new Response(null, { status: err instanceof RequestTooLargeError ? 413 : 400 });
        }

        const parsed = ErrorSchema.safeParse(body);
        if (!parsed.success) return new Response(null, { status: 400 });

        // Scrubbed here too, for old cached bundles and hand-made beacons: no query string, fragment or credential
        // path segment reaches the logs or the error inbox.
        const e = { ...parsed.data, url: parsed.data.url ? scrubReportedUrl(parsed.data.url) : undefined };
        console.error(
          '[client-error]',
          JSON.stringify({
            message: e.message,
            source: e.source,
            url: e.url,
            userAgent: e.userAgent,
            ts: e.ts,
            stack: e.stack,
            componentStack: e.componentStack,
            ip,
          }),
        );

        recordClientError(e);

        return new Response(null, { status: 204 });
      },
    },
  },
});
