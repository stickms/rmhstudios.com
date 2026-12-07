/**
 * /elections/races: the printed returns table of a broadsheet. Every contest is a ruled row in two newspaper columns,
 * each ending in a margin strip centred on zero, so a thousand-row ledger scans as a spine of colour. The filter gutter
 * sticks at the left. `?race=` (an id or the short key prediction markets link) opens that entry in place.
 */
import { useMemo } from 'react';
import { useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { raceKey } from '@/lib/elections/predict';
import { useElectionsLive } from './context';
import { Skel } from './Skel';
import { RaceExplorer } from '../RaceExplorer';
import { EditionHead } from './EditionHead';

export function RacesPage() {
  const { t } = useTranslation('c-elections');
  const { snapshot, hasData, offices, facts } = useElectionsLive();
  const search = useSearch({ from: '/elections' });
  // A race id, or the short key (`PA-G-S`) that prediction markets link to.
  const focusId = useMemo(() => {
    if (!search.race || !snapshot) return search.race;
    return (snapshot.races.find((r) => r.id === search.race) ?? snapshot.races.find((r) => raceKey(r) === search.race))
      ?.id;
  }, [search.race, snapshot]);
  const pinned = focusId ? snapshot?.races.find((r) => r.id === focusId) : undefined;
  const pinnedLead = pinned?.candidates.find((c) => c.won) ?? pinned?.candidates.find((c) => c.leader);
  return (
    <div className="pg" data-page="races" data-pin={pinnedLead ? pinnedLead.party : undefined}>
      <div className="pg__in">
        <EditionHead page={t('site.nav.races', { defaultValue: 'Races' })} />
        <header className="rc-head">
          <h1>{t('races.h1', { defaultValue: 'Returns' })}</h1>
          <p className="rc-lede">
            {t('races.lede', { defaultValue: 'Filter, search, sort by closest. Calls land as they happen.' })}
          </p>
          {facts ? (
            <dl className="rc-facts">
              <div>
                <dt>{t('site.races.total', { defaultValue: 'on the ballot' })}</dt>
                <dd>{facts.racesTotal}</dd>
              </div>
              <div>
                <dt>{t('site.races.called', { defaultValue: 'called' })}</dt>
                <dd>{facts.racesCalled}</dd>
              </div>
              <div>
                <dt>{t('site.races.flips', { defaultValue: 'flipped' })}</dt>
                <dd>{facts.flips.length}</dd>
              </div>
            </dl>
          ) : null}
        </header>
        <section id="races" aria-label={t('site.races.explorer', { defaultValue: 'The explorer' })}>
          {snapshot && hasData ? (
            <RaceExplorer races={snapshot.races} offices={offices} focusRaceId={focusId} />
          ) : snapshot ? (
            <div className="rc rc--ghost">
              <div className="rc-gutter">
                <p className="rc-empty">
                  {t('races.notYet', { defaultValue: 'Ballots for this election aren’t published yet.' })}
                </p>
                <div aria-hidden>
                  <span className="rc-lab">{t('rows.search', { defaultValue: 'Search' })}</span>
                  <span className="rc-ghostfield" />
                  <span className="rc-lab">{t('rows.office', { defaultValue: 'Office' })}</span>
                  {['Senate', 'Governor', 'House'].map((o) => (
                    <span key={o} className="rc-ghostset">
                      {o}
                    </span>
                  ))}
                </div>
              </div>
              <div>
                <p className="cl-ghostlab" style={{ margin: '0 0 6px' }}>
                  {t('races.ghost', { defaultValue: 'How the returns will print' })}
                </p>
                <ol className="rc-ghostrows" aria-hidden>
                  {['AZ-S', 'GA-S', 'MI-S', 'NC-G', 'PA-S'].map((k) => (
                    <li key={k}>
                      <b>{k}</b>
                      <span className="rc-ghostbar" />
                      <span>--%</span>
                    </li>
                  ))}
                </ol>
              </div>
            </div>
          ) : (
            <Skel />
          )}
        </section>
      </div>
    </div>
  );
}
