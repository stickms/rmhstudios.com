import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

/**
 * Placeholders in the shapes of what they stand for. Each one reuses the real element's own classes (a school row's
 * `.medapp-schoolrow` grid, a live row's `.medapp-liverow`, a fact table's `.medapp-defs`, a chart's `.medapp-chart`
 * panel), so the content lands where the placeholder was. Lines are one line box of the real text's class with a
 * glyph-height well in it, so a line of placeholder is as tall as a line of text. No shimmer (R5).
 */

/** One line of placeholder text inside an element that sets the font (a `p.medapp-row__name`, a `dt`, …). */
export function SkeletonLine({ width, className }: { width: string; className?: string }) {
  return (
    <span aria-hidden="true" className={cn('flex h-[1lh] items-center', className)}>
      <span className="medapp-skeleton h-[0.72em] max-w-full" style={{ inlineSize: width }} />
    </span>
  );
}

const W = ['14rem', '11rem', '16rem', '12rem', '15rem', '10rem', '13rem', '12.5rem'];

/** One generic row: a disc, a name and a line, in a paper panel. For lists with no row of their own below. */
export function ListSkeleton({ rows = 8 }: { rows?: number }) {
  return (
    <div aria-hidden="true" className="medapp-panel">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="medapp-row items-center">
          <span className="medapp-skeleton medapp-skeleton--round size-9" />
          <div className="medapp-row__body flex flex-col gap-2">
            <span className="medapp-skeleton h-4 w-48 max-w-full" />
            <span className="medapp-skeleton h-3 w-32 max-w-full" />
          </div>
        </div>
      ))}
    </div>
  );
}

/**
 * The index's school rows (`IndexPage`): the 40px crest, the name and place, the newest status's words and disc, and the
 * round save button, in the same `.medapp-schoolrow` grid (including its phone layout).
 */
export function SchoolRowsSkeleton({ rows = 8 }: { rows?: number }) {
  return (
    <ul aria-hidden="true" className="medapp-panel medapp-rows">
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="medapp-row medapp-schoolrow">
          <span className="medapp-crestbadge">
            <span className="medapp-skeleton medapp-crest medapp-crest--40" />
          </span>
          <div className="medapp-row__body">
            <p className="medapp-row__name">
              <SkeletonLine width={W[i % W.length]!} />
            </p>
            <p className="medapp-row__meta">
              <SkeletonLine width="9rem" />
            </p>
            <p className="medapp-row__meta medapp-row__reported">
              <SkeletonLine width="10rem" />
            </p>
          </div>
          <span className="medapp-latest">
            <span className="medapp-latest__text">
              <SkeletonLine width="5rem" className="medapp-latest__label" />
              <SkeletonLine width="3.5rem" className="medapp-latest__when" />
            </span>
            <span className="medapp-skeleton medapp-skeleton--disc medapp-status-icon--sm medapp-latest__disc" />
          </span>
          <span className="medapp-skeleton medapp-round" />
        </li>
      ))}
    </ul>
  );
}

/** Live events (`LiveRow`, not compact): crest, name, status, the place line, the time at the row's end. */
export function LiveRowsSkeleton({ rows = 8 }: { rows?: number }) {
  return (
    <div aria-hidden="true" className="medapp-panel">
      <ul className="medapp-rows">
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="medapp-row medapp-liverow">
          <span className="medapp-crestbadge">
            <span className="medapp-skeleton medapp-crest medapp-crest--40" />
          </span>
          <div className="medapp-row__body">
            <p className="medapp-row__name">
              <SkeletonLine width={W[i % W.length]!} />
            </p>
            <p className="medapp-row__status">
              <SkeletonLine width="7rem" />
            </p>
            <p className="medapp-row__meta">
              <SkeletonLine width="12rem" />
            </p>
          </div>
          <SkeletonLine width="3.5rem" className="medapp-liverow__when" />
        </li>
      ))}
      </ul>
    </div>
  );
}

/**
 * A facts section (`Curriculum`, `AdmissionsFacts`): its panel, its heading (pass the real one, it is static) and
 * label / value rows of `.medapp-defs--facts`.
 */
export function FactsSkeleton({ heading, rows = 4 }: { heading?: ReactNode; rows?: number }) {
  return (
    <section aria-hidden="true" className="medapp-section medapp-section--panel">
      {heading ?? (
        <h2 className="medapp-h2">
          <SkeletonLine width="10rem" />
        </h2>
      )}
      <dl className="medapp-defs medapp-defs--facts">
        {Array.from({ length: rows }, (_, i) => (
          <div key={i}>
            <dt>
              <SkeletonLine width={['8rem', '10rem', '7rem', '9rem'][i % 4]!} />
            </dt>
            <dd>
              <SkeletonLine width={['5rem', '3rem', '6rem', '4rem'][i % 4]!} />
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/**
 * One chart: the `.medapp-chart` panel (border, padding, surface) with its title and sub as lines and the plot as a
 * block at the chart's height. It used to be a bare 224px block with no panel, so the chart's frame and title arrived
 * around it.
 */
export function ChartSkeleton({ plot = 'h-56' }: { plot?: string } = {}) {
  return (
    <figure aria-hidden="true" className="medapp-chart">
      <span className="medapp-chart__title">
        <SkeletonLine width="12rem" />
      </span>
      <span className="medapp-chart__sub">
        <SkeletonLine width="18rem" />
      </span>
      <span className={cn('medapp-chart__plot medapp-skeleton block w-full', plot)} />
    </figure>
  );
}

/** A school's key facts while the school loads: two wash tiles of `.medapp-tiles` with a label and a value line. */
export function SchoolTilesSkeleton() {
  return (
    <dl aria-hidden="true" className="medapp-tiles">
      {[0, 1].map((i) => (
        <div key={i} className="medapp-tile">
          <dt>
            <SkeletonLine width="8rem" />
          </dt>
          <dd>
            <SkeletonLine width="5rem" />
          </dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * One school list on My lists (`ListSection`): the paper panel, the list's name and count, its "⋯" and school rows in
 * `ListItemRow`'s parts (40px crest, name, meta line, the row's own "⋯").
 */
export function ListPanelSkeleton({ rows = 3 }: { rows?: number }) {
  return (
    <section aria-hidden="true" className="medapp-section medapp-section--panel">
      <div className="medapp-head">
        <div className="medapp-head__text">
          <h2 className="medapp-h2">
            <SkeletonLine width="9rem" />
          </h2>
          <p className="medapp-meta">
            <SkeletonLine width="5rem" />
          </p>
        </div>
        <span className="medapp-skeleton medapp-round" />
      </div>
      <ul className="medapp-rows medapp-rows--ruled">
        {Array.from({ length: rows }, (_, i) => (
          <li key={i}>
            <div className="medapp-item">
              <div className="medapp-item__head medapp-item__head--school">
                <span className="medapp-skeleton medapp-crest medapp-crest--40" />
                <div className="medapp-item__title">
                  <p className="medapp-name">
                    <SkeletonLine width={W[i % W.length]!} />
                  </p>
                  <p className="medapp-meta">
                    <SkeletonLine width="10rem" />
                  </p>
                </div>
                <div className="medapp-item__actions">
                  <span className="medapp-skeleton medapp-round" />
                </div>
              </div>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** A form panel (the tracker's "This cycle", a stats step): heading, then labelled fields at the control height. */
export function FormPanelSkeleton({ fields = 2 }: { fields?: number }) {
  return (
    <section aria-hidden="true" className="medapp-section medapp-section--panel">
      <h2 className="medapp-h2">
        <SkeletonLine width="8rem" />
      </h2>
      <div className="medapp-fields">
        {Array.from({ length: fields }, (_, i) => (
          <div key={i} className="medapp-fieldset">
            <span className="medapp-label">
              <SkeletonLine width="6rem" />
            </span>
            <span className="medapp-skeleton block h-[var(--app-med-control)] w-full" />
          </div>
        ))}
      </div>
    </section>
  );
}

/**
 * Shows `skeleton` until `ready`, then the content, which fades in only when the skeleton was seen (M9). Content that
 * is ready on first render (server rendered, cached) gets no fade. A changed filter never brings the skeleton back: the
 * query keeps its previous answer (`placeholderData`) and the caller passes `stale` to dim it until the new one lands.
 *
 * The waiting state is a status region with a name ("Loading…"): the skeletons are `aria-hidden`, and a screen reader
 * used to hear nothing at all until the content came. It wears the same `.medapp-swap` class as the content, so a
 * parent's layout rules (`.medapp-fill > .medapp-swap`) hold for both.
 */
export function SkeletonSwap({
  ready,
  skeleton = <ListSkeleton />,
  stale = false,
  label,
  children,
}: {
  ready: boolean;
  /** Defaults to the list-row skeleton. */
  skeleton?: ReactNode;
  /** The content is the previous answer while a changed filter loads: dimmed and busy, never replaced by a skeleton. */
  stale?: boolean;
  /** What is loading, for the status region (defaults to "Loading…"). */
  label?: string;
  children: ReactNode;
}) {
  const { t } = useTranslation('medschools');
  const arrival = useArrival(ready);
  return ready ? (
    <div className={cn(arrival, 'medapp-swap', stale && 'medapp-stale')} aria-busy={stale || undefined}>
      {children}
    </div>
  ) : (
    <div className="medapp-swap" role="status" aria-busy="true">
      {/* The label after the skeleton, so a parent's `.medapp-swap > .medapp-panel:first-child` rule still finds the
          panel. */}
      {skeleton}
      <span className="sr-only">{label ?? t('loading', { defaultValue: 'Loading…' })}</span>
    </div>
  );
}
