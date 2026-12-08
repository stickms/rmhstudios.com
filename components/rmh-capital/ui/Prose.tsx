/**
 * Running text at a reading measure (`--rc-read`). Links inside are underlined. With `paras` and `split`, each
 * paragraph gets its own reading column along the axis, which is how long text fits the panel height.
 */
import type { ReactNode } from 'react';

export interface ProseProps {
  paras?: string[];
  split?: boolean;
  size?: 'read' | 'col';
  className?: string;
  children?: ReactNode;
}

export function Prose({ paras, split = false, size = 'read', className = '', children }: ProseProps) {
  if (paras && split)
    return (
      <div className={`rc-prose-split ${className}`.trim()}>
        {paras.map((p, i) => (
          <div className={`rc-prose rc-prose--${size}`} key={i}>
            <p>{p}</p>
          </div>
        ))}
      </div>
    );
  return (
    <div className={`rc-prose rc-prose--${size} ${className}`.trim()}>
      {paras?.map((p, i) => <p key={i}>{p}</p>)}
      {children}
    </div>
  );
}
