/** /oauth/ask: where the OAuth provider sends somebody to be asked. Hands on to the page, with the signed request as one word. */
import { createFileRoute } from '@tanstack/react-router';
import { defineHandler } from '@/lib/api/handler.server';
import { packOAuthQuery } from '@/lib/auth/oauth-query';

export const Route = createFileRoute('/oauth/ask')({
  server: {
    handlers: {
      GET: defineHandler({ auth: 'none' }, ({ request }) => {
        const q = packOAuthQuery(new URL(request.url).search);
        return new Response(null, {
          status: 302,
          headers: { Location: `/oauth/consent?q=${q}`, 'Cache-Control': 'no-store' },
        });
      }),
    },
  },
});
