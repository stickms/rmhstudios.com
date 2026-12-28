import type { LocaleDocument } from '@/components/i18n/document-locale';
import { localizeHead } from '@/components/i18n/localized-head';
import type { LocaleBundle } from '@/lib/i18n/resources';
import { localeRewrite } from '@/lib/i18n/localized-paths';
import { type UrlLocale, withUrlLocale } from '@/lib/i18n/url-locale';

// One chunk for everything only a language's own address, or a change of language, needs.
export { switchLocale } from '@/components/i18n/switch-locale';

/** What a document at `/<locale>/…` does differently. Loaded on prefixed addresses only (document-locale.ts). */
export function createLocaleDocument(locale: UrlLocale): LocaleDocument {
  // Kept for the life of the document (one request on the server): a root loader refetch that failed in the browser
  // carries no catalogue, and the title must not fall back to English under the reader.
  let copy: LocaleBundle[string] | undefined;
  return {
    locale,
    rewrite: localeRewrite(locale),
    publicPath: (path) => withUrlLocale(locale, path),
    head: (tags, rootData) => {
      copy = (rootData as { i18nResources?: LocaleBundle | null } | undefined)?.i18nResources?.seo ?? copy;
      return localizeHead(tags, locale, copy);
    },
  };
}
