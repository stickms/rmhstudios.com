import * as React from 'react';
import { cn } from '@/lib/utils';

interface SectionProps {
  title?: React.ReactNode;
  id?: string;
  className?: string;
  /** The id of an element that names the section, when it has no `title` of its own. */
  labelledBy?: string;
  children: React.ReactNode;
}

/** A block set off from the one before it by an engraved double rule. The first in its parent draws none. */
export function Section({ title, id, className, labelledBy, children }: SectionProps) {
  const headingId = React.useId();
  return (
    <section
      id={id}
      className={cn('lx-section', className)}
      aria-labelledby={labelledBy ?? (title ? headingId : undefined)}
    >
      {title ? (
        <h2 id={headingId} className="lx-section__title">
          {title}
        </h2>
      ) : null}
      {children}
    </section>
  );
}
