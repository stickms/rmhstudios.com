import * as React from 'react';
import type { LucideIcon } from 'lucide-react';
import { cn } from '@/lib/utils';
import { GlideIndicator, useTabGlide } from '@/components/ui/use-tab-glide';

export interface TabItem {
  id: string;
  label: string;
  icon?: LucideIcon;
  count?: number;
  disabled?: boolean;
}

export interface TabRenderProps {
  active: boolean;
  id: string;
  'aria-current': 'page' | undefined;
  className: string;
  title?: string;
  children: React.ReactNode;
}

interface TabsProps {
  tabs: TabItem[];
  value: string;
  onChange?: (id: string) => void;
  className?: string;
  /** Link mode: render each tab yourself (a route `<Link>`), wearing `props.className`. */
  renderTab?: (tab: TabItem, props: TabRenderProps) => React.ReactNode;
  'aria-label'?: string;
  size?: 'sm' | 'default';
}

/**
 * The ladder's tab strip: a row of engraved stair-treads, the current one inked and underscored. Button mode is a
 * real `tablist` with arrow-key movement; link mode (renderTab) is a `nav` of links with `aria-current`.
 */
export function Tabs({ tabs, value, onChange, className, renderTab, 'aria-label': ariaLabel }: TabsProps) {
  const idBase = React.useId();
  const refs = React.useRef<Array<HTMLButtonElement | null>>([]);
  // The underscore glides from tread to tread (M8, components/ui/use-tab-glide.tsx); at rest each tread draws its own.
  const stripRef = React.useRef<HTMLElement | null>(null);
  const indicatorRef = React.useRef<HTMLSpanElement | null>(null);
  useTabGlide(stripRef, indicatorRef, value, ':scope > .lx-tabs__tab.is-active');

  const face = (tab: TabItem) => (
    <>
      {tab.icon ? <tab.icon className="lx-tabs__icon" aria-hidden /> : null}
      <span>{tab.label}</span>
      {typeof tab.count === 'number' ? <span className="lx-tabs__count">{tab.count}</span> : null}
    </>
  );

  if (renderTab) {
    return (
      <nav ref={stripRef} aria-label={ariaLabel} className={cn('lx-tabs', className)}>
        <GlideIndicator ref={indicatorRef} />
        {tabs.map((tab) => {
          const active = tab.id === value;
          return (
            <React.Fragment key={tab.id}>
              {renderTab(tab, {
                active,
                id: `${idBase}-${tab.id}`,
                'aria-current': active ? 'page' : undefined,
                className: cn('lx-tabs__tab', active && 'is-active'),
                children: face(tab),
              })}
            </React.Fragment>
          );
        })}
      </nav>
    );
  }

  const move = (from: number, delta: number) => {
    const enabled = tabs.map((t, i) => (t.disabled ? -1 : i)).filter((i) => i >= 0);
    const at = enabled.indexOf(from);
    const next = enabled[(at + delta + enabled.length) % enabled.length];
    if (next === undefined) return;
    refs.current[next]?.focus();
    onChange?.(tabs[next]!.id);
  };

  return (
    <div
      ref={(el) => {
        stripRef.current = el;
      }}
      role="tablist"
      aria-label={ariaLabel}
      className={cn('lx-tabs', className)}
    >
      <GlideIndicator ref={indicatorRef} />
      {tabs.map((tab, i) => {
        const active = tab.id === value;
        return (
          <button
            key={tab.id}
            ref={(el) => {
              refs.current[i] = el;
            }}
            type="button"
            role="tab"
            id={`${idBase}-${tab.id}`}
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            disabled={tab.disabled}
            className={cn('lx-tabs__tab', active && 'is-active')}
            onClick={() => onChange?.(tab.id)}
            onKeyDown={(e) => {
              const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
              if (e.key === 'ArrowRight') move(i, rtl ? -1 : 1);
              else if (e.key === 'ArrowLeft') move(i, rtl ? 1 : -1);
              else return;
              e.preventDefault();
            }}
          >
            {face(tab)}
          </button>
        );
      })}
    </div>
  );
}
