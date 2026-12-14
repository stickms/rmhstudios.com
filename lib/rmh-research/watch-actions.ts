/** A member's watch writes, kept out of `.tsx` files (`useeffect-fetch-ratchet`). */
import { api } from '@/lib/contract/client';
import { watchAddApi, watchRemoveApi, watchUpdateApi } from './watches.contract';

/** Watch a set of picks (the topics page's `pick=`); watching it again turns its email back on. */
export const addWatch = (pick: string) => api(watchAddApi, { body: { pick } });

export const setWatchEmail = (id: string, email: boolean) => api(watchUpdateApi, { body: { id, email } });

export const removeWatch = (id: string) => api(watchRemoveApi, { query: { id } });
