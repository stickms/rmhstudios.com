import { createFileRoute } from '@tanstack/react-router';
import { auth } from "@/lib/auth";

const ALLOWED_ORIGINS = new Set([
  "https://rmhstudios.com",
  "https://www.rmhstudios.com",
]);

function withCors(response: Response, request: Request): Response {
  const origin = request.headers.get("origin");
  if (!origin || !ALLOWED_ORIGINS.has(origin)) return response;

  // Clone if headers are immutable (e.g. from Better Auth)
  const res = new Response(response.body, response);
  res.headers.set("Access-Control-Allow-Origin", origin);
  res.headers.set("Access-Control-Allow-Credentials", "true");
  res.headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
  res.headers.set("Access-Control-Allow-Headers", "Content-Type, Authorization");
  return res;
}

/**
 * Better Auth sets `no-store` on get-session alone: list-sessions (raw session
 * tokens), list-accounts, the passkey list and the rest answer with no
 * Cache-Control, and a response without one is stored by any CDN rule that makes
 * its URL cache-eligible (web cache deception, security audit 2026-12). So every
 * answer that names no policy is marked `private, no-store`; one that does keeps it.
 */
function withNoStore(response: Response): Response {
  if (response.headers.has("cache-control")) return response;
  try {
    response.headers.set("Cache-Control", "private, no-store");
    return response;
  } catch {
    // Immutable headers: rebuild around the same body.
    const res = new Response(response.body, response);
    res.headers.set("Cache-Control", "private, no-store");
    return res;
  }
}

export const Route = createFileRoute('/api/auth/$')({
  server: {
    handlers: {
      GET: async ({ request }) => {
        return withCors(withNoStore(await auth.handler(request)), request);
      },
      POST: async ({ request }) => {
        return withCors(withNoStore(await auth.handler(request)), request);
      },
      OPTIONS: async ({ request }) => {
        return withCors(await auth.handler(request), request);
      },
    },
  },
});
