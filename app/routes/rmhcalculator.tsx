/**
 * RMHCalculator — a full-featured graphing + scientific calculator whose every
 * answer and every plotted point is computed by DeepSeek (Reasoner or Chat), not
 * by any local math. Full-screen top-level route with an auth gate; keeps the
 * site theme tokens (usesSiteTheme in lib/catalog) so all themes work.
 */

import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequestSession } from '@/lib/auth-session.server';
import { buildMeta, buildCanonical } from '@/lib/seo';
import { RmhCalculatorApp } from '@/components/rmhcalculator/RmhCalculatorApp';
import rmhcalculatorCss from '@/components/rmhcalculator/rmhcalculator.css?url';
// The plotting bench sets its figures, keys and labels in Geist Mono and its maths in STIX Two Math, self-hosted
// (app/fonts/rmhcalculator.css) with `font-display: swap` over a metric-matched local fallback ('Geist Mono Fallback'),
// so a late arrival changes the letterforms and nothing else; the Geist Mono Latin file is preloaded. STIX Two Math is
// not: it is fetched the first time an echo is typeset, and the echo line reserves its block size.
import fontsCss from '@/app/fonts/rmhcalculator.css?url';
import geistMonoLatin from '@/app/fonts/vendor/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const checkAuth = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session?.user) throw redirect({ to: '/login', search: { callbackURL: '/rmhcalculator' } });
  return { user: session.user };
});

export const Route = createFileRoute('/rmhcalculator')({
  beforeLoad: () => checkAuth(),
  head: () => ({
    meta: buildMeta({
      title: 'RMH Calculator',
      description:
        'A scientific and graphing calculator. A reasoning model computes every answer and plots every curve, with its working shown as it goes.',
      path: '/rmhcalculator',
    }),
    links: [
      buildCanonical('/rmhcalculator'),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(geistMonoLatin),
      { rel: 'stylesheet', href: rmhcalculatorCss },
    ],
  }),
  component: RmhCalculatorApp,
});
