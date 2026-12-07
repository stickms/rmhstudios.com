/**
 * /elections/map: an atlas plate where every state is one equal tile, so a vote in Wyoming weighs the same as one in
 * California. Map-first: the plate takes the left of the page and the folio (the open state's races, or the key to a
 * tile) the right; the down-ballot gazetteer sits below as a ruled table. `?state=` opens a state and the wire follows it.
 */
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { ElectionsSearch } from '@/lib/elections/site';
import { useElectionsLive } from './context';
import { Skel } from './Skel';
import { StateMap } from '../StateMap';
import { StateBallot } from '../StateBallot';
import { EditionHead } from './EditionHead';

export function MapPage() {
  const { t } = useTranslation('c-elections');
  const { snapshot, offices, live, param, setWireState } = useElectionsLive();
  const search = useSearch({ from: '/elections' });
  const navigate = useNavigate();
  const selected = search.state?.toUpperCase() ?? null;
  const setState = (postal: string | null) =>
    void navigate({
      to: '/elections/$section',
      params: { section: 'map' },
      search: (s: ElectionsSearch) => ({ ...s, state: postal ?? undefined }),
      replace: true,
      resetScroll: false,
    });
  return (
    <div className="pg" data-page="map">
      <div className="pg__in">
        <EditionHead page={t('site.nav.map', { defaultValue: 'Map' })} />
        <header className="mp-head">
          <h1>{t('map.h1', { defaultValue: 'Fifty equal tiles' })}</h1>
          <p className="mp-lede">
            {t('map.lede', { defaultValue: 'Equal tiles, equal weight. Tap a state for every race on its ballot.' })}
          </p>
        </header>
        <section id="el-plate" className="mp-plate" aria-label={t('map.plateLabel', { defaultValue: 'The plate' })}>
          {snapshot ? (
            <StateMap
              races={snapshot.races}
              offices={offices}
              selected={selected}
              onSelect={(postal) => {
                if (postal) setWireState(postal);
                setState(postal);
              }}
            />
          ) : (
            <Skel />
          )}
        </section>
        <section id="measures" className="mp-gaz" aria-labelledby="mp-gaz-h">
          <header>
            <p className="mp-run">{t('measures.eyebrow', { defaultValue: 'On your ballot' })}</p>
            <h2 id="mp-gaz-h">{t('site.map.ballot', { defaultValue: 'Down the ballot, state by state' })}</h2>
            <p className="mp-lede">
              {t('measures.ledeMap', {
                defaultValue:
                  'Pick a state to see its statewide measures, local city and county questions and local races — live yes and no counts and what each needs to pass.',
              })}
            </p>
          </header>
          <StateBallot cycle={param} live={live} selected={selected} onSelect={setState} hideMap />
        </section>
      </div>
    </div>
  );
}
