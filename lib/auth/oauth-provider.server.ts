/**
 * Sign in with RMH Studios: the site as an OAuth 2.1 and OpenID Connect provider (docs/hosted-worlds.md).
 *
 * `@better-auth/oauth-provider` does the protocol. What is ours: which apps there are (`oauth-clients.ts`, written to the
 * table on first use), which of the plugin's endpoints answer at all, and how long tokens live.
 */
import { oauthProvider } from '@better-auth/oauth-provider';
import { jwt } from 'better-auth/plugins';
import { db } from '@/lib/db.server';
import { OAUTH_APPS, OAUTH_SCOPES } from '@/lib/auth/oauth-clients';

/**
 * Endpoints of the two plugins that nobody may call. Apps and resources are managed in code, and `/token` would turn a
 * session cookie into a signed token that outlives it.
 */
export const OAUTH_DISABLED_PATHS = [
  '/token',
  '/oauth2/register',
  '/oauth2/create-client',
  '/oauth2/get-client',
  '/oauth2/get-clients',
  '/oauth2/update-client',
  '/oauth2/client/rotate-secret',
  '/oauth2/client/rotate-keys',
  '/oauth2/delete-client',
  '/oauth2/update-consent',
  '/admin/oauth2/create-client',
  '/admin/oauth2/update-client',
  '/admin/oauth2/resources',
] as const;

/** Seconds. An access token is asked for on every call, so it is short. A refresh token lasts while the app is used. */
export const ACCESS_TOKEN_SECONDS = 60 * 60;
export const REFRESH_TOKEN_SECONDS = 60 * 60 * 24 * 60;

function plugins() {
  return [
    // Signs ID tokens. No header with a token on every session read.
    jwt({ disableSettingJwtHeader: true }),
    oauthProvider({
      scopes: [...OAUTH_SCOPES],
      // Both hand on to the pages people see, see app/routes/oauth.sign-in.ts and oauth.ask.ts.
      loginPage: '/oauth/sign-in',
      consentPage: '/oauth/ask',
      grantTypes: ['authorization_code', 'refresh_token'],
      accessTokenExpiresIn: ACCESS_TOKEN_SECONDS,
      refreshTokenExpiresIn: REFRESH_TOKEN_SECONDS,
      // A game whose answer got lost on a bad line asks again with the same token. That is no theft.
      refreshTokenReuseInterval: 30,
      clientPrivileges: () => false,
      resourcePrivileges: () => false,
    }),
  ] as const;
}

/**
 * None without `BETTER_AUTH_URL`: the provider signs its own address into every answer, and throws at the start when it
 * has none. That would take every other way to sign in with it.
 */
export function oauthPlugins(): ReturnType<typeof plugins> {
  return process.env.BETTER_AUTH_URL ? plugins() : ([] as unknown as ReturnType<typeof plugins>);
}

let written: Promise<void> | null = null;

/** Writes the apps of `oauth-clients.ts` to the table, once for each process. A failure is tried again on the next call. */
export function ensureOAuthApps(): Promise<void> {
  written ??= writeApps().catch((error: unknown) => {
    written = null;
    throw error;
  });
  return written;
}

async function writeApps(): Promise<void> {
  const now = new Date();
  for (const app of OAUTH_APPS) {
    const row = {
      name: app.name,
      uri: app.uri,
      applicationType: app.type,
      redirectUris: app.redirectUris,
      scopes: [...app.scopes],
      grantTypes: ['authorization_code', 'refresh_token'],
      responseTypes: ['code'],
      tokenEndpointAuthMethod: 'none',
      requirePKCE: true,
      skipConsent: false,
      disabled: false,
      updatedAt: now,
    };
    await db.oauthClient.upsert({
      where: { clientId: app.clientId },
      create: { clientId: app.clientId, createdAt: now, ...row },
      update: row,
    });
  }
}
