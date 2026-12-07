import { GRID_COLS, GRID_ROWS, TILE_POS } from '@/lib/elections/tilegrid';
import type { TileGauge, Tone } from '@/lib/elections/map-model';

/** Alphabetical rank of each postal code: on phones the geography gives way to a 44px alphabetical board (map.css). */
const ALPHA = new Map(Object.keys(TILE_POS).sort().map((postal, i) => [postal, i] as const));

export interface TileCell {
  tone: Tone;
  caption: string;
  flipped?: boolean;
  /** The margin gauge: the lead in points and the vote still out. */
  gauge?: TileGauge | null;
  /** Accessible description, e.g. "Pennsylvania: Senate, Democrat called, +3.1". */
  label: string;
}

/**
 * The cartogram. Equal squares, one `<button>` each; the grid is a real CSS grid
 * so it reflows with the viewport. Every tile carries a margin gauge, so two
 * states that are both "Lean D" still differ by lead and by vote still out.
 */
export function TileGrid({
  cells,
  selected,
  onSelect,
  ariaLabel,
}: {
  cells: Map<string, TileCell>;
  selected: string | null;
  onSelect: (postal: string) => void;
  ariaLabel: string;
}) {
  return (
    <div
      className="el-grid el-box"
      role="group"
      aria-label={ariaLabel}
      style={{
        ['--cols' as string]: GRID_COLS,
        ['--rows' as string]: GRID_ROWS,
      }}
    >
      {Object.entries(TILE_POS).map(([postal, [row, col]]) => {
        const cell = cells.get(postal);
        const tone = cell?.tone ?? 'none';
        return (
          <button
            key={postal}
            type="button"
            className={`el-tile el-tile--${tone}`}
            style={{
              gridRow: row + 1,
              gridColumn: col + 1,
              ['--ord' as string]: ALPHA.get(postal),
            }}
            aria-pressed={selected === postal}
            aria-label={cell?.label ?? postal}
            onClick={() => onSelect(postal)}
          >
            <span className="el-tile__code">{postal}</span>
            {cell?.caption ? <span className="el-tile__cap">{cell.caption}</span> : null}
            {cell?.gauge ? <Gauge g={cell.gauge} /> : null}
            {cell?.flipped ? <span className="el-tile__flip">FLIP</span> : null}
          </button>
        );
      })}
    </div>
  );
}

/** A 4px column whose height is the lead (0 to 20 points) in the party's pattern, and up to five dots of vote still out. */
function Gauge({ g }: { g: TileGauge }) {
  return (
    <span className="mp-gauge" aria-hidden>
      {g.kind === 'lead' ? (
        <i data-p={g.party} style={{ ['--h' as string]: Math.min(g.pts, 20) / 20 }} />
      ) : (
        <span className="mp-stack">
          <i data-p="D" style={{ flexGrow: g.d }} />
          <i data-p="I" style={{ flexGrow: g.o }} />
          <i data-p="R" style={{ flexGrow: g.r }} />
          <i data-p="N" style={{ flexGrow: Math.max(0, g.total - g.d - g.r - g.o) }} />
        </span>
      )}
      {g.pending ? (
        <span className="mp-dots">
          {Array.from({ length: g.pending }, (_, k) => (
            <b key={k} />
          ))}
        </span>
      ) : null}
    </span>
  );
}

export const GRID_DIMENSIONS = {
  cols: GRID_COLS,
  rows: GRID_ROWS,
};
