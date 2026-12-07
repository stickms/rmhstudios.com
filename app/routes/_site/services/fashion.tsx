import { createFileRoute, redirect } from '@tanstack/react-router';

/**
 * /services/fashion — RMH Fashion moved out of the site shell to a site of its own at /rmh-fashion (the 2026-12
 * hyperbaroque rebuild). The 3D studio it showed is /rmh-fashion/studio; old links land on the new home.
 */
export const Route = createFileRoute('/_site/services/fashion')({
  beforeLoad: () => {
    throw redirect({ to: '/rmh-fashion', statusCode: 301 });
  },
});
