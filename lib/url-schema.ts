/**
 * zod builders for user-supplied URLs. Why they exist is in `lib/url-safety.ts`
 * (zod's `.url()` accepts `javascript:`); they live apart from that module's
 * `safeHref()` because `safeHref` is on every profile and community page and
 * these are only used by input schemas — keeping them together put zod on
 * those routes.
 */

import { z } from 'zod';

/**
 * A zod schema that accepts only well-formed `http(s)` URLs up to `max` chars.
 * Compose with `.optional()` / `.nullable()` / `.or(z.literal(''))` as needed.
 */
export function httpUrl(max = 500) {
  return z
    .string()
    .max(max)
    .url()
    .refine((u) => /^https?:\/\//i.test(u), {
      message: 'Only http(s) URLs are allowed',
    });
}

/**
 * Convenience variant that also accepts the empty string (unset), matching the
 * `.or(z.literal(''))` composition used by existing schemas.
 */
export function httpUrlOrEmpty(max = 500) {
  return httpUrl(max).or(z.literal(''));
}

/**
 * A trimmed one-line string up to `max` chars with no control characters. For a value such as an event venue that
 * can become a URL later (a kind switch) and is written into an `.ics` file, where a CR/LF would start a new line.
 */
export function singleLineText(max = 191) {
  return z
    .string()
    .trim()
    .max(max)
    // eslint-disable-next-line no-control-regex -- rejecting control characters is the point
    .refine((v) => !/[\u0000-\u001f\u007f]/.test(v), { message: 'Control characters are not allowed' });
}
