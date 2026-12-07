import { createFileRoute } from '@tanstack/react-router';
import { DrivePage } from '@/components/rmh-cars/DrivePage';

// The driver app, behind sign-in: no canonical, and not in the sitemap (lib/sitemap.ts, 'auth-gated').
export const Route = createFileRoute('/rmh-cars/drive')({
  head: () => ({ meta: [{ title: 'Drive with RMH | RMH Cars' }] }),
  component: DrivePage,
});
