/**
 * Rebar & Rutabaga: the ground-floor plan as geometry, in metres (x to the right, y down, the hall's north-west
 * corner at the origin). The foundry hall is 31 x 14 m as the copy says; the weighbridge lobby and the pattern shop are
 * drawn to suit (the sheet's title block says so). Six steel tables seat twenty-two, the pattern shop one table for ten,
 * twenty-four bulbs hang in a grid, the bath runs along the north wall.
 *
 * Nothing here is a picture: `components/rebar-rutabaga/RoomsPage.tsx` draws it as SVG and zooms it room by room.
 */
export type RoomId = 'weighbridge' | 'hall' | 'bath' | 'patterns';

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const ROOMS: Readonly<Record<RoomId, Rect>> = {
  weighbridge: { x: -8, y: 3.5, w: 8, h: 7 },
  hall: { x: 0, y: 0, w: 31, h: 14 },
  bath: { x: 6, y: 0, w: 9.6, h: 2.4 },
  patterns: { x: 31, y: 2, w: 8.4, h: 10 },
};

export const ROOM_ORDER: readonly RoomId[] = ['weighbridge', 'hall', 'bath', 'patterns'];

/** The sheet: what the whole drawing frames, in metres. */
export const SHEET: Rect = { x: -9, y: -3, w: 50.4, h: 20 };

/** The twenty-tonne platform scale in the lobby, the pass beside the bath, the pattern-shop table. */
export const PLATFORM: Rect = { x: -7, y: 5, w: 3, h: 4.8 };
export const PASS: Rect = { x: 17, y: 0.2, w: 4.8, h: 1 };
export const SHOP_TABLE: Rect = { x: 31 + 1.5, y: 6.5, w: 5.4, h: 1 };

/** Six tables in two rows of three, with the seats at each (4 + 4 + 3 + 4 + 4 + 3 = 22). */
export const TABLES: readonly (Rect & { seats: number })[] = [
  { x: 6, y: 4.5, w: 3, h: 1, seats: 4 },
  { x: 14, y: 4.5, w: 3, h: 1, seats: 4 },
  { x: 22, y: 4.5, w: 3, h: 1, seats: 3 },
  { x: 6, y: 9, w: 3, h: 1, seats: 4 },
  { x: 14, y: 9, w: 3, h: 1, seats: 4 },
  { x: 22, y: 9, w: 3, h: 1, seats: 3 },
];

/** Chair centres for the six tables: two a side, then the odd seat on the north side of the three-seaters. */
export function hallChairs(): { x: number; y: number }[] {
  const out: { x: number; y: number }[] = [];
  for (const t of TABLES) {
    const cx = t.x + t.w / 2;
    const north = [cx - 0.75, cx + 0.75];
    const south = [cx - 0.75, cx + 0.75];
    const n = t.seats;
    north.forEach((x) => out.push({ x, y: t.y - 0.55 }));
    south.slice(0, n - 2).forEach((x) => out.push({ x, y: t.y + t.h + 0.55 }));
  }
  return out;
}

/** Ten chairs round the pattern-shop table: five a side. */
export function shopChairs(): { x: number; y: number }[] {
  const out: { x: number; y: number }[] = [];
  for (let i = 0; i < 5; i++) {
    const x = SHOP_TABLE.x + 0.55 + i * 1.07;
    out.push({ x, y: SHOP_TABLE.y - 0.55 }, { x, y: SHOP_TABLE.y + SHOP_TABLE.h + 0.55 });
  }
  return out;
}

/** Twenty-four bulbs: six along, four across. */
export function bulbs(): { x: number; y: number }[] {
  const out: { x: number; y: number }[] = [];
  for (let r = 0; r < 4; r++) for (let c = 0; c < 6; c++) out.push({ x: 3.5 + c * 4.8, y: 2.6 + r * 3.0 });
  return out;
}

/** The view that frames `room` with `pad` metres round it, at the sheet's aspect ratio, centred. */
export function viewFor(room: RoomId | null, pad = 2.2): Rect {
  if (!room) return SHEET;
  const r = ROOMS[room];
  const aspect = SHEET.w / SHEET.h;
  let w = r.w + pad * 2;
  let h = r.h + pad * 2;
  if (w / h < aspect) w = h * aspect;
  else h = w / aspect;
  return { x: r.x + r.w / 2 - w / 2, y: r.y + r.h / 2 - h / 2, w, h };
}

/** Metres per screen pixel for a view drawn `px` pixels wide. */
export const metresPerPx = (view: Rect, px: number): number => view.w / Math.max(1, px);
