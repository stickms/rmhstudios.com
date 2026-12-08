/**
 * The end of every tape: one screen of deep green, and nothing after it. Three bands on the content grid, spread so
 * the gaps between them are equal:
 *
 * - the name: the hexagon mark in 3D (scene/hex/HexMark, the flat mark as its still) beside the full wordmark in the
 *   shader ink, the largest thing on the screen;
 * - the index, four equal columns of three grid columns each: the line "Capital at every scale." then Firm, Record
 *   and Connect, set at one size that follows the screen's height;
 * - the foot: the disclaimer, the satire notice (this is the only place it appears), the copyright line and "Back to
 *   RMH Studios", the screen's one hero glass control.
 *
 * `<Tape>` renders it as the track's last panel. It is exactly one screen wide, so the tape's farthest position is
 * its start: End lands on it, Forward is then disabled and the count reads n / n. Once the rail's marker is over it,
 * useTape sets `data-rc-end` on the tape and the top bar and rail take the deep tokens (styles/chrome.css). On a
 * phone it scrolls down inside itself for the legal lines.
 */
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { glassClass } from '../glass/Glass';
import { useGlass } from '../glass/useGlass';
import { Ink } from '../ink/Ink';
import { HexMark } from '../scene/hex/HexMark';
import { Panel } from '../tape/Panel';
import { CapLink } from '../ui/CapLink';
import { CtaArrow } from '../ui/Cta';
import { SatireNotice } from '../ui/SatireNotice';

/** How many stops the end panel adds to a page's count. */
export const END_STOPS = 1;

/** "RMH Capital" as two words, so a phone can set it on two lines. */
function splitWord(word: string): [string, string] {
  const i = word.indexOf(' ');
  return i > 0 ? [word.slice(0, i), word.slice(i + 1)] : [word, ''];
}

/** The way out of the microsite: a plain link (RMH Studios is not a route of this site), in solid hero glass. */
function BackToStudios() {
  const { t } = useTranslation('c-rmh-capital');
  const ref = useRef<HTMLAnchorElement>(null);
  useGlass(ref, 'cta-hero');
  return (
    <a ref={ref} className={`rc-cta rc-cta--solid ${glassClass('solid')} rc-endp-back`} href="/">
      <span className="rc-cta-label">{t('ax-chrome-back-studios', { defaultValue: 'Back to RMH Studios' })}</span>
      <CtaArrow />
    </a>
  );
}

export function EndPanel() {
  const { t } = useTranslation('c-rmh-capital');
  const [w1, w2] = splitWord(t('ax-chrome-wordmark', { defaultValue: 'RMH Capital' }));
  return (
    // The one site footer. It sits inside <main> (the track holds it), where a <footer> is no landmark of its own, so
    // the role is explicit.
    <Panel
      as="footer"
      role="contentinfo"
      size="screen"
      tone="deep"
      className="rc-endp"
      end
      tick={t('ax-chrome-footer-tick', { defaultValue: 'Site index' })}
    >
      <div className="rc-endp-word-row">
        {/* Decorative: the wordmark beside it names the firm. */}
        <HexMark tone="deep" className="rc-endp-hex" />
        <Ink as="p" hero className="rc-end-word">
          <span>{w1}</span>
          {w2 ? (
            <>
              {' '}
              <span>{w2}</span>
            </>
          ) : null}
        </Ink>
      </div>
      <div className="rc-endp-index">
        <p className="rc-endp-motto">{t('ax-chrome-motto', { defaultValue: 'Capital at every scale.' })}</p>
        <nav className="rc-endp-nav" aria-label={t('ax-chrome-footer-nav', { defaultValue: 'Site' })}>
          <div className="rc-endp-group rc-endp-firm">
            <h2 className="rc-endp-h rc-t-small">{t('footer-firm-heading', { defaultValue: 'Firm' })}</h2>
            <ul>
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
          </div>
          <div className="rc-endp-group">
            <h2 className="rc-endp-h rc-t-small">{t('hb-footer-record', { defaultValue: 'Record' })}</h2>
            <ul>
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
          </div>
          <div className="rc-endp-group">
            <h2 className="rc-endp-h rc-t-small">{t('footer-connect-heading', { defaultValue: 'Connect' })}</h2>
            <ul>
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
            </ul>
          </div>
        </nav>
      </div>
      <div className="rc-endp-foot rc-t-small">
        <p className="rc-endp-legal">
          {t('disclaimer', {
            defaultValue:
              'This website is for informational purposes only and does not constitute an offer to sell or a solicitation to buy securities. RMH Capital and its businesses provide services subject to applicable law and regulation; nothing herein is investment, legal, or tax advice. Certain content is illustrative. RMH Capital, RMHCombinator, and the RMH geometric mark are trademarks of RMH Capital LLC.',
          })}
        </p>
        <SatireNotice className="rc-endp-notice" />
        <p className="rc-endp-copy">
          {t('copyright', { defaultValue: '© 2026 RMH Capital LLC. All rights reserved.' })}
        </p>
        <BackToStudios />
      </div>
    </Panel>
  );
}
