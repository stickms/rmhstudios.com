/**
 * The site footer, as the last panels of every track, on the deep tone: the wordmark very large in the
 * colour-shifting ink with the firm's line; the link groups running along the axis (Firm, Record, Connect); then
 * the disclaimer, the satire notice, the copyright line and the way back to RMH Studios. `<Tape>` renders it.
 */
import { useTranslation } from 'react-i18next';
import { Panel } from '../tape/Panel';
import { CapLink } from '../ui/CapLink';
import { Column, Columns } from '../ui/Columns';
import { SatireNotice } from '../ui/SatireNotice';

/** How many stops the footer adds to a page's count. */
export const FOOTER_STOPS = 1;

export function SiteFooter() {
  const { t } = useTranslation('c-rmh-capital');
  return (
    // The one site footer. It sits inside <main> (the track holds it), where a <footer> is no landmark of its own,
    // so the role is explicit.
    <footer className="rc-footer" role="contentinfo">
      <Panel tone="deep" className="rc-footer-mark" tick={t('ax-chrome-footer-tick', { defaultValue: 'Site index' })}>
        <p className="rc-footer-word rc-shift">{t('ax-chrome-wordmark', { defaultValue: 'RMH Capital' })}</p>
        <p className="rc-footer-motto rc-t-title">
          {t('hb-footer-motto', { defaultValue: 'Capital that waits is capital that compounds.' })}
        </p>
      </Panel>
      <Panel tone="deep" as="nav" className="rc-footer-links" label={t('ax-chrome-footer-nav', { defaultValue: 'Site' })}>
        <Columns>
          <Column size="narrow">
            <h2 className="rc-footer-h rc-t-axis">{t('footer-firm-heading', { defaultValue: 'Firm' })}</h2>
            <ul className="rc-footer-list">
              <li>
                <CapLink to="/rmh-capital/firm">{t('nav-our-firm', { defaultValue: 'Our Firm' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/businesses">{t('nav-businesses', { defaultValue: 'Businesses' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/strategy">{t('nav-strategy', { defaultValue: 'Strategy' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/history">{t('nav-history', { defaultValue: 'History' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/governance">{t('nav-governance', { defaultValue: 'Governance' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/careers">{t('nav-careers', { defaultValue: 'Careers' })}</CapLink>
              </li>
            </ul>
          </Column>
          <Column size="narrow">
            <h2 className="rc-footer-h rc-t-axis">{t('hb-footer-record', { defaultValue: 'Record' })}</h2>
            <ul className="rc-footer-list">
              <li>
                <CapLink to="/rmh-capital/deals">{t('nav-deals', { defaultValue: 'Deals' })}</CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/insights">{t('nav-insights', { defaultValue: 'Insights' })}</CapLink>
              </li>
              <li>
                <a href="/rmh-capital-board-book.html">{t('operating-atlas', { defaultValue: 'Operating Atlas' })}</a>
              </li>
            </ul>
          </Column>
          <Column size="narrow">
            <h2 className="rc-footer-h rc-t-axis">{t('footer-connect-heading', { defaultValue: 'Connect' })}</h2>
            <ul className="rc-footer-list">
              <li>
                <CapLink to="/rmh-capital/contact" search={{ type: 'Media' }}>
                  {t('media-inquiries', { defaultValue: 'Media inquiries' })}
                </CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
                  {t('banking-inquiries', { defaultValue: 'Banking inquiries' })}
                </CapLink>
              </li>
              <li>
                <CapLink to="/rmh-capital/careers">{t('open-roles', { defaultValue: 'Open roles' })}</CapLink>
              </li>
            </ul>
          </Column>
        </Columns>
      </Panel>
      <Panel tone="deep" size="read" as="div" className="rc-footer-legal">
        <p className="rc-t-small rc-footer-fine">
          {t('disclaimer', {
            defaultValue:
              'This website is for informational purposes only and does not constitute an offer to sell or a solicitation to buy securities. RMH Capital and its businesses provide services subject to applicable law and regulation; nothing herein is investment, legal, or tax advice. Certain content is illustrative. RMH Capital, RMHCombinator, and the RMH geometric mark are trademarks of RMH Capital LLC.',
          })}
        </p>
        <SatireNotice className="rc-footer-fine" />
        <div className="rc-footer-end">
          <span className="rc-t-small">
            {t('copyright', { defaultValue: '© 2026 RMH Capital LLC. All rights reserved.' })}
          </span>
          <a className="rc-cta rc-cta--line" href="/">
            <span className="rc-cta-label">
              {t('ax-chrome-back-studios', { defaultValue: 'Back to RMH Studios' })}
            </span>
          </a>
        </div>
      </Panel>
    </footer>
  );
}
