import { createFileRoute } from '@tanstack/react-router';
import { RidePage } from '@/components/rmh-cars/RidePage';
import rideCss from '@/components/rmh-cars/pages/ride.css?url';
// DM Sans (the sheet) and DM Mono 500 (the fare and readouts): linked by this route's head only, with the figure face preloaded.
import rideFonts from '@/app/fonts/rmh-cars-ride.css?url';
import dmMonoLatin from '@/app/fonts/vendor/@fontsource/dm-mono/files/dm-mono-latin-500-normal.woff2?url';
import dmSansLatin from '@/app/fonts/vendor/@fontsource-variable/dm-sans/files/dm-sans-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The rider app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/ride')({
  head: () => ({
    meta: [{ title: 'Request a ride | RMH Cars' }],
    links: [
      { rel: 'stylesheet', href: rideFonts },
      preloadFont(dmSansLatin),
      preloadFont(dmMonoLatin),
      { rel: 'stylesheet', href: rideCss },
    ],
  }),
  component: RidePage,
});
