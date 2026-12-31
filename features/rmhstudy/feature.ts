import { defineFeature } from '@/lib/core/feature';

/** RMH Study: rooms with a shared Pomodoro timer, a focus history and an exam planner. Its card stays in lib/catalog. */
export default defineFeature({
  id: 'rmhstudy',
  kind: 'app',
  basePath: '/rmhstudy',
  delivery: 'shell',
  routes: [
    'app/routes/rmhstudy.tsx',
    'app/routes/rmhstudy/index.tsx',
    'app/routes/rmhstudy/$roomId.tsx',
    'app/routes/rmhstudy/history.tsx',
    'app/routes/rmhstudy/planner.tsx',
  ],
  namespaces: [
    'c-rmhstudy',
    'room-quiz',
    'rmhstudy-focus',
    'rmhstudy-streaks',
    'f-tools',
    'f-calendar',
    'f-access',
    'feed',
    'shared',
  ],
});
