import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { cn } from '@/lib/utils';
import './lockdown.css';

/**
 * The one document frame for /terms, /privacy, /cookies, /copyright and /security. They are pages of the site, inside
 * the Steel shell like every other (sidebar, margin, page title from `PageLayout`), and their body is prose on the page
 * ground: no panel, no page chrome of their own. `children` is the document's headings, paragraphs and lists, styled by
 * `.legal-content__body` (lockdown.css); the security page passes `stacked`, which stacks its own sections with a gap.
 * Every document sits in the shell's one reading column; none takes a wider frame.
 */
export function LegalLayout({
  title,
  updatedDate,
  stacked,
  children,
}: {
  title: string;
  updatedDate?: string;
  /** Stack the document's own sections with a gap (the security page), instead of running them as one prose flow. */
  stacked?: boolean;
  children: ReactNode;
}) {
  const { t } = useTranslation('c-lockdown');
  return (
    <PageLayout
      title={title}
      description={
        updatedDate
          ? t('last-updated', { defaultValue: 'Last updated: {{date}}', date: updatedDate })
          : undefined
      }
    >
      <article className={cn('legal-content__body', stacked && 'flex flex-col gap-8')}>{children}</article>
    </PageLayout>
  );
}
