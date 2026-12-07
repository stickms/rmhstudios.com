/**
 * RMHHomes: the frame of a tool page (compare, rent split): the page's ground, a sheet number and kicker, one heading
 * and a line under it. The page's own sheet (`pages/<name>.css`) gives `.hm-p-<name>` its palette and face.
 */
import type { ReactNode } from 'react';

export function PageFrame({
  page,
  kicker,
  title,
  lede,
  children,
}: {
  page: 'compare' | 'split';
  kicker: string;
  title: string;
  lede?: string;
  children: ReactNode;
}) {
  return (
    <div className={`hm-page hm-p-${page} pf`}>
      <div className="pf-in">
        <p className="pf-kicker">{kicker}</p>
        <h1 className="pf-title">{title}</h1>
        {lede && <p className="pf-lede">{lede}</p>}
        {children}
      </div>
    </div>
  );
}
