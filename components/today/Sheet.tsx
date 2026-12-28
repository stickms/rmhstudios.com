import { cn } from '@/lib/utils';
import { placeNumerals, SHEET, SHEET_OUTLINE, type SheetFace } from './sheet-face';

/**
 * One sheet of the pad, drawn as SVG so it is there in the server's markup, in the theme's own colours. `unprinted` is
 * a day that has not opened yet: its numerals are outlines until midnight UTC fills them in.
 */
export function Sheet({
  face,
  rtl,
  unprinted = false,
  className,
}: {
  face: SheetFace;
  rtl: boolean;
  unprinted?: boolean;
  className?: string;
}) {
  const x = rtl ? SHEET.w - SHEET.inset : SHEET.inset;
  const numerals = placeNumerals(face.day, rtl);
  return (
    <svg
      className={cn('td-sheet', className)}
      viewBox={`0 0 ${SHEET.w} ${SHEET.h}`}
      data-sunday={face.sunday || undefined}
      data-unprinted={unprinted || undefined}
      aria-hidden="true"
      focusable="false"
    >
      <path className="td-sheet__paper" d={SHEET_OUTLINE} />
      <text className="td-sheet__label" x={x} y={SHEET.month} fontSize={SHEET.label}>
        {face.month}
      </text>
      {numerals ? (
        numerals.map((n, i) => (
          <path
            key={i}
            className="td-sheet__day"
            d={n.d}
            transform={`translate(${n.x} ${SHEET.base}) scale(${SHEET.size / 1000})`}
          />
        ))
      ) : (
        <text className="td-sheet__day" x={x} y={SHEET.base} fontSize={SHEET.size} fontWeight={700}>
          {face.day}
        </text>
      )}
      <text className="td-sheet__label" x={x} y={SHEET.weekday} fontSize={SHEET.label}>
        {face.weekday}
      </text>
    </svg>
  );
}
