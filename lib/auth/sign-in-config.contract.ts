import { endpoint } from '@/lib/contract/endpoint';
import type { SignInProviderId } from '@/lib/auth/providers';

export interface LoginConfig {
  providers: SignInProviderId[];
  /** Cloudflare Turnstile public site key; null when bot checks are off. */
  turnstileSiteKey: string | null;
}

export const signInConfigApi = endpoint<{ res: LoginConfig }>()({
  method: 'GET',
  path: '/api/sign-in-config',
});
