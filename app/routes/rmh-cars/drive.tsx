import { createFileRoute } from '@tanstack/react-router';
import { DrivePage } from '@/components/rmh-cars/DrivePage';
// The cockpit's pieces shared with the rider app (the fare, the pins, the map caption) and its own sheet.
import rideCss from '@/components/rmh-cars/pages/ride.css?url';
import driveCss from '@/components/rmh-cars/pages/drive.css?url';
// B612 Mono 700 (the readouts, labels and lamps): linked by this route's head only, one weight so the preload covers every use.
import driveFonts from '@/app/fonts/rmh-cars-drive.css?url';
import b612Latin from '@/app/fonts/vendor/@fontsource/b612-mono/files/b612-mono-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The driver app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/drive')({
  head: () => ({
    meta: [{ title: 'Drive with RMH | RMH Cars' }],
    links: [
      { rel: 'stylesheet', href: driveFonts },
      preloadFont(b612Latin),
      { rel: 'stylesheet', href: rideCss },
      { rel: 'stylesheet', href: driveCss },
    ],
  }),
  component: DrivePage,
});
