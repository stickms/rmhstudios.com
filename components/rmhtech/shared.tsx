/**
 * Adaptive Intelligence: furniture the pages not yet redrawn still use (buttons, the
 * cartouche page hero, plate headings and the closing band). The chrome is in Shell.tsx. Styles live in rmhtech.css under
 * `.tmc-root`. Everything renders complete in server HTML; scripts only add
 * behaviour.
 */
import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Frame, Gear, Neuron } from './ornament/Specimens';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';

/** Every fixed page of the microsite. Model and simulation pages go through `Cta`'s `modelId` and `simId`. */
export type AiTo =
  | '/adaptive-intelligence'
  | '/adaptive-intelligence/emulator'
  | '/adaptive-intelligence/models'
  | '/adaptive-intelligence/simulations'
  | '/adaptive-intelligence/compute'
  | '/adaptive-intelligence/neuromorphic'
  | '/adaptive-intelligence/ledger'
  | '/adaptive-intelligence/method'
  | '/adaptive-intelligence/open-problems'
  | '/adaptive-intelligence/ethics'
  | '/adaptive-intelligence/careers'
  | '/adaptive-intelligence/contact';

export const ACCESS_EMAIL = 'info@rmhstudios.com';
export const CAREERS_EMAIL = 'careers@rmhstudios.com';

/* ── controls ────────────────────────────────────────────────────────────── */

/** `lume` is the one bright button per view; `line` is the quiet one. */
export function Cta({
  to = '/adaptive-intelligence',
  modelId,
  simId,
  children,
  variant = 'lume',
}: {
  to?: AiTo;
  /** Link to a model page instead of a fixed page. */
  modelId?: ModelId;
  /** Link to a simulation study instead of a fixed page. */
  simId?: SimulationId;
  children: ReactNode;
  variant?: 'lume' | 'line';
}) {
  const className = `k-cta k-cta--${variant}`;
  if (modelId)
    return (
      <Link to="/adaptive-intelligence/models/$model" params={{ model: modelId }} className={className}>
        <span>{children}</span>
      </Link>
    );
  if (simId)
    return (
      <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: simId }} className={className}>
        <span>{children}</span>
      </Link>
    );
  return (
    <Link to={to} className={className}>
      <span>{children}</span>
    </Link>
  );
}

/** The stagger index for a first-screen element's CSS entrance. */
export const inStyle = (i: number) => ({ '--k-i': i }) as CSSProperties;

/* ── headings ────────────────────────────────────────────────────────────── */

/**
 * A section heading set like a plate in an engraved atlas of automata: the plate
 * number in Roman numerals, a Latin tag, then the heading and an optional lede.
 */
export function PlateHead({
  plate,
  family,
  title,
  lede,
  as: H = 'h2',
  id,
}: {
  plate: string;
  family: string;
  title: ReactNode;
  lede?: ReactNode;
  as?: 'h1' | 'h2';
  id?: string;
}) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <header className="k-plate" data-rise="">
      <p className="k-plate-no">
        <span>{t('plate', { defaultValue: 'Plate {{n}}', n: plate })}</span>
        <span className="k-plate-family" lang="la">
          {family}
        </span>
      </p>
      <H className="k-section" id={id}>
        {title}
      </H>
      {lede ? <p className="k-lede">{lede}</p> : null}
    </header>
  );
}

/**
 * The opening frame of an interior page: a brass cartouche around the title and
 * one line, with the page's drawing beside it. The entrance is CSS, so it runs
 * from first paint without waiting for scripts.
 */
export function PageHero({
  plate,
  family,
  title,
  line,
  specimen,
  children,
}: {
  plate: string;
  family: string;
  title: ReactNode;
  line: ReactNode;
  specimen: ReactNode;
  children?: ReactNode;
}) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-phero">
      <div className="k-phero-specimen" aria-hidden="true">
        {specimen}
      </div>
      <div className="k-wrap k-phero-grid">
        <Frame className="k-phero-frame">
          <p className="k-plate-no k-in" style={inStyle(0)}>
            <span>{t('plate', { defaultValue: 'Plate {{n}}', n: plate })}</span>
            <span className="k-plate-family" lang="la">
              {family}
            </span>
          </p>
          <h1 className="k-display k-in" style={inStyle(1)}>
            {title}
          </h1>
          <p className="k-lede k-in" style={inStyle(2)}>
            {line}
          </p>
          {children ? (
            <div className="k-actions k-in" style={inStyle(3)}>
              {children}
            </div>
          ) : null}
        </Frame>
      </div>
    </section>
  );
}

/**
 * The foot of a page: gears turning down into the dark, the closing line and
 * the call to action. (The hyperspace descent from the shared effects kit will
 * take over this band in a later pass; this is its designed static state.)
 */
export function ClosingBand({ line, body, children }: { line: ReactNode; body?: ReactNode; children: ReactNode }) {
  return (
    <section className="k-close">
      <div className="k-close-medusae" aria-hidden="true">
        <Gear teeth={20} className="k-close-m k-close-m--a" />
        <Neuron seed={11} depth={3} className="k-close-m k-close-m--b" />
        <Gear teeth={30} spokes={8} className="k-close-m k-close-m--c" />
      </div>
      <div className="k-wrap k-close-inner" data-rise="">
        <p className="k-section k-close-line">{line}</p>
        {body ? <p className="k-lede">{body}</p> : null}
        <div className="k-actions">{children}</div>
      </div>
    </section>
  );
}
