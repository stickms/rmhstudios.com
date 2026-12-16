/**
 * RMH Type Layout Route — Auth Gate + Theme Shell
 */

import { createFileRoute, Outlet, redirect } from '@tanstack/react-router';
import { appRouteHead } from '@/lib/seo-catalog';
import { createServerFn } from '@tanstack/react-start';
import { getRequestSession } from '@/lib/auth-session.server';
import RmhTypeShell from '@/components/rmhtype/RmhTypeShell';
import rmhtypeCss from '@/components/rmhtype/rmhtype.css?url';
// The wash's display faces (Newsreader, Fraunces), self-hosted; each app sets one of them, so only that
// face downloads. See components/shared/app-wash.css.
import washFontsCss from '@/app/fonts/app-wash.css?url';
// The display face is `font-display: optional`, so it is preloaded or a first visit never shows it.
import displayLatin from '@/app/fonts/vendor/@fontsource-variable/newsreader/files/newsreader-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const checkAuth = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session?.user) throw redirect({ to: '/login', search: { callbackURL: '/rmhtype' } });
  return { user: session.user };
});

export const Route = createFileRoute('/rmhtype')({
  beforeLoad: () => checkAuth(),
  head: () => appRouteHead('rmhtype', { links: [
      { rel: 'stylesheet', href: washFontsCss },
      preloadFont(displayLatin),
      { rel: 'stylesheet', href: rmhtypeCss },
    ] }),
  component: () => (
    <RmhTypeShell>
      <Outlet />
    </RmhTypeShell>
  ),
});
