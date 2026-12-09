import { createFileRoute, redirect } from '@tanstack/react-router';

// Strategy and the platform section became one page, Our platform.
export const Route = createFileRoute('/rmh-capital/strategy')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-capital/platform', statusCode: 301 });
  },
});
