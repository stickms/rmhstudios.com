/**
 * The page as one sideways sheet: the scroller (the only scroll container on the page), its track of panels, the
 * site footer as the track's last panels, and the rail, the x-axis fixed along the bottom.
 *
 * ```tsx
 * <Tape axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }}>
 *   <Panel size="lead" tick="$1" x={0}>...</Panel>
 * </Tape>
 * ```
 *
 * Server HTML prints the first panel's readout and stop count from the panels passed directly as children (through
 * fragments and arrays too); a panel rendered inside another component is found once the page is live, or pass
 * `axis.initial`.
 */
import { Children, Fragment, isValidElement } from 'react';
import type { ReactElement, ReactNode } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Panel } from './Panel';
import type { PanelProps } from './Panel';
import { useTape } from './useTape';
import { Rail } from '../chrome/Rail';
import { SiteFooter, FOOTER_STOPS } from '../chrome/SiteFooter';

export interface TapeAxis {
  /** What x is on this page ("US dollars, log scale"). Printed on the rail after "x". */
  label: string;
  /** The readout for panels with an `x`. Without it, the readout is the tick of the panel under the marker. */
  readout?: (x: number) => string;
  /** The server readout, when the first panel is not a direct child. */
  initial?: string;
  /**
   * `false` leaves out the rail's stop count ("3 / 11"), for a page whose readout already counts (the article's
   * "Page 3 of 9"), so the rail never shows two numbers that disagree. Back and Forward still move stop to stop.
   */
  count?: false;
}

export interface TapeProps {
  axis: TapeAxis;
  /** The site footer as the last panels. Default true. */
  footer?: boolean;
  /** The ground behind the panels and under the rail. */
  tone?: 'paper' | 'deep';
  className?: string;
  children?: ReactNode;
}

function panelsOf(children: ReactNode): PanelProps[] {
  const out: PanelProps[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return;
    const el = child as ReactElement<PanelProps & { children?: ReactNode }>;
    if (el.type === Fragment) out.push(...panelsOf(el.props.children));
    else if (el.type === Panel) out.push(el.props);
  });
  return out;
}

export function Tape({ axis, footer = true, tone = 'paper', className = '', children }: TapeProps) {
  const { t } = useTranslation('c-rmh-capital');
  const count = (n: number, total: number) =>
    axis.count === false ? '' : t('ax-chrome-rail-count', { defaultValue: '{{n}} / {{total}}', n, total });
  const { tapeRef, controls } = useTape({ readout: axis.readout, count });
  // The router restores a scroller's position by its place in the document unless it carries an id, and every page's
  // scroller sits in the same place: without one, a link to another page opens it as far along as the page just
  // left. An id per address keeps Back and Forward returning to where the reader was and opens a new page at its start.
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const restorationId = `rc-tape:${pathname.replace(/[^\w/.~-]/g, '_')}`;

  const panels = panelsOf(children);
  const first = panels[0];
  const initial =
    axis.initial ??
    (first ? (first.x !== undefined && axis.readout ? axis.readout(first.x) : (first.tick ?? '')) : '');
  const stops = panels.filter((p) => p.stop ?? Boolean(p.id || p.tick)).length + (footer ? FOOTER_STOPS : 0);

  return (
    <div ref={tapeRef} className={`rc-tape ${className}`.trim()} data-tone={tone}>
      <div className="rc-scroller" data-rc-scroller="" data-scroll-restoration-id={restorationId}>
        <div className="rc-track" data-rc-track="">
          {children}
          {footer ? <SiteFooter /> : null}
        </div>
      </div>
      <Rail
        label={axis.label}
        readout={initial}
        count={stops ? count(1, stops) : ''}
        onBack={() => controls.current?.back()}
        onForward={() => controls.current?.forward()}
      />
    </div>
  );
}
