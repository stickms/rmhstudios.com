One file per rebuilt surface, default-exporting a `Surface` (see `../maximal.test.ts`):

```ts
import type { Surface } from '../maximal.test';
export default { name: 'menu', tsx: ['components/rebar-rutabaga/MenuPage.tsx'], css: ['components/rebar-rutabaga/pages/rr-menu.css'], fonts: { route: 'app/routes/rebar-rutabaga/menu/index.tsx', sheet: 'rr-menu.css' } } satisfies Surface;
```
