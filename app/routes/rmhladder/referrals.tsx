import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { ReferralBoard } from '@/components/rmhladder/ReferralBoard';
import { getRequestSession } from '@/lib/auth-session.server';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import holesCss from '@/components/rmhladder/referrals/holes.css?url';
import holesFonts from '@/app/fonts/rmhladder-referrals.css?url';
import vollkornLatin from '@/app/fonts/vendor/@fontsource-variable/vollkorn/files/vollkorn-latin-wght-normal.woff2?url';

const requireMember = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session?.user)
    throw redirect({ to: '/login', search: { callbackURL: '/rmhladder/referrals' } });
  return { ok: true as const };
});

export const Route = createFileRoute('/rmhladder/referrals')({
  loader: () => requireMember(),
  head: () => ({
    meta: [
      ...buildMeta({
        title: 'Referral Board | RMH Ladder',
        description: 'Offer a referral at your company, or ask a member for one.',
        path: '/rmhladder/referrals',
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
    links: [
      buildCanonical('/rmhladder/referrals'),
      { rel: 'stylesheet', href: holesFonts },
      preloadFont(vollkornLatin),
      { rel: 'stylesheet', href: holesCss },
    ],
  }),
  component: ReferralBoard,
});
