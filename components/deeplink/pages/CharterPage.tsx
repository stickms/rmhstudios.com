/**
 * The charter: a declaration read aloud, one article per breath. Nine commitments in an oxblood broadside, each band a
 * huge numeral on the inline start and the sentence on the other side. The numerals are outlined and fill as their band
 * reaches the middle of the screen; server HTML (and reduced motion) has them filled already.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

const ROMAN: readonly [number, string][] = [
  [9, 'IX'],
  [8, 'VIII'],
  [7, 'VII'],
  [6, 'VI'],
  [5, 'V'],
  [4, 'IV'],
  [3, 'III'],
  [2, 'II'],
  [1, 'I'],
];
const roman = (n: number) => ROMAN.find(([v]) => v === n)?.[1] ?? String(n);

/** Arms the fill once, in the browser, unless the reader asked for less motion; returns the index of the band at the centre. */
function useCentreBand(root: React.RefObject<HTMLElement | null>) {
  const [filled, setFilled] = useState<ReadonlySet<number>>(new Set());
  const [current, setCurrent] = useState(0);
  useEffect(() => {
    const el = root.current;
    if (!el || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    el.dataset.armed = 'true';
    const bands = Array.from(el.querySelectorAll<HTMLElement>('[data-band]'));
    const io = new IntersectionObserver(
      (list) => {
        for (const e of list) {
          const i = Number((e.target as HTMLElement).dataset.band);
          if (e.isIntersecting) {
            setFilled((s) => new Set(s).add(i));
            setCurrent(i);
          }
        }
      },
      { rootMargin: '-45% 0px -45% 0px' },
    );
    bands.forEach((b) => io.observe(b));
    return () => {
      io.disconnect();
      delete el.dataset.armed;
    };
  }, [root]);
  return { filled, current };
}

export function CharterPage() {
  const { t } = useTranslation('c-deeplink');
  const root = useRef<HTMLDivElement>(null);
  const { filled, current } = useCentreBand(root);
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
    <div ref={root} className="ch">
      <ol className="ch-ruler" aria-hidden="true">
        {articles.map((_, i) => (
          <li key={i} className="ch-tick" data-on={filled.has(i + 1) ? 'true' : undefined} data-current={current === i + 1 ? 'true' : undefined} />
        ))}
      </ol>

      <section className="ch-band ch-open" data-band="0" aria-labelledby="ch-title">
        <h1 id="ch-title" className="ch-num ch-title" data-fill="true">
          {t('charter.title', { defaultValue: 'Charter' })}
        </h1>
        <div className="ch-text">
          <p className="ch-label">{t('charter.what-title', { defaultValue: 'What this is' })}</p>
          <p className="ch-prose">
            {t('charter.what', {
              defaultValue:
                'RMH Deeplink is a fictional venture of RMH Studios: a description of an AI co-scientist for neural interfaces, written as if it were a research programme. The co-scientist does not exist. The literature it cites does, and so do the formulas; every figure on the site is computed from them in your browser.',
            })}
          </p>
          <p className="ch-prose">
            {t('charter.why', {
              defaultValue:
                'It is written to show what a careful AI research partner in this field would have to be: narrow in scope, explicit about its assumptions, and honest about its error bars. It succeeds an earlier RMH Deeplink page whose motto, “The future is neural”, it keeps.',
            })}
          </p>
        </div>
      </section>

      <ol className="ch-articles" aria-label={t('charter.articles-title', { defaultValue: 'The commitments' })}>
        {articles.map((a, i) => (
          <li key={i} className="ch-band" data-band={i + 1}>
            <span className="ch-num" data-fill={filled.has(i + 1) ? 'true' : undefined} aria-hidden="true">
              {roman(i + 1)}
            </span>
            <p className="ch-article">{a}</p>
          </li>
        ))}
      </ol>

      <section className="ch-band ch-sign" data-band="10" aria-labelledby="ch-sign-title">
        <div className="ch-sign-rule" aria-hidden="true" />
        <div className="ch-text">
          <h2 id="ch-sign-title" className="ch-sign-line">
            {t('charter.sign', { defaultValue: 'A human author edits, signs and answers for every report.' })}
          </h2>
          <p className="ch-label">{t('charter.sign-label', { defaultValue: 'Signature of the human author' })}</p>
          <p className="ch-mono">
            {t('charter.sign-note', { defaultValue: 'The line is left empty. This page does not sign for anyone.' })}
          </p>
        </div>
      </section>

      <section className="ch-band ch-colophon" aria-labelledby="ch-colophon-title">
        <h2 id="ch-colophon-title" className="ch-label ch-colophon-label">
          {t('charter.colophon-title', { defaultValue: 'How it is made' })}
        </h2>
        <p className="ch-mono">
          {t('charter.colophon-set', {
            defaultValue:
              'Set in Bellefair, drawn after inscriptional capitals, with EB Garamond for text and JetBrains Mono for numbers. Each page of RMH Deeplink has its own palette and its own display face; this one is oxblood and ivory. Every figure on the site is computed in your browser from the formula it illustrates; the numerals here are only type.',
          })}
        </p>
      </section>
    </div>
  );
}
