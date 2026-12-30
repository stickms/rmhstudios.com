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
