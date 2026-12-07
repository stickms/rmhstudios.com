/**
 * The head links of a page that still wears the older cathedral skin: its sheet, the effects kit's mechanics and the
 * Cormorant faces (the Latin file preloaded). Each not-yet-redesigned route spreads these into its own `head()`, so the
 * redesigned pages never download them. The last chunk of the redesign deletes this file and its sheets.
 */
import legacyCss from '@/components/rmh-datacenter/legacy.css?url';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import legacyFonts from '@/app/fonts/rmh-datacenter.css?url';
import cormorantLatin from '@/app/fonts/vendor/@fontsource-variable/cormorant/files/cormorant-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

export function legacyLinks() {
  return [
    { rel: 'stylesheet', href: legacyFonts },
    preloadFont(cormorantLatin),
    { rel: 'stylesheet', href: vfxCss },
    { rel: 'stylesheet', href: legacyCss },
  ];
}
