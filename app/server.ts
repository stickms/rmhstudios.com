/**
 * The server entry: Start's own default (`createStartHandler(defaultStreamHandler)`) with one wrapper around it, the
 * first-visit critical CSS rewrite (lib/critical-css/). That wrapper does nothing unless `INLINE_CRITICAL_CSS=1`.
 *
 * Kept as thin as it can be: this file is the one every document request passes through.
 */
import handler, { createServerEntry } from '@tanstack/react-start/server-entry';
import { withInlinedCriticalCss } from '@/lib/critical-css/stream.server';

export default createServerEntry({
  async fetch(request, opts) {
    return withInlinedCriticalCss(request, await handler.fetch(request, opts));
  },
});
