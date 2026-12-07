/**
 * RMH Capital — History. Two chronicles: the idea the firm is built on, told
 * through real dates in banking history (pinned chapters, the year as the
 * inscription), and the firm's own short record, which is fiction like the
 * firm. The page says which is which.
 */
import { useTranslation } from 'react-i18next';
import { Frame } from './ornament';
import { Disintegrate } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { Cta, PageHero, SectionHead } from './shared';

export default function HistoryPage() {
  const { t } = useTranslation('c-rmh-capital');
  const idea = [
    {
      id: 'y1397',
      year: '1397',
      title: t('hb-hi-1397-title', { defaultValue: 'Florence: the Medici bank' }),
      body: t('hb-hi-1397-body', {
        defaultValue:
          'Giovanni di Bicci de’ Medici founds the bank that will finance popes and princes. Its branches, from London to Bruges to Geneva, are separate partnerships with their own capital and books, held together by the partners in Florence. A failing branch cannot sink the whole; no branch sees the whole client.',
      }),
    },
    {
      id: 'y1494',
      year: '1494',
      title: t('hb-hi-1494-title', { defaultValue: 'Venice: every entry has two sides' }),
      body: t('hb-hi-1494-body', {
        defaultValue:
          'Luca Pacioli prints the method Venetian merchants had used for a century: double-entry bookkeeping, in his Summa de arithmetica. Every debit has a matching credit, and the books must balance. Our client record is kept the same way.',
      }),
    },
    {
      id: 'y1609',
      year: '1609',
      title: t('hb-hi-1609-title', { defaultValue: 'Amsterdam: a bank you can trust with the clearing' }),
      body: t('hb-hi-1609-body', {
        defaultValue:
          'The city founds the Wisselbank to end the chaos of debased coins. Merchants settle with each other on its books rather than in metal, and for most of two centuries its money is worth more than coin. Trust, it turns out, is an asset that compounds.',
      }),
    },
    {
      id: 'y1933',
      year: '1933',
      title: t('hb-hi-1933-title', { defaultValue: 'Washington: the great separation' }),
      body: t('hb-hi-1933-body', {
        defaultValue:
          'After the crash, the Banking Act of 1933, known as Glass–Steagall, divides commercial from investment banking in the United States. Deposits are protected from underwriting risk, and for sixty-six years no American firm can follow a client across both.',
      }),
    },
    {
      id: 'y1999',
      year: '1999',
      title: t('hb-hi-1999-title', { defaultValue: 'The wall comes down' }),
      body: t('hb-hi-1999-body', {
        defaultValue:
          'The Gramm–Leach–Bliley Act repeals the separation. The universal banks that follow combine every product under one roof and, too often, one set of incentives, with the conflicts that the 1933 law had been written to prevent.',
      }),
    },
    {
      id: 'y2010',
      year: '2010',
      title: t('hb-hi-2010-title', { defaultValue: 'Basel and Volcker: capital for every risk' }),
      body: t('hb-hi-2010-body', {
        defaultValue:
          'The Dodd–Frank Act, with the Volcker Rule, ends proprietary trading at deposit-taking banks, and the Basel Committee agrees Basel III. Each business must now hold capital for its own risk, which makes the old trade between integration and safety worth revisiting.',
      }),
    },
  ];
  const ours = [
    {
      year: '2023',
      text: t('hb-hi-2023', {
        defaultValue:
          'RMH Capital opens in New York with two businesses: an advisory practice, RMHan Stanley, and Corporate Banking.',
      }),
    },
    {
      year: '2024',
      text: t('hb-hi-2024', {
        defaultValue:
          'RMH Street opens its markets desks in New York and London. RMHCombinator runs its first batch. RMHcKinsey takes its first engagement. Singapore opens.',
      }),
    },
    {
      year: '2025',
      text: t('hb-hi-2025', {
        defaultValue:
          'The single client record goes live in all businesses in March, after six weeks with onboarding frozen. Every leader is measured on the same three things.',
      }),
    },
    {
      year: '2026',
      text: t('hb-hi-2026', {
        defaultValue:
          'RMHstone raises its first long-dated fund. RMHCombinator moves to two batches a year. All six businesses act on one mandate for the first time, in the NvidiAMD combination.',
      }),
    },
  ];

  return (
    <Page className="history">
      <PageHero
        eyebrow={t('nav-history', { defaultValue: 'History' })}
        title={t('hb-hi-title', { defaultValue: 'An old idea, kept in a new ledger.' })}
        lede={t('hb-hi-lede', {
          defaultValue:
            'Banks have argued for six centuries over whether one house should serve a client in everything. The dates below are banking history. Our own record, further down, is short.',
        })}
        emblem="column"
      />

      <section className="sala sala--porphyry chapters-sala">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-hi-idea-eyebrow', { defaultValue: 'The idea' })}
            title={t('hb-hi-idea-title', { defaultValue: 'Six centuries of the same question.' })}
          />
        </div>
        {/* Effect 4: each plate breaks into gilt particles and re-forms as the next era's plate while the years scroll over it. */}
        <Disintegrate
          className="cap-estate"
          copyClassName="cap-estate-copy"
          background="#1a0a10"
          chapters={idea.map((y, i) => ({
            id: y.id,
            image: `/rmh-capital/plate-${(i % 6) + 1}.svg`,
            alt: t('hb-hi-plate-alt', { defaultValue: 'A gilt engraving of the era, on porphyry.' }),
            content: (
              <>
                <p className="eyebrow">{y.year}</p>
                <h3 className="t-section">{y.title}</h3>
                <p className="t-lede">{y.body}</p>
              </>
            ),
          }))}
        />
      </section>

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-hi-ours-eyebrow', { defaultValue: 'Our record' })}
            title={t('hb-hi-ours-title', { defaultValue: 'Four years, written down.' })}
            lede={t('hb-hi-ours-lede', {
              defaultValue: 'RMH Capital is fiction, and so is this record. The history above is not.',
            })}
          />
          <Frame tone="marble" className="annals-frame">
            <ol className="annals" data-ink="">
              {ours.map((o) => (
                <li key={o.year} data-ink-row="">
                  <span className="annals-year gilt-text">{o.year}</span>
                  <span className="annals-text">{o.text}</span>
                </li>
              ))}
            </ol>
          </Frame>
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">
            {t('hb-hi-close', { defaultValue: 'Read why the old trade can be broken now.' })}
          </h2>
          <div className="actions">
            <Cta to="/rmh-capital/insights/integrated-platform">
              {t('hb-hi-close-cta', { defaultValue: 'The integrated platform' })}
            </Cta>
            <Cta to="/rmh-capital/strategy" variant="line">
              {t('nav-strategy', { defaultValue: 'Strategy' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
