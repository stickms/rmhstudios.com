import { createFileRoute, redirect } from '@tanstack/react-router';

/** The old intelligence page: Intelligence is now a capability umbrella with its own page. */
export const Route = createFileRoute('/rmh-pmc/intelligence')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-pmc/capabilities/$id', params: { id: 'intelligence' }, statusCode: 301 });
  },
});
