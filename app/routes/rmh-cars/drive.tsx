import { createFileRoute } from '@tanstack/react-router';
import { DrivePage } from '@/components/rmh-cars/DrivePage';
// The cockpit's pieces shared with the rider app (the fare, the pins, the map caption) and its own sheet.
import rideCss from '@/components/rmh-cars/pages/ride.css?url';
import driveCss from '@/components/rmh-cars/pages/drive.css?url';

// The driver app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/drive')({
  head: () => ({
    meta: [{ title: 'Drive with RMH | RMH Cars' }, { name: 'description', content: 'Apply to drive for RMH Cars. A reviewer checks your details and licence before your first ride.' }],
    links: [
      { rel: 'stylesheet', href: rideCss },
      { rel: 'stylesheet', href: driveCss },
    ],
  }),
  component: DrivePage,
});
