/**
 * Items along the axis instead of down the page: one item per column, a 1px rule between, every column the same
 * inline size (`--rc-col`, or `size="read"` for a reading column, `"narrow"` for short items). This is how a list
 * fits the panel height.
 */
import type { CSSProperties, ReactNode } from 'react';

export interface ColumnsProps {
  as?: 'div' | 'ul' | 'ol' | 'dl';
  className?: string;
  label?: string;
  children?: ReactNode;
}

export function Columns({ as: As = 'div', className = '', label, children }: ColumnsProps) {
  return (
    <As className={`rc-cols ${className}`.trim()} aria-label={label}>
      {children}
    </As>
  );
}

export interface ColumnProps {
  as?: 'div' | 'li' | 'article';
  size?: 'col' | 'read' | 'narrow';
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
}

export function Column({ as: As = 'div', size = 'col', className = '', style, children }: ColumnProps) {
  return (
    <As className={`rc-col rc-col--${size} ${className}`.trim()} style={style}>
      {children}
    </As>
  );
}
