/**
 * /rmh-research, the front door (FINAL.md section 8.1): a question draws a line around the literature. In order:
 * the H1 and its lede, the composer with its live worked example (`Composer variant="home"`: four counts, cached a day,
 * never a hard-coded number), "Begin from", the census (the fields as a measured tree on one linear scale, from the
 * pulse), the ten most cited of them, and the three kinds of page. The colophon is the shell's.
 *
 * Cost: the pulse is one cached call; the worked example's counts are `countQueryOptions` (free `meta.count` and one
 * filter call each, cached 24 hours and shared). Nothing here makes a 10-credit search on load.
 *
 * Plate I (Frege's square of opposition, `Plate.tsx`) stands under the lede on a wide screen; a phone goes straight from
 * the question to the composer, so it is not drawn there (and its mask is never fetched).
 */
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { Census } from './Census';
import { Composer } from './Composer';
import { useArrival } from './arrive';
import { useFieldNames } from './labels';
import { figureLocale, formatFigure, Tee } from './notation';
import { LedgerSkeleton, SourceError, WorkRow } from './rows';
import { Plate } from './Plate';

/** Five real starting points, each marked with its kind (the mark is notation, the words after it carry the meaning). */
function BeginFrom() {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  return (
    <div className="hm-begin">
      <h2 className="hm-begin-h">{t('rr-home-begin', { defaultValue: 'Begin from' })}</h2>
      <ul>
        <li>
          <Link to="/rmh-research/search" search={{ q: 'crispr', field: 27, from: 2020, oa: '1' }}>
            <Tee size="sm" />
            <span>
              {t('rr-home-begin-field', {
                defaultValue: 'about “crispr”, in {{field}}, since 2020',
                field: names.field(27),
              })}
            </span>
          </Link>
        </li>
        <li>
          <Link to="/rmh-research/paper/doi/$" params={{ _splat: '10.48550/arxiv.1706.03762' }}>
            <span className="hm-f rr-formula" aria-hidden="true">
              a
            </span>
            <bdi dir="auto">{t('rr-home-begin-paper', { defaultValue: 'Attention Is All You Need' })}</bdi>
          </Link>
        </li>
        <li>
          <Link to="/rmh-research/authors/$authorId" params={{ authorId: 'A5023888391' }}>
            <span className="hm-f rr-formula" aria-hidden="true">
              a
            </span>
            <bdi dir="auto">Jason R Priem</bdi>
          </Link>
        </li>
        <li>
          <Link to="/rmh-research/paper/doi/$" params={{ _splat: '10.1038/nature14539' }}>
            <span className="hm-f rr-formula" aria-hidden="true">
              a
            </span>
            <span className="rr-num" dir="ltr">
              doi:10.1038/nature14539
            </span>
          </Link>
        </li>
        <li>
          <Link to="/rmh-research/r-index">
            <span className="hm-f rr-formula" aria-hidden="true" dir="ltr">
              f(ξ)
            </span>
            <span>{t('rr-home-begin-r', { defaultValue: 'The r-index of a researcher' })}</span>
          </Link>
        </li>
      </ul>
    </div>
  );
}

export default function HomePage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const pulse = useQuery(pulseQueryOptions());
  const arrive = useArrival(!pulse.isPending);
  const fig = (n: number) => formatFigure(n, i18n.language);
  const data = pulse.data && pulse.data.mode !== 'top' ? pulse.data : null;
  const counts = data ? new Map(data.fields.map((f) => [f.id, f.count])) : null;
  const sinceDate = data ? new Date(data.since) : null;
  const locale = figureLocale(i18n.language);
  const since = sinceDate ? new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(sinceDate) : '';
  const sinceFull = sinceDate
    ? new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(sinceDate)
    : '';
  const top = data ? data.results.slice(0, 10) : [];

  return (
    <>
      <section className="rr-wrap hm-hero" aria-labelledby="hm-h1">
        <div className="hm-hero-top">
          <h1 id="hm-h1" className="rr-display hm-h1">
            {t('rr-home-h1', { defaultValue: 'A question draws a line around the literature.' })}
          </h1>
          <div className="hm-hero-side">
            <p className="rr-lede hm-lede">
              {t('rr-home-lede-2', {
                defaultValue:
                  'Write a question. RMH reads it as a concept, draws its conditions and lists every work that falls under it, live from OpenAlex, PubMed and other open indexes.',
              })}
            </p>
            {/* Plate I, Frege's square of opposition: four judgements in the notation these pages are drawn in. */}
            <Plate placement="home" className="hm-plate" />
          </div>
        </div>
        <div className="hm-composer">
          <Composer variant="home" />
        </div>
        <BeginFrom />
      </section>

      <section className="rr-wrap rr-rule-top hm-section" aria-labelledby="hm-census">
        <div className="hm-sechead">
          <h2 id="hm-census" className="rr-h2">
            {data
              ? t('rr-home-census', { defaultValue: 'New articles since {{since}}', since })
              : t('rr-home-census-plain', { defaultValue: 'New articles by field' })}
          </h2>
          {data ? (
            <p className="rr-lede hm-sec-lede">
              {t('rr-home-census-lede', {
                defaultValue: '{{n}} articles in 26 fields. Each counts once, under its main field.',
                n: fig(data.total),
              })}
            </p>
          ) : null}
          {data ? (
            <p className="hm-src">
              {t('rr-home-census-src', {
                defaultValue: 'OpenAlex, articles dated {{since}} or later, grouped by primary field. Lengths share one linear scale.',
                since: sinceFull,
              })}
            </p>
          ) : null}
        </div>
        {pulse.isPending ? (
          <LedgerSkeleton rows={4} />
        ) : data ? (
          <div className={arrive}>
            <Census counts={counts} headingLevel="h3" />
          </div>
        ) : (
          <SourceError onRetry={() => void pulse.refetch()} />
        )}
      </section>

      {pulse.isPending || data ? (
        <section className="rr-wrap rr-rule-top hm-section" aria-labelledby="hm-top">
          <div className="hm-sechead">
            <h2 id="hm-top" className="rr-h2">
              {t('rr-home-top', { defaultValue: 'The ten most cited of them' })}
            </h2>
            {data ? (
              <p className="hm-src">
                {t('rr-home-top-src', {
                  defaultValue: 'Articles published since {{since}}, ordered by citations so far. OpenAlex.',
                  since: sinceFull,
                })}
              </p>
            ) : null}
          </div>
          {pulse.isPending ? (
            <LedgerSkeleton rows={5} />
          ) : (
            <div className={`hm-top ${arrive}`}>
              <ol className="rr-xrows">
                {top.slice(0, 5).map((w, i) => (
                  <WorkRow key={w.id || `${w.title}-${i}`} work={w} n={i + 1} i={i} />
                ))}
              </ol>
              {top.length > 5 ? (
                <ol className="rr-xrows" start={6}>
                  {top.slice(5).map((w, i) => (
                    <WorkRow key={w.id || `${w.title}-${i + 5}`} work={w} n={i + 6} i={i + 5} />
                  ))}
                </ol>
              ) : null}
            </div>
          )}
        </section>
      ) : null}

      <section className="rr-wrap rr-rule-top hm-section hm-kinds" aria-labelledby="hm-kinds">
        <h2 id="hm-kinds" className="rr-h2">
          {t('rr-home-kinds', { defaultValue: 'Three kinds of page' })}
        </h2>
        <div className="hm-kinds-g">
          <div>
            <p className="hm-glyph rr-formula" aria-hidden="true" dir="ltr">
              a
            </p>
            <h3 className="rr-h3">{t('rr-home-kind-object', { defaultValue: 'Objects' })}</h3>
            <p>
              {t('rr-home-kind-object-text', {
                defaultValue: 'A paper or a researcher, with every name it goes by and every concept it falls under.',
              })}
            </p>
          </div>
          <div>
            <p className="hm-glyph rr-formula" aria-hidden="true" dir="ltr">
              F(ξ)
            </p>
            <h3 className="rr-h3">{t('rr-home-kind-concept', { defaultValue: 'Concepts' })}</h3>
            <p>
              {t('rr-home-kind-concept-text', {
                defaultValue: 'A search, a field, a topic, the register or your library, with its number and the works under it.',
              })}
            </p>
            <p className="hm-links">
              <Link to="/rmh-research/search" search={{}}>
                {t('rr-home-link-search', { defaultValue: 'Search' })}
              </Link>
              <Link to="/rmh-research/fields">{t('rr-home-link-fields', { defaultValue: 'Fields' })}</Link>
              <Link to="/rmh-research/authors">{t('rr-home-link-register', { defaultValue: 'Register' })}</Link>
              <Link to="/rmh-research/library">{t('rr-home-link-library', { defaultValue: 'Library' })}</Link>
            </p>
          </div>
          <div>
            <p className="hm-glyph rr-formula" aria-hidden="true" dir="ltr">
              f(ξ) = y
            </p>
            <h3 className="rr-h3">{t('rr-home-kind-function', { defaultValue: 'Functions' })}</h3>
            <p>
              {t('rr-home-kind-function-text', {
                defaultValue: 'The r-index and every count by year. Give it an argument and read the value, with each step shown.',
              })}
            </p>
            <p className="hm-links">
              <Link to="/rmh-research/r-index">{t('rr-home-link-r', { defaultValue: 'r-index' })}</Link>
            </p>
          </div>
        </div>
        <p className="hm-src">
          {t('rr-home-kinds-src', {
            defaultValue: 'Object, concept and function, after Frege, Function and Concept (1891). Sense and reference, after Frege (1892).',
          })}
        </p>
      </section>
    </>
  );
}
