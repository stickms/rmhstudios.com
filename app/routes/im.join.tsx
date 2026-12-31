import { createFileRoute, redirect } from '@tanstack/react-router';

/** Where typing a code was when only one game had worlds. */
export const Route = createFileRoute('/im/join')({
  beforeLoad: () => {
    throw redirect({ to: '/join', statusCode: 301 });
  },
});
