/**
 * RMH Capital — Deals, the deal book. The four tombstones in gilt frames (each
 * keeps the id the old in-page links used, `/rmh-capital/deals#nvidiamd`, and
 * opens the transaction's own page), then the book itself as a plain data
 * table, and the satire notice.
 */
import { useTranslation } from 'react-i18next';
import { MomentumField } from '@/components/venture-fx';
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

      <section className="sala sala--porphyry cap-purse-sala">
        <div className="wrap">
          {/* Effect 3: struck coins and a ruby you can click, drag and throw; they keep their momentum and collide. */}
          <MomentumField
            className="cap-purse"
            label={t('fx-purse-label', { defaultValue: 'The strongbox: coins and stones to handle' })}
            gravity={0.55}
            bounciness={0.7}
            bodies={[
              {
                shape: 'cylinder',
                color: '#d9b25a',
                metalness: 1,
                roughness: 0.28,
                size: 0.17,
                label: t('fx-coin-florin', { defaultValue: 'Florin' }),
              },
              {
                shape: 'cylinder',
                color: '#d9b25a',
                metalness: 1,
                roughness: 0.3,
                size: 0.15,
                label: t('fx-coin-ducat', { defaultValue: 'Ducat' }),
              },
              {
                shape: 'cylinder',
                color: '#c4a05a',
                metalness: 1,
                roughness: 0.35,
                size: 0.14,
                label: t('fx-coin-guilder', { defaultValue: 'Guilder' }),
              },
              {
                shape: 'dodecahedron',
                color: '#9b111e',
                metalness: 0.25,
                roughness: 0.12,
                clearcoat: 1,
                size: 0.18,
                label: t('fx-gem-ruby', { defaultValue: 'Ruby' }),
              },
              {
                shape: 'icosahedron',
                color: '#2b4a7a',
                metalness: 0.2,
                roughness: 0.12,
                clearcoat: 1,
                size: 0.16,
                label: t('fx-gem-lapis', { defaultValue: 'Lapis' }),
              },
              {
                shape: 'torus',
                color: '#f6e3a1',
                metalness: 1,
                roughness: 0.22,
                size: 0.15,
                label: t('fx-ring-seal', { defaultValue: 'Seal ring' }),
              },
            ]}
          >
            <p className="cap-purse-cap">
              {t('fx-purse-cap', { defaultValue: 'Throw the strongbox around. Nothing in it is for sale.' })}
            </p>
          </MomentumField>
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
