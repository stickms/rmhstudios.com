/**
 * RMH Datacenter: the furniture of the older cathedral skin (legacy.css), kept only for the pages that have not been
 * redesigned yet (network, cooling, platform, SLA, sustainability, tour, contact). The chrome (bar, menu, footer,
 * `DcLink`) lives in `chrome.tsx`; the last chunk of the redesign deletes this file with its sheet.
 */
import type { ReactNode } from 'react';
import { DcLink } from './chrome';
import type { DcTo } from './chrome';
import { Busbar, FrameCorners } from './ornament';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { Counter } from './motion/Counter';

export { DcLink } from './chrome';
export type { DcStaticTo, DcTo } from './chrome';

/* ── controls ────────────────────────────────────────────────────────────── */

/** `gilt` is the one filled button per view; `line` the engraved outline. */
export function Cta({
  to,
  children,
  variant = 'gilt',
  intent,
  hash,
}: {
  to: DcTo;
  children: ReactNode;
  variant?: 'gilt' | 'line';
  intent?: string;
  hash?: string;
}) {
  return (
    <DcLink to={to} intent={intent} hash={hash} className={`dc-cta dc-cta-${variant}`}>
      {children}
    </DcLink>
  );
}

/** A small-capitals kicker over a heading: the marker every section opens with. */
export function SectionHead({
  kicker,
  heading,
  id,
  as: Heading = 'h2',
  lede,
}: {
  kicker: string;
  heading: string;
  id?: string;
  as?: 'h2' | 'h3';
  lede?: ReactNode;
}) {
  return (
    <Rise className="dc-head">
      <p className="dc-kicker">{kicker}</p>
      <Heading id={id} className="dc-h2">
        {heading}
      </Heading>
      {lede ? <p className="dc-lede">{lede}</p> : null}
    </Rise>
  );
}

/** The gilt spec table: a `<dl>` of labelled rows on engraved rules. */
export function Ledger({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <dl className={`dc-ledger ${className}`.trim()}>{children}</dl>;
}

export function LedgerRow({ term, children }: { term: string; children: ReactNode }) {
  return (
    <div className="dc-ledger-row">
      <dt>{term}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/**
 * A figure in a cartouche. `tone="load"` glazes it amber: the site's one semantic use of colour, kept from the old
 * section — anything reporting POWER or HEAT is amber, anything reporting HEALTH is gilt, so "148 MW" and "1.12 PUE"
 * read as different kinds of number before either label does. `count` ticks a plain number up on enter.
 */
export function Cartouche({
  label,
  value,
  note,
  tone = 'health',
  count,
}: {
  label: string;
  value: string;
  note: string;
  tone?: 'health' | 'load';
  count?: { value: number; decimals?: number; prefix?: string; suffix?: string };
}) {
  return (
    <li className={`dc-cartouche${tone === 'load' ? ' is-load' : ''}`}>
      <span className="dc-cartouche-label">{label}</span>
      <span className="dc-cartouche-value">
        {count ? (
          <Counter value={count.value} decimals={count.decimals} prefix={count.prefix} suffix={count.suffix} />
        ) : (
          value
        )}
      </span>
      <span className="dc-cartouche-note">{note}</span>
    </li>
  );
}

/** A row of cartouches. */
export function Cartouches({ children }: { children: ReactNode }) {
  return (
    <Rise as="ul" stagger className="dc-cartouches">
      {children}
    </Rise>
  );
}

/** A gilded frame with filigree corners round its children (a reliquary). */
export function Frame({ children, className = '' }: { children: ReactNode; className?: string }) {
  return (
    <Draw className={`dc-frame ${className}`.trim()}>
      <FrameCorners />
      <div className="dc-frame-body">{children}</div>
    </Draw>
  );
}

/** The divider between sections, drawn in as it arrives. */
export function Divider() {
  return (
    <Draw className="dc-divider" duration={1.1}>
      <Busbar />
    </Draw>
  );
}

/**
 * The opening frame of an interior page: an arched title panel with the page's kicker, its title in display type and
 * one line under it. `art` is the page's own drawing, set beside the title.
 */
export function PageHero({
  kicker,
  title,
  line,
  art,
}: {
  kicker: string;
  title: string;
  line?: ReactNode;
  art?: ReactNode;
}) {
  return (
    <header className={`dc-phero${art ? ' has-art' : ''}`}>
      <div className="dc-wrap dc-phero-inner">
        <Rise className="dc-phero-copy">
          <p className="dc-kicker">{kicker}</p>
          <h1 className="dc-display">{title}</h1>
          {line ? <p className="dc-lede dc-illuminated">{line}</p> : null}
        </Rise>
        {art ? <div className="dc-phero-art">{art}</div> : null}
      </div>
    </header>
  );
}

/**
 * The foot of a content page: the closing line and the call to action, under a vault. Every page ends with one except
 * Contact and the status pages.
 */
export function ClosingBand({
  kicker,
  heading,
  body,
  children,
}: {
  kicker: string;
  heading: string;
  body?: string;
  children: ReactNode;
}) {
  return (
    <section className="dc-closing">
      <div className="dc-wrap">
        <Frame className="dc-closing-frame">
          <p className="dc-kicker">{kicker}</p>
          <h2 className="dc-h1">{heading}</h2>
          {body ? <p className="dc-lede">{body}</p> : null}
          <div className="dc-actions">{children}</div>
        </Frame>
      </div>
    </section>
  );
}
