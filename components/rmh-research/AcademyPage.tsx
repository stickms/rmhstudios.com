/**
 * /rmh-research/academy — the academy's history, counted from the archive.
 *
 *   1. head          the frontispiece cartouche, the year of the first appointment
 *   2. charter       what the academy is for, an illuminated initial, its figures
 *   3. the hall      pinned on walnut: one step per era, each a plate of its years
 *                    (papers, appointments, fields opened, crossings, the year's
 *                    most resonant paper); a gilt rail runs along under them
 *   4. the annals    every year in one table, for reading and for screen readers
 *
 * Every figure comes from lib/rmh-research/history.ts.
 */
import { useMemo } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ARCHIVE_STATS, AUTHORS } from '@/lib/rmh-research/catalog';
import { chronicle, eras } from '@/lib/rmh-research/history';
import { EraDisintegrate, GenieBlock } from './fx';
import { Rosette, roman } from './ornament';
import { AcanthusRule, Arrow, cssVars, PageHead, PaperLink, Scene, SceneDots, SecHead, SectionLink, Stat, Step, useFieldLabels, useNumber } from './shared';

export default function AcademyPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const rows = useMemo(() => chronicle(), []);
  const groups = useMemo(() => eras(rows), [rows]);
  const founded = rows[0]?.year ?? ARCHIVE_STATS.from;
  const crossings = rows.reduce((a, r) => a + r.crossings, 0);
  const references = rows.reduce((a, r) => a + r.references, 0);
  const share = references ? Math.round((crossings / references) * 100) : 0;
  const pct = (a: number, b: number) => (b ? Math.round((a / b) * 100) : 0);

  return (
    <div className="acad">
      <PageHead
        crumbs={[{ label: t('nav-academy', { defaultValue: 'The Academy' }) }]}
        kicker={t('acad-kicker', { defaultValue: 'Founded {{year}}', year: founded })}
        title={t('acad-title', { defaultValue: 'The Academy' })}
        lede={t('acad-lede', {
          defaultValue: 'A history of RMH Research in the only record it keeps: the archive. Who joined, when each field opened, and which results travelled.',
        })}
      />

      <section className="sec sec--tight" aria-labelledby="acad-charter">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead label={t('acad-charter-label', { defaultValue: 'The charter' })} title={<span id="acad-charter">{t('acad-charter-title', { defaultValue: 'An academy in the old sense' })}</span>} />
            <div className="acad-rosette" data-rv="draw">
              <Rosette petals={16} />
            </div>
          </div>
          <div className="split-main stack-m">
            <p className="body prose initial">
              {t('acad-charter-p1', {
                defaultValue:
                  'The first learned academies were built on a simple rule: a claim counts when someone outside your circle can check it and use it. RMH Research keeps that rule and puts a number on it. A paper enters the archive with its references, every citation it receives is sifted, and the measure of the work is how far it travelled from the people who wrote it.',
              })}
            </p>
            <p className="body prose">
              {t('acad-charter-p2', {
                defaultValue:
                  'The academy publishes in twelve fields under one roof because the interesting citations cross a field. A thermal model from the physics bench used in a datacentre paper, a result in behavioural science picked up by economists: the r-index counts those twice, and this history shows how often they happened.',
              })}
            </p>
            <GenieBlock>
            <div className="stats acad-stats" style={cssVars({ '--stats': 4 })}>
              <Stat value={n(ARCHIVE_STATS.to - founded + 1)} label={t('acad-stat-years', { defaultValue: 'Years of record' })} />
              <Stat value={n(AUTHORS.length)} label={t('acad-stat-fellows', { defaultValue: 'Fellows appointed' })} />
              <Stat value={n(ARCHIVE_STATS.papers)} label={t('acad-stat-papers', { defaultValue: 'Papers and reports' })} />
              <Stat value={`${n(share)}%`} label={t('acad-stat-crossings', { defaultValue: 'References that cross a field' })} />
            </div>
            </GenieBlock>
          </div>
        </div>
      </section>

      <EraDisintegrate />

      <Scene len={groups.length + 1} steps={groups.length} className="sec--walnut acad-hall" pinClassName="acad-hall-pin" aria-labelledby="acad-hall-h">
        <div className="wrap acad-hall-in">
          <header className="acad-hall-head">
            <span className="label">{t('acad-hall-label', { defaultValue: 'The hall of plates' })}</span>
            <h2 className="h2" id="acad-hall-h">
              {t('acad-hall-title', { defaultValue: 'The years, one plate at a time' })}
            </h2>
          </header>
          <div className="sc-stack acad-eras">
            {groups.map((g, i) => (
              <Step key={g.from} index={i} count={groups.length} className="acad-era">
                <div className="acad-era-head">
                  <span className="acad-era-no">{roman(i + 1)}</span>
                  <p className="acad-era-years num">
                    {g.from === g.to ? g.from : `${g.from}–${g.to}`}
                  </p>
                </div>
                <ol className="acad-years">
                  {g.rows.map((r) => (
                    <li key={r.year} className="acad-year">
                      <span className="acad-year-n num">{r.year}</span>
                      <span className="acad-year-body">
                        <span className="acad-year-facts">
                          {r.papers > 0
                            ? t('acad-year-papers', { count: r.papers, formatted: n(r.papers), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' })
                            : t('acad-year-none', { defaultValue: 'No papers yet' })}
                          {r.joined > 0 ? ` · ${t('acad-year-joined', { count: r.joined, formatted: n(r.joined), defaultValue_one: '{{formatted}} fellow appointed', defaultValue: '{{formatted}} fellows appointed' })}` : ''}
                          {r.references > 0 ? ` · ${t('acad-year-crossed', { defaultValue: '{{pct}}% of references crossed a field', pct: n(pct(r.crossings, r.references)) })}` : ''}
                        </span>
                        {r.opened.length > 0 ? (
                          <span className="acad-year-opened">
                            {t('acad-year-opened', { defaultValue: 'Opened: {{fields}}', fields: r.opened.map((f) => labels.name(f)).join(', ') })}
                          </span>
                        ) : null}
                        {r.lead ? (
                          <PaperLink paper={r.lead} className="acad-year-lead">
                            {r.lead.title}
                          </PaperLink>
                        ) : null}
                      </span>
                    </li>
                  ))}
                </ol>
              </Step>
            ))}
          </div>
          <div className="acad-hall-foot">
            <SceneDots count={groups.length} />
            <div className="scene-rail" />
          </div>
        </div>
      </Scene>

      <section className="sec" aria-labelledby="acad-annals">
        <div className="wrap">
          <SecHead
            label={t('acad-annals-label', { defaultValue: 'The annals' })}
            title={<span id="acad-annals">{t('acad-annals-title', { defaultValue: 'Every year in one table' })}</span>}
            lede={t('acad-annals-lede', { defaultValue: 'The same record as the hall, read straight down. The leading paper of each year is the one with the highest resonance.' })}
          />
          <div className="acad-table-wrap" data-rv="rise">
            <table className="acad-table">
              <thead>
                <tr>
                  <th scope="col">{t('acad-col-year', { defaultValue: 'Year' })}</th>
                  <th scope="col" className="num-col">{t('acad-col-papers', { defaultValue: 'Papers' })}</th>
                  <th scope="col" className="num-col">{t('acad-col-total', { defaultValue: 'To date' })}</th>
                  <th scope="col" className="num-col">{t('acad-col-fellows', { defaultValue: 'Appointed' })}</th>
                  <th scope="col" className="num-col">{t('acad-col-crossed', { defaultValue: 'Crossed' })}</th>
                  <th scope="col">{t('acad-col-lead', { defaultValue: 'Leading paper' })}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.year}>
                    <th scope="row" className="num">{r.year}</th>
                    <td className="num num-col">{n(r.papers)}</td>
                    <td className="num num-col">{n(r.total)}</td>
                    <td className="num num-col">{n(r.joined)}</td>
                    <td className="num num-col">{r.references ? `${n(pct(r.crossings, r.references))}%` : '—'}</td>
                    <td>{r.lead ? <PaperLink paper={r.lead}>{r.lead.title}</PaperLink> : <span className="mute">—</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <AcanthusRule />
          <div className="actions acad-next">
            <SectionLink section="methods" className="btn">
              {t('acad-next-methods', { defaultValue: 'How a paper is admitted' })}
            </SectionLink>
            <Link className="btn-text" to="/rmh-research/archive">
              {t('acad-next-archive', { defaultValue: 'Search the archive' })} <Arrow />
            </Link>
          </div>
        </div>
      </section>
    </div>
  );
}
