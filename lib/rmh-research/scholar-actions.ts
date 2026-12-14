/** The research pages' writes, kept out of `.tsx` files (`useeffect-fetch-ratchet`). */
import { api } from '@/lib/contract/client';
import { startRIndexApi } from './scholar.contract';

export const startRIndex = (id: string) => api(startRIndexApi, { body: { id } });
