/** The "Wiki" row on a community's page (s09-04): one row on a hairline with the number of pages and a chevron. */
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ChevronRight } from 'lucide-react';
import { apiQuery } from '@/lib/contract/client';
import { listCommunityPagesApi } from '@/lib/communities/pages.contract';

/** `canEdit` (a moderator) keeps the row on an empty wiki, as the way in to write its first page; others see no dead end. */
export function WikiRow({ slug, canEdit = false }: { slug: string; canEdit?: boolean }) {
  const { t } = useTranslation('community-wiki');
  const pages = useQuery({
    ...apiQuery(listCommunityPagesApi, { query: { communitySlug: slug } }),
    select: (data) => ('pages' in data ? data.pages.length : 0),
    staleTime: 60_000,
  });
  // The list is a 404 for anyone who may not read it (a private community, a banned member): no row then.
  if (pages.isError || pages.data === undefined) return null;
  if (pages.data === 0 && !canEdit) return null;
  return (
    <div className="mb-4 border-b border-(--lq-rule)">
      <Link
        to={`/c/${slug}/wiki` as string}
        className="flex min-h-14 items-center justify-between gap-3 rounded-(--lq-media-radius) px-1 hover:bg-(--lq-pool)"
      >
        <span className="text-body font-semibold text-site-text">{t('row-title', { defaultValue: 'Wiki' })}</span>
        <span className="t-meta inline-flex items-center gap-1">
          {t('row-count', {
            count: pages.data,
            defaultValue_one: '{{count}} page',
            defaultValue_other: '{{count}} pages',
          })}
          <ChevronRight aria-hidden className="size-4 rtl:-scale-x-100" />
        </span>
      </Link>
    </div>
  );
}
