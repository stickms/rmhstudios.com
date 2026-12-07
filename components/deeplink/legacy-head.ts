/**
 * The head links of the pages that have not been redesigned yet: the lapis-and-gilt sheet, its two faces and the shared
 * effects kit it still draws with. A redesigned page links its own sheet and faces from its route instead, so none of
 * this reaches it. Deleted with the last page that uses it.
 */
import legacyFontsCss from '@/app/fonts/deeplink-legacy.css?url';
import fellLatin from '@/app/fonts/vendor/@fontsource/im-fell-english/files/im-fell-english-latin-400-normal.woff2?url';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import legacyCss from './legacy.css?url';

export const legacyLinks = () =>
  [
    { rel: 'stylesheet', href: legacyFontsCss },
    preloadFont(fellLatin),
    { rel: 'stylesheet', href: vfxCss },
    { rel: 'stylesheet', href: legacyCss },
  ] as const;
