import { endpoint } from '@/lib/contract/endpoint';

export interface ConnectedApp {
  clientId: string;
  name: string;
  since: string;
}

export const listConnectedAppsApi = endpoint<{ res: { apps: ConnectedApp[] } }>()({
  method: 'GET',
  path: '/api/account/apps',
});

export const endConnectedAppApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/account/apps/$clientId',
});

/** The provider's own endpoint: a yes or a no to what `/oauth/consent` asked. It answers where the browser goes next. */
export const answerConsentApi = endpoint<{ body: { accept: boolean; oauth_query: string }; res: { url: string } }>()({
  method: 'POST',
  path: '/api/auth/oauth2/consent',
});
