/**
 * Who is calling, by the access token of an app they signed in to. For the few endpoints an app may use: they name the
 * scope they need. The site's own endpoints never look here, so a token opens nothing else.
 */
import { createHash } from 'node:crypto';
import { db } from '@/lib/db.server';
import type { OAuthScope } from '@/lib/auth/oauth-clients';

/** As the provider stores it: SHA-256, base64url. */
export function hashOAuthToken(token: string): string {
  return createHash('sha256').update(token).digest('base64url');
}

export function bearerToken(request: Request): string | null {
  const match = /^Bearer ([\w.~+/=-]{16,512})$/i.exec(request.headers.get('authorization') ?? '');
  return match?.[1] ?? null;
}

export async function userOfToken(request: Request, scope: OAuthScope): Promise<string | null> {
  const token = bearerToken(request);
  if (!token) return null;
  const row = await db.oauthAccessToken.findUnique({
    where: { token: hashOAuthToken(token) },
    select: { userId: true, expiresAt: true, revoked: true, scopes: true },
  });
  if (!row?.userId || row.revoked || row.expiresAt.getTime() <= Date.now()) return null;
  return row.scopes.includes(scope) ? row.userId : null;
}
