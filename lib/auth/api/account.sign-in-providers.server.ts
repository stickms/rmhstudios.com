/** GET /api/account/sign-in-providers: the providers this deploy offers, as /login and Security list them. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { listSignInProvidersApi } from '@/lib/auth/sign-in-providers.contract';
import { enabledSignInProviders } from '@/lib/auth/provider-config.server';

export const route = apiRoute('/api/account/sign-in-providers', {
  GET: implement(listSignInProvidersApi, { auth: 'optional', rateLimit: 'read' }, () => ({
    providers: enabledSignInProviders(),
  })),
});
