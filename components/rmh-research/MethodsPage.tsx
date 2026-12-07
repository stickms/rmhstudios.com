/**
 * /rmh-research/methods — how a paper enters the archive and how it is measured.
 *
 *   1. head          the cartouche
 *   2. the passage   pinned: a manuscript's five stages, submission to measure,
 *                    one per step, with a wax seal pressed at admission
 *   3. the checks    the rules every paper in the archive keeps (the same rules
 *                    lib/rmh-research/__tests__/catalog.test.ts enforces)
 *   4. the measure   what a citation is worth, pointing to the r-index
 *
 * The review procedure is the academy's own, in the in-universe register of
 * the archive (see the footer notice); the checks and the measure are exactly
 * what the code does.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ARCHIVE_STATS } from '@/lib/rmh-research/catalog';
import { CARRIED_WEIGHT, GRACE_YEARS } from '@/lib/rmh-research/r-index';
import { Flythrough, FlythroughSection } from '@/components/venture-fx/Flythrough';
import { RefereeFlip } from './fx';
import { Seal } from './ornament';
import { AcanthusRule, Arrow, PageHead, Scene, SceneDots, SecHead, Step, useNumber } from './shared';

export default function MethodsPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();

  const stages = [
    {
      k: 'submit',
      name: t('met-stage-1', { defaultValue: 'Submission' }),
      body: t('met-stage-1-body', {
        defaultValue:
          'A manuscript arrives with a title, an abstract, its keywords, a home field and its reference list. A reference may only name a paper already in the archive, published the same year or earlier. A paper cannot cite the future.',
      }),
    },
    {
      k: 'referees',
      name: t('met-stage-2', { defaultValue: 'Two referees, one from elsewhere' }),
      body: t('met-stage-2-body', {
        defaultValue:
          'One referee works in the paper’s field. The second is drawn from another division entirely, because the academy’s measure rewards results that travel, and a result should be legible to someone it might travel to. Neither referee may share an author with the paper or with any paper it cites.',
      }),
    },
    {
      k: 'answer',
      name: t('met-stage-3', { defaultValue: 'The answer to review' }),
      body: t('met-stage-3-body', {
        defaultValue:
          'The authors answer each point in writing. Reports and replies are filed with the paper; a claim the authors cannot support is cut from the abstract, not softened.',
      }),
    },
    {
      k: 'admit',
      name: t('met-stage-4', { defaultValue: 'Admission and the seal' }),
      body: t('met-stage-4-body', {
        defaultValue:
          'An admitted paper takes a permanent kebab-case identifier, which becomes the last part of its address, and a venue: one of the academy’s journals, proceedings or report series. It is never renumbered and never removed.',
      }),
    },
    {
      k: 'measure',
      name: t('met-stage-5', { defaultValue: 'The measure' }),
      body: t('met-stage-5-body', {
        defaultValue:
          'From then on its citations are counted by the r-index rules: independent, live, and doubled when they cross a field. Its resonance, and its authors’ r-index, change as later papers cite it.',
      }),
    },
  ];

  const checks = [
    { k: t('met-check-1-k', { defaultValue: 'Identifiers' }), v: t('met-check-1-v', { defaultValue: 'Every paper and author has a unique kebab-case id.' }) },
    { k: t('met-check-2-k', { defaultValue: 'Bylines' }), v: t('met-check-2-v', { defaultValue: 'Every paper has a known field, named authors or an institutional byline, a title and an abstract.' }) },
    { k: t('met-check-3-k', { defaultValue: 'References' }), v: t('met-check-3-v', { defaultValue: 'Every reference resolves to a paper in the archive, is never later than the citing paper, and is never listed twice.' }) },
    { k: t('met-check-4-k', { defaultValue: 'Fellows' }), v: t('met-check-4-v', { defaultValue: 'Every author has a known home field and at least one paper.' }) },
    { k: t('met-check-5-k', { defaultValue: 'Ranking' }), v: t('met-check-5-v', { defaultValue: 'Every author is ranked exactly once, best r-index first.' }) },
  ];

  return (
    <div className="met">
      <PageHead
        crumbs={[{ label: t('nav-methods', { defaultValue: 'Methods & review' }) }]}
        kicker={t('met-kicker', { defaultValue: 'Statutes of the archive' })}
        title={t('met-title', { defaultValue: 'Methods & Peer Review' })}
        lede={t('met-lede', {
          defaultValue: 'How a manuscript becomes a paper in the archive, the rules every paper keeps once it is there, and how its reach is measured.',
        })}
      />

      <Scene len={stages.length + 1} steps={stages.length} className="met-passage" pinClassName="met-pin" aria-labelledby="met-passage-h">
        <div className="wrap met-in">
          <header className="met-head">
            <span className="label">{t('met-passage-label', { defaultValue: 'The passage of a manuscript' })}</span>
            <h2 className="h2" id="met-passage-h">
              {t('met-passage-title', { defaultValue: 'From submission to measure, in five stages' })}
            </h2>
          </header>
          <div className="met-body">
            <ol className="met-index" aria-hidden="true">
              {stages.map((s, i) => (
                <li key={s.k} className="met-index-item" data-dot={i}>
                  <span className="num">{i + 1}</span> {s.name}
                </li>
              ))}
            </ol>
            <div className="sc-stack met-stages">
              {stages.map((s, i) => (
                <Step key={s.k} index={i} count={stages.length} className="met-stage">
                  <p className="met-stage-no num">
                    {t('met-stage-of', { defaultValue: 'Stage {{index}} of {{total}}', index: i + 1, total: stages.length })}
                  </p>
                  <h3 className="met-stage-name">{s.name}</h3>
                  <p className="body met-stage-body">{s.body}</p>
                  {s.k === 'admit' ? (
                    <Seal className="met-seal" label={t('seal-ring-admitted', { defaultValue: 'ADMISSUM · ADMITTED TO THE ARCHIVE · ' })} />
                  ) : null}
                </Step>
              ))}
            </div>
          </div>
          <div className="met-foot">
            <SceneDots count={stages.length} />
            <div className="scene-rail" />
          </div>
        </div>
      </Scene>

      <section className="sec sec--tight met-referees" aria-labelledby="met-ref-h">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead label={t('met-ref-label', { defaultValue: 'The two reports' })} title={<span id="met-ref-h">{t('met-ref-title', { defaultValue: 'One report, two readers' })}</span>} />
          </div>
          <div className="split-main">
            <RefereeFlip />
          </div>
        </div>
      </section>

      <Flythrough
        className="met-fly"
        toggleClassName="btn"
        enterLabel={t('fx-fly-on', { defaultValue: 'Fly through the statutes' })}
        exitLabel={t('fx-fly-off', { defaultValue: 'Back to the page' })}
        navLabel={t('fx-fly-nav', { defaultValue: 'Statutes' })}
      >
      <FlythroughSection label={t('met-checks-label', { defaultValue: 'What the archive checks' })} className="met-fly-sec" id="met-checks-bay">
      <section className="sec sec--rule" aria-labelledby="met-checks">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead
              label={t('met-checks-label', { defaultValue: 'What the archive checks' })}
              title={<span id="met-checks">{t('met-checks-title', { defaultValue: 'Five rules, kept by every paper' })}</span>}
              lede={t('met-checks-lede', {
                defaultValue: 'These are checked every time the archive is built. A paper that breaks one does not enter: of {{papers}} papers, none do.',
                papers: n(ARCHIVE_STATS.papers),
              })}
            />
          </div>
          <dl className="split-main kv met-kv" data-rv="stagger">
            {checks.map((c) => (
              <div key={c.k}>
                <dt>{c.k}</dt>
                <dd>{c.v}</dd>
              </div>
            ))}
          </dl>
        </div>
      </section>
      </FlythroughSection>
      <FlythroughSection label={t('met-measure-label', { defaultValue: 'The measure' })} className="met-fly-sec" id="met-measure-bay">
      <section className="sec sec--rule" aria-labelledby="met-measure">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead label={t('met-measure-label', { defaultValue: 'The measure' })} title={<span id="met-measure">{t('met-measure-title', { defaultValue: 'What one citation is worth' })}</span>} />
          </div>
          <div className="split-main stack-m">
            <ul className="met-worth" data-rv="stagger">
              <li>
                <span className="met-worth-v num">0</span>
                <span className="body">{t('met-worth-self', { defaultValue: 'From a paper that shares an author with the one it cites.' })}</span>
              </li>
              <li>
                <span className="met-worth-v num">0</span>
                <span className="body">
                  {t('met-worth-dead', {
                    defaultValue: 'From a paper nobody independent went on to cite, unless it is from the last {{years}} years of the archive.',
                    years: n(GRACE_YEARS),
                  })}
                </span>
              </li>
              <li>
                <span className="met-worth-v num">1</span>
                <span className="body">{t('met-worth-live', { defaultValue: 'From an independent paper in the same field that was itself built on.' })}</span>
              </li>
              <li>
                <span className="met-worth-v num">{n(CARRIED_WEIGHT)}</span>
                <span className="body">{t('met-worth-carried', { defaultValue: 'From such a paper in another field.' })}</span>
              </li>
            </ul>
            <Link className="btn-text" to="/rmh-research/r-index">
              {t('met-measure-link', { defaultValue: 'The r-index, explained by scrolling' })} <Arrow />
            </Link>
          </div>
        </div>
        <div className="wrap">
          <AcanthusRule />
        </div>
      </section>
      </FlythroughSection>
      </Flythrough>
    </div>
  );
}
