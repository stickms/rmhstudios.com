import { createFileRoute, redirect } from '@tanstack/react-router';

/** Invites that Industrial Messiah 0.5.5 and 0.5.6 hand out. */
export const Route = createFileRoute('/im/join_/$code')({
  beforeLoad: ({ params }) => {
    throw redirect({ to: '/join/$code', params, statusCode: 301 });
  },
});
