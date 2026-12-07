/**
 * /elections/forecast: a campaign poster you paint. One flat ground, a slab-serif "CALL IT" at poster size, the
 * electoral map as a field of pin-back buttons you flip, a tally strip with a 270-style bar, the share bar, and the
 * prediction markets set as a ledger on paper below. A shared link (`?p=`) decodes to the sender's buttons and the
 * title becomes "Their call".
 */
import { useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { SITE_URL } from '@/lib/seo';
import { useElectionsLive } from './context';
import { ElLink } from './Layout';
import { GeneralGate } from './GeneralGate';
import { Skel } from './Skel';
import { PredictionPainter } from '../PredictionPainter';
import { MarketsPanel } from '../MarketsPanel';
import { ShareBar } from '../ShareBar';
import { HOST_NAME } from '../BriefingPortrait';
import { GRID_COLS, TILE_POS } from '@/lib/elections/tilegrid';

/**
 * The painter before there is anything to paint: the fifty tiles outlined and unpainted (not interactive, hidden from
 * assistive tech) under one line in the page's display face. A snapshot with no races is the normal state until the
 * results feed lists the cycle's races; the hatch is only for a snapshot still on its way.
 */
function GhostPainter({ title }: { title: string }) {
  const { t } = useTranslation('c-elections');
  return (
    <div className="fc-ghost">
      <div className="fc-ghost__map" aria-hidden style={{ ['--cols' as string]: GRID_COLS }}>
        {Object.entries(TILE_POS).map(([postal, [row, col]]) => (
          <span key={postal} style={{ gridRow: row + 1, gridColumn: col + 1 }}>
            {postal}
          </span>
        ))}
      </div>
      <div className="fc-ghost__say">
        <p className="fc-ghost__line">{t('forecast.empty', { defaultValue: 'The map opens when the candidates are set' })}</p>
        <p className="fc-ghost__rule">
          {t('forecast.emptyRule', {
            defaultValue: 'The painter fills as soon as the results feed lists races for {{title}}. Until then there is nothing to call.',
            title,
          })}
        </p>
      </div>
    </div>
  );
}

export function ForecastPage() {
  const { t } = useTranslation('c-elections');
  const { snapshot, hasData, offices, cycle, param, headline } = useElectionsLive();
  const search = useSearch({ from: '/elections' });
  const shared = !!search.p;
  return (
    <div className="pg" data-page="forecast">
      <div className="pg__in">
        <header className="fc-head">
          <p className="fc-kick">
            {cycle.title} · {shared ? t('forecast.sharedKick', { defaultValue: 'A shared map' }) : t('predict.eyebrow', { defaultValue: 'Call it' })}
          </p>
          <h1>{shared ? t('forecast.their', { defaultValue: 'Their call' }) : t('forecast.callit', { defaultValue: 'Call it' })}</h1>
          <p className="fc-lede">
            {shared
              ? t('forecast.sharedLede', {
                  defaultValue: 'This is how they called it. It is graded live as races are called. Paint your own below and get graded too.',
                })
              : t('predict.lede', { defaultValue: 'Make your calls, share the link, get graded as races are called.' })}
          </p>
          <figure className="fc-host">
            <img src="/elections/briefer-3.webp" alt="" width={406} height={571} decoding="async" suppressHydrationWarning />
            <figcaption>
              <b>{HOST_NAME}</b>
              <span>{t('portrait.role', { defaultValue: 'Briefing Room host' })}</span>
              <span>
                {t('portrait.generated', {
                  defaultValue: 'Named with his agreement. The summaries on this site are generated automatically from the live numbers.',
                })}
              </span>
            </figcaption>
          </figure>
        </header>

        <GeneralGate>
          <section id="predict" className="fc-poster" aria-label={t('site.forecast.painter', { defaultValue: 'The predictor' })}>
            {snapshot && hasData ? (
              <PredictionPainter
                year={cycle.year}
                cycle={param}
                races={snapshot.races}
                chambers={snapshot.chambers}
                offices={offices}
              />
            ) : snapshot ? (
              <GhostPainter title={cycle.title} />
            ) : (
              <Skel />
            )}
          </section>
          <div className="fc-after">
            <p>
              {t('site.forecast.leagueLine', { defaultValue: 'Want a scoreboard?' })}{' '}
              <ElLink section="leagues">{t('site.forecast.leagueLink', { defaultValue: 'Start or join a friends league' })}</ElLink>
            </p>
            <div className="fc-live">
              <p>{t('share.board', { defaultValue: 'Share the live board' })}</p>
              <ShareBar url={`${SITE_URL}/elections?cycle=${param}`} text={headline ?? cycle.title} />
            </div>
          </div>
          <section id="markets" className="fc-ledger" aria-labelledby="fc-mk-h">
            <header>
              <p className="fc-kick">{t('markets.eyebrow', { defaultValue: 'Put coins on it' })}</p>
              <h2 id="fc-mk-h">{t('forecast.markets', { defaultValue: 'The markets' })}</h2>
              <p>{t('markets.lede', { defaultValue: 'Back your call with coins. Odds move with every trade.' })}</p>
            </header>
            <MarketsPanel cycle={param} />
          </section>
        </GeneralGate>
      </div>
    </div>
  );
}
