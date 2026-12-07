import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowDown, Share2 } from 'lucide-react';
import { countdownTo, type Cycle, type Phase } from '@/lib/elections/calendar';
import { useNow } from './hooks';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { BriefingPortrait, HOST_NAME } from './BriefingPortrait';
import { Escutcheon, Laurel, RocailleCorner, Rosette, Swag } from './site/ornament';
import { ElLink } from './site/Layout';

const pad = (n: number) => String(n).padStart(2, '0');

/**
 * The overview's opening: a grand gilt cartouche with the election in display
 * type, the countdown to the first polls closing (or the live count) in a
 * laurelled medallion, the Briefing Room host, and the ways in.
 */
export function Hero({
  cycle,
  phase,
  serverTime,
  racesCalled,
  racesTotal,
  onShare,
}: {
  cycle: Cycle;
  phase: Phase;
  serverTime?: string;
  racesCalled: number;
  racesTotal: number;
  onShare: () => void;
}) {
  const { t } = useTranslation('c-elections');
  // A self-excluded member is not offered the coin markets (W8).
  const riskHidden = useRiskSurfacesHidden();
  const now = useNow(1000, serverTime);
  const cd = now ? countdownTo(cycle.date, now) : null;

  const kindWord =
    cycle.kind === 'midterm'
      ? t('hero.midterms', { defaultValue: 'Midterms' })
      : cycle.kind === 'presidential'
        ? t('hero.president', { defaultValue: 'President' })
        : t('site.hero.day', { defaultValue: 'Election Day' });

  // Counting down to the first polls CLOSING (6 p.m. Eastern), not to midnight: that is when results begin.
  const waiting = !!cd && cd.totalMs > 0 && (phase === 'upcoming' || phase === 'election-day');
  const live = !waiting && (phase === 'election-day' || phase === 'counting');

  return (
    <section className="el-hero" aria-labelledby="el-title">
      <Swag className="el-hero__swag" />
      <div className="el-wrap el-hero__in">
        <div className="el-hero__frame">
          <RocailleCorner className="el-corner--ss" />
          <RocailleCorner className="el-corner--se" />
          <RocailleCorner className="el-corner--es" />
          <RocailleCorner className="el-corner--ee" />
          <div className="el-hero__copy">
            <p className="el-hero__chips">
              <span className="el-chip el-chip--ink">{cycle.title}</span> <span className="el-chip">{cycle.date}</span>
            </p>
            <h1 id="el-title" className="el-display el-hero__title">
              <span className="el-hero__kicker">{t('site.hero.kicker', { defaultValue: 'The Republic Counts' })}</span>
              <span className="el-hero__year">
                {cycle.year} <em>{kindWord}</em>
              </span>
            </h1>
            <p className="el-hero__sub">
              {waiting
                ? t('hero.subUpcoming', {
                    defaultValue: 'Live results, calls and your own map — the moment the first polls close.',
                  })
                : phase === 'archive'
                  ? t('hero.subArchive', { defaultValue: 'The final board. Every race, every margin.' })
                  : t('hero.subLive', {
                      count: Number(racesTotal),
                      defaultValue_one: '{{called}} of {{total}} race called. Updating every 20 seconds.',
                      defaultValue: '{{called}} of {{total}} races called. Updating every 20 seconds.',
                      called: racesCalled,
                      total: racesTotal,
                    })}
            </p>
            <div className="el-hero__ctas">
              <a className="el-btn el-btn--pink" href="#results">
                <ArrowDown size={18} aria-hidden />
                {live ? t('hero.ctaLive', { defaultValue: 'Live results' }) : t('hero.ctaResults', { defaultValue: 'The board' })}
              </a>
              <ElLink section="forecast" className="el-btn">
                {t('hero.ctaPredict', { defaultValue: 'Paint your map' })}
              </ElLink>
              <button type="button" className="el-btn el-btn--ghost" onClick={onShare}>
                <Share2 size={18} aria-hidden />
                {t('hero.share', { defaultValue: 'Share' })}
              </button>
              {riskHidden ? null : (
                <Link className="el-btn el-btn--ghost" to="/predictions">
                  {t('hero.markets', { defaultValue: 'Bet coins' })}
                </Link>
              )}
            </div>
          </div>

          <div className="el-hero__medal">
            <Rosette size={88} className="el-hero__rosette" spin />
            <div className="el-medal">
              <Laurel className="el-medal__laurel" />
              {waiting ? (
                <>
                  <p className="el-eyebrow el-medal__label">{t('hero.closeLabel', { defaultValue: 'First polls close in' })}</p>
                  <div
                    className="el-count"
                    role="timer"
                    aria-label={t('hero.countdownClose', { defaultValue: 'Time until the first polls close' })}
                  >
                    {[
                      [cd?.days, t('hero.days', { defaultValue: 'days' })],
                      [cd?.hours, t('hero.hours', { defaultValue: 'hrs' })],
                      [cd?.minutes, t('hero.minutes', { defaultValue: 'min' })],
                      [cd?.seconds, t('hero.seconds', { defaultValue: 'sec' })],
                    ].map(([n, l]) => (
                      <div className="el-count__cell" key={String(l)}>
                        <span className="el-count__n">{n == null ? '--' : pad(Number(n))}</span>
                        <span className="el-count__l">{l}</span>
                      </div>
                    ))}
                  </div>
                </>
              ) : (
                <>
                  <p className="el-eyebrow el-medal__label">
                    {live ? t('hero.nowLabel', { defaultValue: 'Right now' }) : t('hero.finalLabel', { defaultValue: 'Final' })}
                  </p>
                  <p className="el-medal__stat">
                    <span className="el-stat__n">{racesTotal ? (live ? racesCalled : racesTotal) : '—'}</span>
                    <span className="el-stat__l">
                      {live
                        ? t('hero.statCalled', { defaultValue: 'races called' })
                        : t('hero.statTotal', { defaultValue: 'races on the ballot' })}
                    </span>
                  </p>
                  {live ? <span className="el-live">{t('hero.live', { defaultValue: 'LIVE' })}</span> : null}
                </>
              )}
            </div>
            <Escutcheon size={44} className="el-hero__crest" />
          </div>

          <BriefingPortrait
            variant={4}
            className="el-hero__portrait"
            drift={34}
            caption={`${HOST_NAME} · ${t('portrait.role', { defaultValue: 'Briefing Room host' })}`}
          />
        </div>
        <p className="el-hero__note">
          {t('hero.noteBriefing', {
            defaultValue:
              'Results come straight from the count, updated every 20 seconds. Calls, flips and closing polls appear as they happen — watch live, paint your own map, or open the Briefing Room.',
          })}
        </p>
      </div>
    </section>
  );
}
