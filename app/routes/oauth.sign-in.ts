/**
 * /oauth/sign-in: where the OAuth provider sends somebody who is not signed in yet. It hands on to /login, whatever way
 * they then sign in, and back to the app's request afterwards. See lib/auth/oauth-query.ts for why it goes in one word.
 */
import { createFileRoute } from '@tanstack/react-router';
import { defineHandler } from '@/lib/api/handler.server';
import { resumeAuthorizePath } from '@/lib/auth/oauth-query';

export const Route = createFileRoute('/oauth/sign-in')({
  server: {
    handlers: {
      GET: defineHandler({ auth: 'none' }, ({ request }) => {
        const back = resumeAuthorizePath(new URL(request.url).search);
        return new Response(null, {
          status: 302,
          headers: { Location: `/login?callbackURL=${encodeURIComponent(back)}`, 'Cache-Control': 'no-store' },
        });
      }),
    },
  },
});
