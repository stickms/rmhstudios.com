/**
 * The microsite's own glyphs: 24-unit outlines on a 1.6 stroke, drawn for this site (it carries no icon library, so
 * it reads as one instrument). Decorative by default (`aria-hidden`); the control around an icon names it.
 */
import type { SVGProps } from 'react';

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 18, children, ...rest }: IconProps & { children: React.ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

export const SearchIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="10.5" cy="10.5" r="6.5" />
    <path d="m15.5 15.5 5 5" />
  </Svg>
);
export const ArrowIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 12h15M13.5 6.5 19 12l-5.5 5.5" />
  </Svg>
);
export const ArrowUpRightIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M7 17 17 7M8.5 7H17v8.5" />
  </Svg>
);
export const CloseIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6 6l12 12M18 6 6 18" />
  </Svg>
);
export const MenuIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 7h16M4 12h16M4 17h10" />
  </Svg>
);
export const LockIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
    <path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5" />
  </Svg>
);
/** Open access: an open padlock. */
export const UnlockIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
    <path d="M8.5 10.5V8a3.5 3.5 0 0 1 6.8-1.2" />
  </Svg>
);
export const PdfIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
    <path d="M14 3v5h5M9 13h6M9 17h4" />
  </Svg>
);
export const QuoteIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M9.5 7H6a1 1 0 0 0-1 1v4h4.5V7zM9.5 12c0 3-1.5 4.5-4 5M19 7h-3.5a1 1 0 0 0-1 1v4H19V7zM19 12c0 3-1.5 4.5-4 5" />
  </Svg>
);
export const BookmarkIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6.5 3.5h11v17L12 16.5l-5.5 4z" />
  </Svg>
);
/** The co-scientist: a four-point spark. */
export const SparkIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 3c.6 4.6 2.4 6.4 7 7-4.6.6-6.4 2.4-7 7-.6-4.6-2.4-6.4-7-7 4.6-.6 6.4-2.4 7-7zM19 16c.3 1.6.9 2.2 2.5 2.5-1.6.3-2.2.9-2.5 2.5-.3-1.6-.9-2.2-2.5-2.5 1.6-.3 2.2-.9 2.5-2.5z" />
  </Svg>
);
export const PersonIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="12" cy="8" r="3.8" />
    <path d="M4.5 20.5c1.2-3.8 4-5.6 7.5-5.6s6.3 1.8 7.5 5.6" />
  </Svg>
);
export const CheckIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="m5 12.5 4.5 4.5L19 7.5" />
  </Svg>
);
export const CopyIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="8.5" y="8.5" width="11.5" height="11.5" rx="2" />
    <path d="M15.5 8.5V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7.5a2 2 0 0 0 2 2h2.5" />
  </Svg>
);
export const ChevronIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="m9 5.5 6.5 6.5L9 18.5" />
  </Svg>
);
export const FilterIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 6h16M7 12h10M10 18h4" />
  </Svg>
);
export const AlertIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 3.5 21.5 20h-19z" />
    <path d="M12 10v4.5M12 17.4v.1" />
  </Svg>
);
export const ExternalIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M14 4h6v6M20 4l-8.5 8.5M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10" />
  </Svg>
);
export const BranchIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="6" cy="6" r="2.2" />
    <circle cx="6" cy="18" r="2.2" />
    <circle cx="18" cy="9" r="2.2" />
    <path d="M6 8.2v7.6M6 13c0-2.5 2-4 9.8-4" />
  </Svg>
);

// ── the reader ───────────────────────────────────────────────────────────
export const ZoomInIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="10.5" cy="10.5" r="6.5" />
    <path d="m15.5 15.5 5 5M8 10.5h5M10.5 8v5" />
  </Svg>
);
export const ZoomOutIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="10.5" cy="10.5" r="6.5" />
    <path d="m15.5 15.5 5 5M8 10.5h5" />
  </Svg>
);
export const DownloadIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 4v11M7 10.5l5 5 5-5M5 20h14" />
  </Svg>
);
/** Contents: a list with its numbers. */
export const ContentsIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M9 6.5h11M9 12h11M9 17.5h11M4.5 6.5h.1M4.5 12h.1M4.5 17.5h.1" />
  </Svg>
);
/** Dim the pages: a half-filled sheet. */
export const DimIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="5" y="3.5" width="14" height="17" rx="1.5" />
    <path d="M12 3.5v17" />
    <path d="M12 6.5h5M12 9.5h5M12 12.5h5M12 15.5h5M12 18.5h5" strokeWidth="1.2" />
  </Svg>
);
/** The paper card beside the pages: a sheet with a folded corner and a line of text. */
export const SheetIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5 4.5A1.5 1.5 0 0 1 6.5 3h11A1.5 1.5 0 0 1 19 4.5v15a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19.5z" />
    <path d="M8.5 8h7M8.5 11.5h7M8.5 15h4" />
  </Svg>
);
export const UploadIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 16V5M7 9.5l5-5 5 5M5 20h14" />
  </Svg>
);
export const TrashIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4.5 7h15M10 7V4.5h4V7M6.5 7l1 13h9l1-13M10.5 11v5.5M13.5 11v5.5" />
  </Svg>
);
export const TagIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M3.5 12.2V4.5a1 1 0 0 1 1-1h7.7l8.3 8.3a1 1 0 0 1 0 1.4l-7.3 7.3a1 1 0 0 1-1.4 0z" />
    <circle cx="8" cy="8" r="1.4" />
  </Svg>
);

// ── the notation's signs (Concept-script, 2026-12) ───────────────────────
//
// Drawn by us on an 18-unit grid with square ends, in the weights of the small ⊢ in notation.css: the content stroke
// at 1.5 and the judgement bar at 2.5, so a sign beside 15 to 17px Literata reads as part of the notation. The
// signs ≠ and ∴ are drawn, never typed, so a missing glyph can never break them. Decorative here (`aria-hidden`):
// the control or the <Differs>/<Therefore> wrapper in notation.tsx gives each its words.
//
// Phase B retires, with the pages that still use them: MenuIcon (the phone menu becomes the word "Index"),
// SparkIcon, BookmarkIcon (Keep is ∈), QuoteIcon (Cite), LockIcon and UnlockIcon (a lock is said in words, open
// access is a filled square and words), BranchIcon, FilterIcon and AlertIcon (an error is a tick and a sentence),
// SearchIcon, ArrowIcon and ChevronIcon (the composer and the drawn caret), PersonIcon. CopyIcon and ExternalIcon
// are redrawn on this grid when the paper page is rebuilt.

const NT_STROKE = 1.5;
const NT_BAR = 2.5;

type SignProps = Omit<SVGProps<SVGSVGElement>, 'width' | 'height'> & { size?: number | string };

function Sign({ size = 18, box = 18, children, ...rest }: SignProps & { box?: number; children: React.ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${box} ${box}`}
      fill="none"
      stroke="currentColor"
      strokeWidth={NT_STROKE}
      strokeLinecap="square"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

/** Read: ↦, the judgement bar and a stroke that goes into the text. It points, so it mirrors in Arabic. */
export const ReadIcon = ({ className, ...p }: SignProps) => (
  <Sign {...p} className={className ? `rr-ico-flip ${className}` : 'rr-ico-flip'}>
    <path d="M3 5v8" strokeWidth={NT_BAR} />
    <path d="M3 9h11M10.5 5.5 14 9l-3.5 3.5" />
  </Sign>
);
/** Cite: two short strokes, a closing quotation drawn in the notation's weight. */
export const CiteIcon = (p: SignProps) => (
  <Sign {...p}>
    <path d="M5 5v4l-1.5 4M11 5v4l-1.5 4" />
  </Sign>
);
/** Keep: ∈, put this object in your library. */
export const KeepIcon = (p: SignProps) => (
  <Sign {...p}>
    <path d="M14 4.5H8.5a4.5 4.5 0 0 0 0 9H14M5 9h8" />
  </Sign>
);
/** Differs: ≠, two counts that should agree and do not. Drawn on a 20-unit grid to sit beside 24px values. */
export const DiffersIcon = ({ size = 20, ...p }: SignProps) => (
  <Sign {...p} size={size} box={20}>
    <path d="M4 8h12M4 12h12M13 4 7 16" />
  </Sign>
);
/** Therefore: ∴, three points; RMH worked this out. */
export const ThereforeIcon = ({ size = 18, ...p }: SignProps) => (
  <Sign {...p} size={size} stroke="none" fill="currentColor">
    <circle cx="9" cy="4.5" r="1.7" />
    <circle cx="4.25" cy="13" r="1.7" />
    <circle cx="13.75" cy="13" r="1.7" />
  </Sign>
);
