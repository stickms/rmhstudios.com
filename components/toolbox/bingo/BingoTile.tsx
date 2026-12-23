import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { Plus } from 'lucide-react';
import type { BingoCard, BingoFace } from '@/lib/toolbox/bingo';
import { BingoCardView } from './BingoCardView';
import './bingo-sets.css';

/** A set too short for a card yet: the grid it will fill. */
const EMPTY: BingoCard = { rows: 5, cols: 5, cells: Array.from({ length: 25 }, () => ({ type: 'blank' as const })) };

/** The first card of a set, cropped to a square: what the set looks like, not something to read. */
export function BingoThumb({ face, blank = false }: { face: BingoFace; blank?: boolean }) {
  return (
    <span aria-hidden className="bingo-thumb" data-wide={face.card?.cols === 9 || undefined}>
      {blank ? (
        <span className="bingo-thumb__plus">
          <Plus />
        </span>
      ) : (
        <span className="bingo-thumb__card">
          <BingoCardView card={face.card ?? EMPTY} index={0} setup={{ ...face, title: '' }} />
        </span>
      )}
    </span>
  );
}

/** One set in the library: the whole tile opens it, and its menu sits beside its name. */
export function BingoTile({
  id,
  order,
  name,
  face,
  meta,
  menu,
}: {
  id: string;
  /** Its place in the grid, which is the order the tiles are dealt in. */
  order: number;
  name: string;
  face: BingoFace;
  meta: ReactNode;
  menu: ReactNode;
}) {
  return (
    <li className="bingo-tile" style={{ '--deal': order } as CSSProperties}>
      <BingoThumb face={face} />
      <div className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <Link to="/tools/bingo/$id" params={{ id }} search={{}} className="bingo-tile__link">
            <bdi className="block truncate">{name}</bdi>
          </Link>
          <p className="t-meta flex min-w-0 items-center gap-1.5">{meta}</p>
        </div>
        {menu}
      </div>
    </li>
  );
}
