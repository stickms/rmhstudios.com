/** The apps a member has signed in to with their RMH Studios account, and ending that. */
import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';
import { oauthApp } from '@/lib/auth/oauth-clients';
import type { ConnectedApp } from '@/lib/auth/oauth-grants.contract';

export async function listConnectedApps(userId: string): Promise<ConnectedApp[]> {
  // bounded: one row per app in OAUTH_APPS
  const rows = await db.oauthConsent.findMany({
    where: { userId },
    select: { clientId: true, createdAt: true },
    orderBy: { createdAt: 'desc' },
  });
  return rows.map((row) => ({
    clientId: row.clientId,
    name: oauthApp(row.clientId)?.name ?? row.clientId,
    since: row.createdAt.toISOString(),
  }));
}

/** The same outside a transaction of the caller's: every app, all or nothing. */
export async function endAllGrants(userId: string): Promise<void> {
  await db.$transaction((tx) => endGrantsOf(tx, userId));
}

/** Ends every sign-in to one app, or to all of them. Works at once: tokens are read on every call. */
export async function endGrantsOf(tx: Db.Tx, userId: string, clientId?: string): Promise<void> {
  const where = clientId ? { userId, clientId } : { userId };
  await tx.oauthAccessToken.deleteMany({ where });
  await tx.oauthRefreshToken.deleteMany({ where });
  await tx.oauthConsent.deleteMany({ where });
}
