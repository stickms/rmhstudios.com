/**
 * The apps that may offer "Sign in with RMH Studios". A new one is a row here: there is no self-service registration.
 *
 * An app that people install is `native`: it can keep no secret, so it has none and proves itself with PKCE, and it
 * listens on the player's own computer. The port in its redirect address may be any (RFC 8252).
 */
export const OAUTH_SCOPES = ['openid', 'profile', 'offline_access', 'worlds'] as const;

export type OAuthScope = (typeof OAUTH_SCOPES)[number];

export interface OAuthApp {
  clientId: string;
  name: string;
  uri: string;
  type: 'native' | 'web';
  redirectUris: string[];
  scopes: readonly OAuthScope[];
}

export const OAUTH_APPS: readonly OAuthApp[] = [
  {
    clientId: 'industrial-messiah',
    name: 'Industrial Messiah',
    uri: 'https://github.com/rmhstudios/industrial-messiah',
    type: 'native',
    redirectUris: ['http://127.0.0.1/callback'],
    scopes: OAUTH_SCOPES,
  },
];

export function oauthApp(clientId: string): OAuthApp | undefined {
  return OAUTH_APPS.find((app) => app.clientId === clientId);
}
