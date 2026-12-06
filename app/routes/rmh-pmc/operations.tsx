import { createFileRoute, redirect } from '@tanstack/react-router';

/** Operations became the top of the Newsroom. */
export const Route = createFileRoute('/rmh-pmc/operations')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-pmc/newsroom', statusCode: 301 });
  },
});
