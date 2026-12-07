/**
 * Rebar & Rutabaga: the eleven producers as data (what is true; the words are in `components/rebar-rutabaga/KitchenPage.tsx`
 * as literal `t()` calls so the extractor sees them).
 *
 * `km` is the distance in the kitchen's table, by road from Verkstadsgatan. `bearing` is the compass bearing from
 * Verkstadsgatan to the named place (computed once from its coordinates, degrees clockwise from north); where the copy
 * names a region the bearing is to the centre of it, and where it names no place at all (the brewery, the roaster, the
 * auction) the bearing is a free choice inside the city and is drawn in the centre cluster anyway.
 */
export interface Producer {
  id: 'birch' | 'oyster' | 'swede' | 'cod' | 'marrow' | 'lingon' | 'reindeer' | 'cloud' | 'rye' | 'beer' | 'coffee';
  km: number;
  since: number;
  bearing: number;
}

export const PRODUCERS: readonly Producer[] = [
  { id: 'birch', km: 45, since: 2021, bearing: 53 },
  { id: 'oyster', km: 150, since: 2021, bearing: 341 },
  { id: 'swede', km: 75, since: 2019, bearing: 166 },
  { id: 'cod', km: 2, since: 2021, bearing: 270 },
  { id: 'marrow', km: 90, since: 2022, bearing: 155 },
  { id: 'lingon', km: 160, since: 2021, bearing: 9 },
  { id: 'reindeer', km: 1100, since: 2022, bearing: 13 },
  { id: 'cloud', km: 1000, since: 2021, bearing: 20 },
  { id: 'rye', km: 110, since: 2021, bearing: 47 },
  { id: 'beer', km: 30, since: 2021, bearing: 100 },
  { id: 'coffee', km: 4, since: 2021, bearing: 250 },
];

/** Where a producer's dot sits on the map: SVG units from Verkstadsgatan, y down. */
export function producerPoint(p: Pick<Producer, 'km' | 'bearing'>, kmMax: number, units: number): { x: number; y: number } {
  const r = (p.km / kmMax) * units;
  const a = (p.bearing * Math.PI) / 180;
  // rounded so server and browser print the same digits
  return { x: Math.round(r * Math.sin(a) * 100) / 100, y: Math.round(-r * Math.cos(a) * 100) / 100 };
}

/**
 * Angles for the numbered labels of the crowded inner producers: keeps each label at least `gap` degrees from its
 * neighbours, in bearing order, so the leader lines never cross. Returns degrees clockwise from north by producer id.
 */
export function fanAngles(items: readonly Pick<Producer, 'id' | 'bearing'>[], gap = 30): Record<string, number> {
  const sorted = [...items].sort((a, b) => a.bearing - b.bearing);
  const n = sorted.length;
  const ang = sorted.map((p) => p.bearing);
  for (let pass = 0; pass < 60; pass++) {
    let moved = false;
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      let d = ang[j]! - ang[i]!;
      if (j === 0) d += 360;
      if (d < gap) {
        const push = (gap - d) / 2;
        ang[i] = ang[i]! - push;
        ang[j] = ang[j]! + push;
        moved = true;
      }
    }
    if (!moved) break;
  }
  const out: Record<string, number> = {};
  sorted.forEach((p, i) => (out[p.id] = (ang[i]! + 360) % 360));
  return out;
}
