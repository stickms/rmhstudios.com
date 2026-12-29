import { apiRoute } from '@/lib/api/route.server';
import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { implement } from '@/lib/api/implement.server';
import { getStoreProductsApi } from '@/lib/listings/store.contract';
import { latestProducts } from '@/lib/listings/product.server';

/** GET /api/store/products: the Store's Products tab (the React loader reads the same function). */
export const route = apiRoute('/api/store/products', {
  GET: implement(getStoreProductsApi, { auth: 'none', cache: CACHE_POLICY.liveList }, async () =>
    Response.json({ products: await latestProducts() }),
  ),
});
