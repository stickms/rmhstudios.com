import { createFileRoute, redirect } from '@tanstack/react-router';

export const Route = createFileRoute('/rmh-capital/governance')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-capital/team', statusCode: 301 });
  },
});
