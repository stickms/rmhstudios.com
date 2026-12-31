/** Which providers this deploy offers. Public: /login draws a button for each. */
import { endpoint } from '@/lib/contract/endpoint';
import type { SignInProviderId } from '@/lib/auth/providers';

export const listSignInProvidersApi = endpoint<{ res: { providers: SignInProviderId[] } }>()({
  method: 'GET',
  path: '/api/account/sign-in-providers',
});
