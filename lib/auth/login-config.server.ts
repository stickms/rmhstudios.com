/**
 * Which provider buttons the sign-in page draws, and the Turnstile site key when bot checks are on. Both come from the
 * server's env vars. The React loader (`sign-in-providers.functions.ts`) and `GET /api/sign-in-config`, which the page
 * drawn by Rust asks, call this one.
 */
import { enabledSignInProviders } from '@/lib/auth/provider-config.server';
import type { LoginConfig } from '@/lib/auth/sign-in-config.contract';
import { turnstileSiteKey } from '@/lib/auth/turnstile.server';

export function loginConfig(): LoginConfig {
  return { providers: enabledSignInProviders(), turnstileSiteKey: turnstileSiteKey() };
}
