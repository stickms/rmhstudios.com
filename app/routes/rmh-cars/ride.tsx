import { createFileRoute } from '@tanstack/react-router';
import { RidePage } from '@/components/rmh-cars/RidePage';
import rideCss from '@/components/rmh-cars/pages/ride.css?url';

// The rider app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/ride')({
  head: () => ({
    meta: [{ title: 'Request a ride | RMH Cars' }, { name: 'description', content: 'Set a pickup and a drop-off, then ask for a ride with RMH Cars now or schedule one for later.' }],
    links: [
      { rel: 'stylesheet', href: rideCss },
    ],
  }),
  component: RidePage,
});
