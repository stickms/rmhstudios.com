import { createFileRoute, redirect } from '@tanstack/react-router';

/** The old newsroom index: the page is now Operations. Articles keep their /rmh-pmc/newsroom/<slug> address. */
export const Route = createFileRoute('/rmh-pmc/newsroom/')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-pmc/operations', statusCode: 301 });
  },
});
