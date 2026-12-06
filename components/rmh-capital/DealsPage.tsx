/**
 * RMH Capital — Deals, the deal book. The four tombstones in gilt frames (each
 * keeps the id the old in-page links used, `/rmh-capital/deals#nvidiamd`, and
 * opens the transaction's own page), then the book itself as a plain data
 * table, and the satire notice.
 */
import { useTranslation } from 'react-i18next';
import { Page } from './motion/Page';
import { Amount, CapLink, Cta, PageHero, SatireNotice, SectionHead, Tombstone } from './shared';
import { DEAL_IDS, getDeal } from './content/deals';

export default function DealsPage() {
  const { t } = useTranslation('c-rmh-capital');
  const deals = DEAL_IDS.map((id) => getDeal(t, id));

  return (
    <Page className="deals">
      <PageHero
        eyebrow={t('nav-deals', { defaultValue: 'Deals' })}
        title={t('deals-title', { defaultValue: 'Transactions' })}
        lede={t('deals-lede', {
          defaultValue:
            'The transactions RMH Capital has announced, and the part each of its businesses played in them.',
        })}
        emblem="scales"
      />

      <section className="sala sala--porphyry">
        <div className="wrap">
          <div className="tombs tombs--wall" data-rise-group="">
            {deals.map((d) => (
              <Tombstone key={d.id} deal={d} />
            ))}
          </div>
        </div>
      </section>

      <section className="sala sala--marble">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-deals-book-eyebrow', { defaultValue: 'Libro dei contratti' })}
            title={t('hb-deals-book-title', { defaultValue: 'The deal book.' })}
            lede={t('hb-deals-book-lede', {
              defaultValue:
                'Every announced transaction, the business that acted and the part it played. Newest first.',
            })}
          />
          <div className="book-scroll">
            <table className="book" data-ink="">
              <thead>
                <tr>
                  <th scope="col">{t('hb-deals-col-date', { defaultValue: 'Announced' })}</th>
                  <th scope="col">{t('hb-deals-col-parties', { defaultValue: 'Transaction' })}</th>
                  <th scope="col" className="num">
                    {t('hb-deals-col-amount', { defaultValue: 'Amount' })}
                  </th>
                  <th scope="col">{t('hb-deals-col-role', { defaultValue: 'Our role' })}</th>
                </tr>
              </thead>
              <tbody>
                {deals.map((d) => (
                  <tr key={d.id}>
                    <td>{d.tomb.date}</td>
                    <th scope="row">
                      <CapLink to={`/rmh-capital/deals/${d.id}`}>{d.heading}</CapLink>
                    </th>
                    <td className="num">
                      <Amount value={d.tomb.amount.value} unit={d.tomb.amount.unit} />
                    </td>
                    <td>
                      {d.tomb.firm}, {d.tomb.role}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <SatireNotice />
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">
            {t('hb-deals-close', { defaultValue: 'Every transaction starts as a conversation.' })}
          </h2>
          <div className="actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
              {t('deals-cta', { defaultValue: 'Discuss a transaction' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
