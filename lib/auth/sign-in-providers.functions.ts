/**
 * The login page's loader: which provider buttons to draw, and the Turnstile site key when bot checks are on.
 * Both are decided by server env vars (`provider-config.server.ts`, `turnstile.server.ts`), so the page asks
 * the server instead of baking them into the client bundle.
 */
import { createServerFn } from '@tanstack/react-start';
import type { SignInProviderId } from '@/lib/auth/providers';
import type { LoginConfig } from '@/lib/auth/sign-in-config.contract';

export type { LoginConfig };

export const getSignInProviders = createServerFn({
  method: 'GET',
}).handler(async (): Promise<SignInProviderId[]> => {
  const { enabledSignInProviders } = await import('@/lib/auth/provider-config.server');
  return enabledSignInProviders();
});

export const getLoginConfig = createServerFn({
  method: 'GET',
}).handler(async (): Promise<LoginConfig> => {
  const { loginConfig } = await import('@/lib/auth/login-config.server');
  return loginConfig();
});
