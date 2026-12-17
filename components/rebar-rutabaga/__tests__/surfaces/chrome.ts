import type { Surface } from '../maximal.test';
export default {
  name: 'chrome',
  tsx: ['components/rebar-rutabaga/Chrome.tsx', 'components/rebar-rutabaga/Layout.tsx'],
  css: ['components/rebar-rutabaga/rr-chrome.css', 'components/rebar-rutabaga/rebar-rutabaga.css'],
  fonts: { route: 'app/routes/rebar-rutabaga.tsx', sheet: 'rebar-rutabaga.css' },
} satisfies Surface;
