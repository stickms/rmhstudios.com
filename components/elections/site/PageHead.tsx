/**
 * The furniture every RMH Elections page is built from: `PageHead` (festoon,
 * ribbon eyebrow, display title, lede, filigree), `Panel` (a titled block of the
 * page, optionally framed in a cartouche) and `Host` (the Briefing Room host's
 * cut-out standing on the top edge of a block, never over its text).
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Cartouche, Filigree, Ribbon, Rosette, Swag } from './ornament';
import { BriefingPortrait, HOST_NAME } from '../BriefingPortrait';
import { cn } from '@/lib/utils';

export function PageHead({
  eyebrow,
  title,
  lede,
  children,
}: {
  eyebrow: string;
  title: ReactNode;
  lede?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <header className="el-phead">
      <Swag className="el-phead__swag" />
      <Rosette size={72} className="el-phead__rosette el-phead__rosette--s" spin />
      <Rosette size={72} className="el-phead__rosette el-phead__rosette--e" spin />
      <div className="el-wrap el-phead__in">
        <Ribbon>{eyebrow}</Ribbon>
        <h1 className="el-display el-phead__title" data-el-rise="">
          {title}
        </h1>
        {lede ? (
          <p className="el-lede el-phead__lede" data-el-rise="">
            {lede}
          </p>
        ) : null}
        {children}
        <Filigree className="el-phead__rule" />
      </div>
    </header>
  );
}

export function Panel({
  id,
  title,
  eyebrow,
  lede,
  frame = false,
  tone,
  className,
  children,
}: {
  id: string;
  title: ReactNode;
  eyebrow?: string;
  lede?: ReactNode;
  /** Set the block inside a gilt cartouche. */
  frame?: boolean;
  tone?: 'vellum' | 'salon' | 'ivory';
  className?: string;
  children: ReactNode;
}) {
  const head = (
    <div className="el-panel__head" data-el-rise="">
      {eyebrow ? <p className="el-eyebrow el-panel__eyebrow">{eyebrow}</p> : null}
      <h2 id={`${id}-h`} className="el-h2">
        {title}
      </h2>
      {lede ? <p className="el-panel__lede">{lede}</p> : null}
    </div>
  );
  return (
    <section id={id} className={cn('el-panel', tone === 'salon' && 'el-panel--salon', className)} aria-labelledby={`${id}-h`}>
      <div className="el-wrap">
        {frame ? (
          <Cartouche tone={tone ?? 'vellum'}>
            {head}
            {children}
          </Cartouche>
        ) : (
          <>
            {head}
            {children}
          </>
        )}
      </div>
    </section>
  );
}

export function Host({
  variant,
  flip,
  lead,
  className,
  children,
}: {
  variant: number;
  flip?: boolean;
  className?: string;
  lead?: ReactNode;
  children: ReactNode;
}) {
  const { t } = useTranslation('c-elections');
  return (
    <div className={cn('el-briefing', lead ? 'el-briefing--reserve' : undefined, className)}>
      {lead ? <div className="el-briefing__lead">{lead}</div> : null}
      <BriefingPortrait
        variant={variant}
        flip={flip}
        className="el-briefing__portrait"
        drift={28}
        caption={`${HOST_NAME} · ${t('portrait.role', { defaultValue: 'Briefing Room host' })}`}
      />
      {children}
    </div>
  );
}

/** The loading block while the first snapshot is on its way. */
export function Skel() {
  return <div className="el-box el-skel" aria-busy />;
}
