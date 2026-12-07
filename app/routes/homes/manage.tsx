/**
 * `/homes/manage`: the key cabinet. Everything RMHHomes keeps for you (your listings, saved homes, alerts) as three rows
 * of keys on one board. `?tab=` names the row that is lit; the old `/homes/saved` and `/homes/watches` URLs redirect in.
 */
import { useCallback } from 'react';
import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { KeyCabinet, type ManageTab } from '@/components/homes/manage/KeyCabinet';
import manageCss from '@/components/homes/pages/manage.css?url';
import fontsCss from '@/app/fonts/homes-manage.css?url';
import heptaLatin from '@/app/fonts/vendor/@fontsource-variable/hepta-slab/files/hepta-slab-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const HOMES_TABS = ['listings', 'saved', 'alerts'] as const;

export const Route = createFileRoute('/homes/manage')({
  head: () => ({
    meta: [{ title: 'RMHHomes — Your homes' }, { name: 'robots', content: 'noindex' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(heptaLatin), { rel: 'stylesheet', href: manageCss }],
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: ManageTab } =>
    HOMES_TABS.includes(search.tab as ManageTab) ? { tab: search.tab as ManageTab } : {},
  component: HomesManagePage,
});

function HomesManagePage() {
  const { t } = useTranslation('site');
  const { data: session, isPending } = useSession();
  const { tab = 'listings' } = Route.useSearch();
  const navigate = useNavigate();
  const setTab = useCallback((next: ManageTab) => void navigate({ to: '/homes/manage', search: { tab: next }, replace: true }), [navigate]);

  if (isPending) {
    return (
      <div className="hm-page hm-p-manage km">
        <div className="km-in">
          <h1 className="km-h1">{t('homes-manage-title', { defaultValue: 'Your homes' })}</h1>
          <p className="km-note" role="status">{t('homes-manage-loading', { defaultValue: 'Opening the cabinet…' })}</p>
        </div>
      </div>
    );
  }
  if (!session) {
    return (
      <div className="hm-page hm-p-manage km">
        <div className="km-in">
          <h1 className="km-h1">{t('homes-manage-title', { defaultValue: 'Your homes' })}</h1>
          <p className="km-note">
            <b>{t('homes-manage-signin', { defaultValue: 'Sign in to see your listings, saved homes and alerts.' })}</b>
          </p>
          <Link to="/login" search={{ callbackURL: '/homes/manage' }} className="km-new">
            {t('homes-signin-cta', { defaultValue: 'Sign in' })}
          </Link>
        </div>
      </div>
    );
  }
  return <KeyCabinet tab={tab} onTab={setTab} />;
}
