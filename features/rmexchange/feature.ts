import { defineFeature } from '@/lib/core/feature';

/**
 * RMexcHange: a simulated stock and crypto exchange in play money (RMHUSD), with a TradingView-style
 * trading screen. Design: docs/superpowers/specs/2026-12-03-rmexchange-design.md. The screen runs on the
 * mock source in `engine/mock-source.ts` until the R3 integration wires `/api/v1/exchange/*`.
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
