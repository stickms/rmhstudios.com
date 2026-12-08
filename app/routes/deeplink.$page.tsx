import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { LEGACY_REDIRECTS } from '@/lib/deeplink/site';

/**
 * Every page of RMH Deeplink has a static route file of its own (`app/routes/deeplink/<page>.tsx`), which TanStack
 * ranks ahead of this one. What is left for `/deeplink/$page` is the nine addresses of the retired raw-HTML site,
 * which answer 301 with their closest new page, and every other single segment, which is a 404 inside the microsite.
 */
export const Route = createFileRoute('/deeplink/$page')({
  beforeLoad: ({ params }) => {
    const moved = LEGACY_REDIRECTS[params.page];
    if (moved) throw redirect({ href: moved, statusCode: 301 });
    throw notFound();
  },
});
