import { createFileRoute } from '@tanstack/react-router';
import { RidePage } from '@/components/rmh-cars/RidePage';
import rideCss from '@/components/rmh-cars/pages/ride.css?url';

// The rider app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/ride')({
  head: () => ({
    meta: [{ title: 'Request a ride | RMH Cars' }],
    links: [
      { rel: 'stylesheet', href: rideCss },
    ],
  }),
  component: RidePage,
});
