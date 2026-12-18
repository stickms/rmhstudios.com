import { createFileRoute, redirect } from '@tanstack/react-router';

// The credits page became the credits part of the sources sheet, which also lists the sources.
export const Route = createFileRoute('/rmh-research/credits')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-research/sources', hash: 'credits', statusCode: 301 });
  },
});
