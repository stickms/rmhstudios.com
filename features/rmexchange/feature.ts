import { defineFeature } from '@/lib/core/feature';

/**
 * RMexcHange: a simulated stock and crypto exchange in play money (RMHUSD), with a TradingView-style
 * trading screen. Design: docs/superpowers/specs/2026-12-03-rmexchange-design.md. The screen reads
 * `/api/v1/exchange/*` and the rmx-server stream (`engine/http-source.ts`); `VITE_RMEXCHANGE_SOURCE=mock` runs
 * it on the in-browser mock instead.
 */
export default defineFeature({
  id: 'rmexchange',
  kind: 'app',
  basePath: '/rmexchange',
  delivery: 'shell',
  routes: ['app/routes/rmexchange.tsx'],
  namespaces: ['rmexchange'],
  catalog: 'features/rmexchange/catalog.ts',
  listed: true,
});
