import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { ReferralBoard } from '@/components/rmhladder/ReferralBoard';
import { getRequestSession } from '@/lib/auth-session.server';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import serifLatin from '@/app/fonts/vendor/@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url';
import holesCss from '@/components/rmhladder/referrals/holes.css?url';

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
      preloadFont(serifLatin),
      { rel: 'stylesheet', href: holesCss },
    ],
  }),
  component: ReferralBoard,
});
