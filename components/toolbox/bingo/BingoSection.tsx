import { useId, type ReactNode } from 'react';
import '@/components/ui/orbit-page.css';

/**
 * A step of the bingo tool in the site's own parts (components/ui/orbit-page.css): the 20px section head with a mono
 * count or an action at its end, over one white plate. `bare` leaves the plate out, for a section whose content is a
 * plate already (a card).
 */
export function BingoSection({
  title,
  count,
  action,
  bare = false,
  children,
}: {
  title: string;
  count?: ReactNode;
  action?: ReactNode;
  bare?: boolean;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section aria-labelledby={id}>
      <div className="orbit-section__head min-h-9 items-center!">
        <h2 id={id} className="orbit-section__title">
          {title}
        </h2>
        {count !== undefined && <span className="orbit-section__count">{count}</span>}
        {action}
      </div>
      <div className={bare ? 'flex flex-col gap-4' : 'orbit-panel flex flex-col gap-5'}>{children}</div>
    </section>
  );
}

/** A labelled group of controls that is not one field: the words over a row of chips. */
export function BingoField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      {/* The group inside carries the same words as its name. */}
      <span aria-hidden className="text-sm leading-snug font-medium text-site-text">
        {label}
      </span>
      {children}
    </div>
  );
}
