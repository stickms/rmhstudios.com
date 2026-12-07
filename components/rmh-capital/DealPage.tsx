/**
 * RMH Capital — one transaction (`/rmh-capital/deals/$id`). Its tombstone is
 * struck beside the headline; then the announcement on marble, the figures,
 * the ownership on completion (a gilt bar), the terms as a page of the ledger,
 * the timetable, each business's part, the quotation, the fine print and the
 * satire notice. Every word is the one the site shipped with.
 */
import { useTranslation } from 'react-i18next';
import { Coffers, Medallion, roman } from './ornament';
import { AcanthusRule } from './ornament';
import { Page } from './motion/Page';
import { CapLink, Cta, Figures, Ledger, Quote, SatireNotice, SectionHead, Tombstone, cssVars } from './shared';
import { DEAL_IDS, getDeal } from './content/deals';
import type { DealId } from './content/deals';

export function DealPage({ id }: { id: DealId }) {
  const { t } = useTranslation('c-rmh-capital');
  const d = getDeal(t, id);
  const others = DEAL_IDS.filter((x) => x !== id).map((x) => getDeal(t, x));

  return (
    <Page className="deal">
      <header className="bhero dhero">
        <div className="phero-vault" aria-hidden="true">
          <div className="phero-ceiling" data-parallax="0.3">
            <Coffers />
          </div>
        </div>
        <div className="wrap bhero-inner">
          <div className="bhero-copy">
            <p className="eyebrow" data-rise="">
              <CapLink to="/rmh-capital/deals">{t('nav-deals', { defaultValue: 'Deals' })}</CapLink>
              <span aria-hidden="true"> · </span>
              {d.announced}
            </p>
            <h1 className="t-display dhero-title" data-rise="">
              {d.heading}
            </h1>
            <p className="t-lede" data-rise="">
              {d.lede}
            </p>
          </div>
          <div className="dhero-tomb" data-strike="">
            <Tombstone deal={d} />
          </div>
        </div>
        <AcanthusRule className="phero-rule" />
      </header>

      <section className="sala sala--marble">
        <div className="wrap split">
          <Medallion emblem={d.emblem} strike className="deal-medal" legend={`${d.tomb.firm} · ${d.tomb.role} ·`} />
          <div className="prose prose--initial" data-rise="">
            {d.body.map((p, k) => (
              <p key={k}>{p}</p>
            ))}
          </div>
        </div>
        <div className="wrap">
          <Figures figures={d.figures} className="figures--marble" />
        </div>
      </section>

      {d.ownership ? (
        <section className="sala sala--porphyry">
          <div className="wrap split">
            <SectionHead title={d.ownership.heading} lede={d.ownership.text} as="h2" />
            <div className="own" data-rise="">
              <div className="own-bar" aria-hidden="true" style={cssVars({ '--a': d.ownership.a.pct })}>
                <span className="own-a" data-sheen="" />
                <span className="own-b" />
              </div>
              <dl className="own-key">
                <div>
                  <dt className="gilt-text">{d.ownership.a.pct}%</dt>
                  <dd>{d.ownership.a.who}</dd>
                </div>
                <div>
                  <dt>{d.ownership.b.pct}%</dt>
                  <dd>{d.ownership.b.who}</dd>
                </div>
              </dl>
            </div>
          </div>
        </section>
      ) : null}

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            title={
              id === 'nvidiamd'
                ? t('deals-nv-terms-heading', { defaultValue: 'Transaction details' })
                : t('hb-deal-terms', { defaultValue: 'Terms' })
            }
          />
          <Ledger caption={d.heading} rows={d.terms} />
        </div>
      </section>

      {d.steps ? (
        <section className="sala sala--porphyry">
          <div className="wrap split">
            <SectionHead title={t('deals-nv-steps-heading', { defaultValue: 'From announcement to closing' })} />
            <ol className="steps" data-rise-group="">
              {d.steps.map((s, k) => (
                <li key={k} className="step">
                  <span className="step-num" aria-hidden="true">
                    {roman(k + 1)}
                  </span>
                  <span className="step-when">{s.when}</span>
                  <span className="step-what">{s.what}</span>
                  <span className="step-text">{s.text}</span>
                </li>
              ))}
            </ol>
          </div>
        </section>
      ) : null}

      {d.roles ? (
        <section className="sala sala--marble">
          <div className="wrap split">
            <SectionHead title={d.roles.heading} lede={d.roles.intro} />
            <div className="roles" data-rise-group="">
              {d.roles.list.map((r) => (
                <article className="role" key={r.name}>
                  <h3 className="t-heading">{r.name}</h3>
                  <p>{r.text}</p>
                  {r.desks ? (
                    <dl className="desks">
                      {r.desks.map((desk) => (
                        <div key={desk.k}>
                          <dt>{desk.k}</dt>
                          <dd>{desk.v}</dd>
                        </div>
                      ))}
                    </dl>
                  ) : null}
                </article>
              ))}
            </div>
          </div>
        </section>
      ) : null}

      {d.quote ? (
        <section className="sala sala--porphyry">
          <div className="wrap">
            <Quote text={d.quote.text} by={d.quote.by} />
            {d.record ? <p className="record script">{d.record}</p> : null}
          </div>
        </section>
      ) : null}

      <section className="sala sala--marble">
        <div className="wrap fine">
          {d.fine ? (
            <p className="notice">
              {d.fine.heading ? <b>{d.fine.heading} </b> : null}
              {d.fine.text}
            </p>
          ) : null}
          <SatireNotice />
        </div>
      </section>

      <nav className="sala sala--porphyry" aria-label={t('hb-deal-others', { defaultValue: 'Other transactions' })}>
        <div className="wrap">
          <SectionHead title={t('hb-deal-others', { defaultValue: 'Other transactions' })} />
          <div className="tombs tombs--three" data-rise-group="">
            {others.map((o) => (
              <Tombstone key={o.id} deal={o} />
            ))}
          </div>
          <div className="after">
            <Cta to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
              {t('deals-cta', { defaultValue: 'Discuss a transaction' })}
            </Cta>
          </div>
        </div>
      </nav>
    </Page>
  );
}
