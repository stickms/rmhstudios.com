/**
 * Pieces the public front pages share: the plate-numbered page head, the closing band (the stair that leads on),
 * and a figure row of large engraved numerals.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Engrave } from '../motion/Engrave';
import { Chain, CornerFiligree, Rosette, StairRule } from '../site/ornament';

export function PageHead({
  numeral,
  kicker,
  title,
  lede,
  children,
}: {
  numeral: string;
  kicker: string;
  title: string;
  lede: string;
  children?: ReactNode;
}) {
  return (
    <Engrave as="header" className="lx-pagehead">
      <Chain className="lx-pagehead__chain lx-pagehead__chain--start" links={11} />
      <Chain className="lx-pagehead__chain lx-pagehead__chain--end" links={7} />
      <div className="lx-pagehead__frame">
        <CornerFiligree className="lx-corner--ss" />
        <CornerFiligree className="lx-corner--se" />
        <CornerFiligree className="lx-corner--es" />
        <CornerFiligree className="lx-corner--ee" />
        <p className="lx-kicker" data-rise>
          <span className="lx-kicker__plate">{numeral}</span>
          {kicker}
        </p>
        <h1 className="lx-display" data-rise>
          {title}
        </h1>
        <p className="lx-lede" data-rise>
          {lede}
        </p>
        {children ? (
          <div className="lx-actions" data-rise>
            {children}
          </div>
        ) : null}
      </div>
    </Engrave>
  );
}

/** The closing band: a last stair-rule and the way on (into the app). */
export function Closing({ title, line }: { title: string; line: string }) {
  const { t } = useTranslation('c-rmhladder');
  return (
    <Engrave as="section" className="lx-closing" start="top 88%">
      <StairRule />
      <div className="lx-closing__inner">
        <Rosette className="lx-closing__rosette" />
        <h2 className="lx-display lx-display--md" data-rise>
          {title}
        </h2>
        <p className="lx-lede" data-rise>
          {line}
        </p>
        <div className="lx-actions lx-actions--center" data-rise>
          <Link to="/rmhladder/jobs" className="lx-btn" data-variant="primary">
            {t('cta.browse', { defaultValue: 'Browse verified jobs' })}
          </Link>
          <Link to="/rmhladder/pipeline" className="lx-btn">
            {t('cta.pipeline', { defaultValue: 'Open your pipeline' })}
          </Link>
        </div>
      </div>
    </Engrave>
  );
}

/** A section heading with its plate number, set as an inscription. */
export function SectionHead({
  numeral,
  title,
  line,
  id,
}: {
  numeral: string;
  title: string;
  line?: string;
  id?: string;
}) {
  return (
    <div className="lx-sechead">
      <StairRule numeral={numeral} />
      <h2 className="lx-display lx-display--md" id={id} data-rise>
        {title}
      </h2>
      {line ? (
        <p className="lx-lede" data-rise>
          {line}
        </p>
      ) : null}
    </div>
  );
}
