import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { loginConfig } from '@/lib/auth/login-config.server';
import { signInConfigApi } from '@/lib/auth/sign-in-config.contract';

export const route = apiRoute('/api/sign-in-config', {
  GET: implement(signInConfigApi, { auth: 'none', rateLimit: 'read' }, () => loginConfig()),
});
