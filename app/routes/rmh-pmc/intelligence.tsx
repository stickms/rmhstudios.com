import { createFileRoute, redirect } from '@tanstack/react-router';

/** The intelligence dispatches moved into the newsroom. */
export const Route = createFileRoute('/rmh-pmc/intelligence')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-pmc/newsroom' as '/rmh-pmc', statusCode: 301 });
  },
});
