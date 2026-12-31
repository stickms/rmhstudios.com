import { defineFeature } from '@/lib/core/feature';

/** Dunesday: the MCU + Dune marathon planner, a desktop in a page. */
export default defineFeature({
  id: 'dunesday',
  kind: 'app',
  basePath: '/dunesday',
  delivery: 'shell',
  routes: [
    'app/routes/dunesday.tsx',
    'lib/dunesday/api/dunesday.ask.server.ts',
    'lib/dunesday/api/dunesday.feeds.$feedId.calendar.ics.server.ts',
    'lib/dunesday/api/dunesday.feeds.$feedId.rss.xml.server.ts',
    'lib/dunesday/api/dunesday.sync.$feedId.discord.server.ts',
    'lib/dunesday/api/dunesday.sync.$feedId.server.ts',
    'lib/dunesday/api/dunesday.sync.server.ts',
  ],
  // `common` holds the programs' and file types' names, which the desktop says as it always has.
  namespaces: ['c-dunesday', 'f-tools', 'common'],
  catalog: 'features/dunesday/catalog.ts',
  listed: true,
});
