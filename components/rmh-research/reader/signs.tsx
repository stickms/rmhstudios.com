/**
 * The reader's desk signs, drawn in the notation's hand (icons.tsx, "the notation's signs"): an 18-unit grid, square
 * ends, the content stroke at 1.5 and the judgement bar at 2.5. Each sits beside its word on the desk and is
 * `aria-hidden`; the word names the control. Ours (components/rmh-research/CREDITS.md).
 */
import type { ReactNode, SVGProps } from 'react';

type Props = Omit<SVGProps<SVGSVGElement>, 'width' | 'height'>;

function Sign({ children, ...rest }: Props & { children: ReactNode }) {
  return (
    <svg
      width={18}
      height={18}
      viewBox="0 0 18 18"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="square"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

/** Contents: a trunk with three branches, the outline as a tree. Mirrors in Arabic. */
export const ContentsSign = ({ className, ...p }: Props) => (
  <Sign {...p} className={className ? `rr-ico-flip ${className}` : 'rr-ico-flip'}>
    <path d="M4 3v12" strokeWidth={2.5} />
    <path d="M4 4.5h10M4 9h7M8 9v4.5h6" />
  </Sign>
);

/** Zoom out: one stroke. */
export const LessSign = (p: Props) => (
  <Sign {...p}>
    <path d="M4 9h10" />
  </Sign>
);

/** Zoom in: the stroke crossed. */
export const MoreSign = (p: Props) => (
  <Sign {...p}>
    <path d="M4 9h10M9 4v10" />
  </Sign>
);

/** Find: a lens on its handle. */
export const FindSign = ({ className, ...p }: Props) => (
  <Sign {...p} className={className ? `rr-ico-flip ${className}` : 'rr-ico-flip'}>
    <circle cx="7.5" cy="7.5" r="4.25" />
    <path d="M10.75 10.75 15 15" />
  </Sign>
);

/** Dim the pages: a sheet, half of it inked. */
export const DimSign = (p: Props) => (
  <Sign {...p}>
    <path d="M4 3h10v12H4z" />
    <path d="M9 3h5v12H9z" fill="currentColor" stroke="none" />
  </Sign>
);

/** Download: a stroke down onto the bar it lands on. */
export const DownloadSign = (p: Props) => (
  <Sign {...p}>
    <path d="M9 3v8M5.5 7.5 9 11l3.5-3.5" />
    <path d="M3.5 15h11" strokeWidth={2.5} />
  </Sign>
);

/** The paper: a sheet with the judgement bar down its inner edge. */
export const PaperSign = (p: Props) => (
  <Sign {...p}>
    <path d="M4 3h10v12H4z" />
    <path d="M6.5 6v6" strokeWidth={2.5} />
    <path d="M6.5 9h5" />
  </Sign>
);

/** Close: two strokes crossed. */
export const CloseSign = (p: Props) => (
  <Sign {...p}>
    <path d="M4.5 4.5l9 9M13.5 4.5l-9 9" />
  </Sign>
);
