/** The charter: what RMH Deeplink is (a fiction, described as a research programme), its articles, and the colophon. */
import { useTranslation } from 'react-i18next';
import { usePageMotion } from '../motion/usePageMotion';
import { GiltRule, Illuminated, roman } from '../ornament';
import { NextPlates, PageHero, SectionHead } from '../shared';

export function CharterPage() {
  const { t } = useTranslation('c-deeplink');
  const scope = usePageMotion<HTMLDivElement>();
  const articles = [
    t('charter.a1', { defaultValue: 'The co-scientist works on the computational side of neural interfaces: signals, algorithms, simulations, analyses and reports.' }),
    t('charter.a2', { defaultValue: 'Every quantitative claim carries its uncertainty, its sample, and the assumptions it rests on.' }),
    t('charter.a3', { defaultValue: 'Analyses are planned before data are seen; deviations are reported, not hidden.' }),
    t('charter.a4', { defaultValue: 'Methods are tested on simulated data with a known answer before they are trusted on real data.' }),
    t('charter.a5', { defaultValue: 'Null and negative results are reported with the same care as positive ones.' }),
    t('charter.a6', { defaultValue: 'Every citation is to a real, published work, and the reader is invited to check it.' }),
    t('charter.a7', { defaultValue: 'Humans choose the questions, approve the protocols, and sign the reports.' }),
    t('charter.a8', { defaultValue: 'Neural data are treated as among the most sensitive data there are.' }),
    t('charter.a9', { defaultValue: 'No medical claims, no medical advice, no procedures on people.' }),
  ];
  return (
    <div ref={scope} className="dl-page dl-charter">
      <PageHero
        plate={t('charter.plate', { defaultValue: 'Plate XI' })}
        label={t('charter.label', { defaultValue: 'About RMH Deeplink' })}
        title={t('charter.title', { defaultValue: 'Charter' })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-charter-what">
        <SectionHead id="dl-charter-what" label={t('charter.what-label', { defaultValue: 'A declaration' })} title={t('charter.what-title', { defaultValue: 'What this is' })} />
        <Illuminated
          text={t('charter.what', {
            defaultValue:
              'RMH Deeplink is a fictional venture of RMH Studios: a description of an AI co-scientist for neural interfaces, written as if it were a research programme. The co-scientist does not exist. The literature it cites does, and so do the formulas; every figure on the site is computed from them in your browser.',
          })}
        />
        <p className="dl-rise">
          {t('charter.why', {
            defaultValue:
              'It is written to show what a careful AI research partner in this field would have to be: narrow in scope, explicit about its assumptions, and honest about its error bars. It succeeds an earlier RMH Deeplink page whose motto, “The future is neural”, it keeps.',
          })}
        </p>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-charter-articles">
        <SectionHead
          id="dl-charter-articles"
          label={t('charter.articles-label', { defaultValue: 'Nine articles' })}
          title={t('charter.articles-title', { defaultValue: 'The commitments' })}
        />
        <ol className="dl-articles">
          {articles.map((a, i) => (
            <li key={a} className="dl-article dl-rise">
              <span className="dl-article-num" aria-hidden="true">
                {roman(i + 1)}
              </span>
              <p>{a}</p>
            </li>
          ))}
        </ol>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-charter-colophon">
        <SectionHead id="dl-charter-colophon" label={t('charter.colophon-label', { defaultValue: 'Colophon' })} title={t('charter.colophon-title', { defaultValue: 'How it is made' })} />
        <p className="dl-rise">
          {t('charter.colophon', {
            defaultValue:
              'Set in IM Fell English, a revival of seventeenth-century Oxford types, with EB Garamond for text and JetBrains Mono for numbers. The engraved brain is a stipple of forty thousand points sampled from a surface model and drawn in WebGL as you scroll. Ornament is drawn in SVG; equations are MathML.',
          })}
        </p>
        <GiltRule />
      </section>
      <NextPlates
        links={[
          { to: '/deeplink', label: t('charter.next-home', { defaultValue: 'Frontispiece' }), line: t('charter.next-home-line', { defaultValue: 'Back to the beginning.' }) },
          {
            to: '/deeplink/ethics',
            label: t('charter.next-ethics', { defaultValue: 'Ethics' }),
            line: t('charter.next-ethics-line', { defaultValue: 'Neuro-rights and the data rules.' }),
          },
        ]}
      />
    </div>
  );
}
