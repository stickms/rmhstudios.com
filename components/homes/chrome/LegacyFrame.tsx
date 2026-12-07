/**
 * The frame the post and manage pages wear until their own designs land (the yard sign and the key cabinet): the
 * paper ground, a title with a way back, and the site's controls re-pointed to paper by `.hm-p-submit`/`.hm-p-manage`
 * (components/homes/homes.css). It replaces `PageLayout`, which belongs to the main site's shell.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';

export function HomesLegacyFrame({
  page,
  title,
  backTo,
  backLabel,
  headerRight,
  children,
}: {
  page: 'submit' | 'manage';
  title: string;
  backTo?: '/homes';
  backLabel?: string;
  headerRight?: ReactNode;
  children: ReactNode;
}) {
  const { t } = useTranslation('c-homes');
  return (
    <div className={`hm-page hm-legacy hm-p-${page}`}>
      <div className="hm-legacy-in">
        <header className="hm-legacy-head">
          <h1 className="hm-legacy-h">{title}</h1>
          {backTo ? (
            <Link to={backTo} className="hm-legacy-back">
              <span aria-hidden="true">← </span>
              {backLabel ?? t('legacy-back', { defaultValue: 'Back to browse' })}
            </Link>
          ) : null}
          {headerRight ? <div className="hm-legacy-right">{headerRight}</div> : null}
        </header>
        {children}
      </div>
    </div>
  );
}
