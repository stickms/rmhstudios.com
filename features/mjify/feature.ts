import { defineFeature } from '@/lib/core/feature';

/**
 * MJify: turn any image into Marlon Jack (obamify's feature set), and the site-wide idle takeover that does it to the
 * page itself. Design: docs/superpowers/specs/2026-12-06-mjify-design.md. `/mjify` is a titled page under the site
 * shell; the takeover is a lazily loaded overlay mounted by the shell.
 */
export default defineFeature({
  id: 'mjify',
  kind: 'app',
  basePath: '/mjify',
  delivery: 'shell',
  routes: ['app/routes/_site/mjify.tsx'],
  namespaces: ['mjify'],
  catalog: 'features/mjify/catalog.ts',
  listed: true,
});
