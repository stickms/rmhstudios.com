import { createFileRoute, redirect } from '@tanstack/react-router';

/** Operators became Careers. */
export const Route = createFileRoute('/rmh-pmc/operators')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-pmc/careers' as '/rmh-pmc', statusCode: 301 });
  },
});
