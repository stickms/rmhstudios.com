/**
 * The working app's frame: the page's name (and the way back from a job), then the reader's tabs as a flat strip,
 * then the page. Nothing here moves: the tabs and the title change instantly. Tables and forms are never animated.
 */
import type { ReactNode } from 'react';
import type { TFunction } from 'i18next';
import { Link } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { knownLabel } from '@/lib/i18n/known-label';
import { ladderNavLabels } from '../ladder-nav-labels';
import { Tabs, type TabItem } from '../ui/tabs';
import { ADMIN_NAV, PERSONAL_NAV, PUBLIC_NAV, activeAppTab, isJobDetailPath, ownsItsGround } from './nav';
import type { LadderViewer } from './Layout';

/** A tab's translated name: Offers and Insights from their own namespaces, the rest from the shared label map. */
export function deskLabel(t: TFunction, label: string): string {
  const key = label.toLowerCase();
  if (key === 'offers') return t('nav.offers', { ns: 'ladder-offers', defaultValue: 'Offers' });
  if (key === 'insights') return t('nav.insights', { ns: 'ladder-insights', defaultValue: 'Insights' });
  return knownLabel(ladderNavLabels(t), key) ?? label;
}

export function AppFrame({
  viewer,
  pathname,
  children,
}: {
  viewer: LadderViewer;
  pathname: string;
  children: ReactNode;
}) {
  const { t } = useTranslation(['site', 'ladder-offers', 'ladder-insights', 'c-rmhladder']);
  const items = [...PUBLIC_NAV, ...(viewer.isAuthenticated ? PERSONAL_NAV : []), ...(viewer.isAdmin ? ADMIN_NAV : [])];
  const tabs: TabItem[] = items.map(({ label, to, icon }) => ({ id: to, label: deskLabel(t, label), icon }));
  const current = activeAppTab(pathname, items);
  const jobDetail = isJobDetailPath(pathname);
  const own = ownsItsGround(pathname);
  const title = jobDetail
    ? t('ladder.jobDetails', { ns: 'c-rmhladder', defaultValue: 'Job details' })
    : current
      ? deskLabel(t, current.label)
      : t('brand', { ns: 'c-rmhladder', defaultValue: 'RMH Ladder' });

  const strip = (
    <div className={own ? 'lx-deskstrip' : 'lx-app__bar'}>
      <div className={own ? 'lx-deskstrip__inner' : 'lx-app__bar-in'}>
        <Tabs
          tabs={tabs}
          value={current?.to ?? ''}
          aria-label={t('ladder.navigation', { ns: 'site', defaultValue: 'RMH Ladder navigation' })}
          renderTab={(tab, props) => (
            <Link to={tab.id} id={props.id} aria-current={props['aria-current']} className={props.className}>
              {props.children}
            </Link>
          )}
        />
        {!viewer.isAuthenticated ? (
          <Link
            to="/login"
            search={{ callbackURL: pathname }}
            className="lx-btn lx-app__signin"
            data-variant="primary"
            data-size="sm"
          >
            {t('ladder.signIn', { ns: 'site', defaultValue: 'Sign in to save jobs' })}
          </Link>
        ) : null}
      </div>
    </div>
  );

  // A redesigned page carries its own ground, title and way back: the frame gives it the desk strip and steps aside.
  if (own) {
    return (
      <div className="lx-desk">
        {strip}
        {children}
      </div>
    );
  }

  return (
    <div className="lx-app">
      <div className="lx-app__cartouche">
        {jobDetail ? (
          <Link to="/rmhladder/jobs" className="lx-app__back">
            <ArrowLeft aria-hidden className="lx-flip-rtl" />
            {t('ladder.backToJobs', { ns: 'site', defaultValue: 'Back to jobs' })}
          </Link>
        ) : null}
        <h1 className="lx-app__title">{title}</h1>
      </div>
      {strip}
      <div className="lx-app__page rmhladder">{children}</div>
    </div>
  );
}
