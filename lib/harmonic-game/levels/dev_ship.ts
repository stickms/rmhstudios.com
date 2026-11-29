/**
 * dev_ship — the ship-kit showcase (plan H4.0): a corridor loop through every piece of the kit,
 * the south and lower-east/west sides in 1971, the north and upper sides in 2030, hatches in
 * both eras at the two seams.
 *
 *             stair + porthole cap (z 0 -> 112)
 *                         ^ y 544..
 *   NW J ===== n4 == hatch2 == n2 == [layered wall] == n1 ===== NE J      (2030, y 512)
 *    ||  west: w1 (2030) / hatch (both) / w2 (1971)           east: e1 (1971) / hatch (both) / e3 (2030)
 *   SW J == c1 == hatch1 == c2 == c3 == c4 ===================== SE J      (1971, y 0)
 *    stub + end bulkhead    cabin  workshop  engine bay            mess (east of e1)
 *
 * Start: south corridor, facing east. The wall button on the north side flips the player's layer;
 * the layered wall is solid in 2030 and open in 1971. Doors `hatch1` / `hatch2` are func_doors.
 * Source units (inches), Z up. Pure data: no DOM.
 */
import { v3, type EntitySource, type LevelSource } from '../compiler';
import { box } from '../compiler';
import {
  bulkhead,
  cabin,
  companionway,
  corridor,
  engineRoomBay,
  hatchway,
  join,
  junction,
  layeredWall,
  messHall,
  place,
  porthole,
  SHIP,
  rail,
  visOf,
  workshop,
  type Fragment,
} from './kit';

export const DEV_SHIP = {
  start: v3(96, 0, 1),
  /** Corridor centre lines of the ring. */
  southY: 0,
  northY: 512,
  westX: 32,
  eastX: 736,
  /** Where the layered wall stands (its x 0..16 span runs west from here). */
  layeredWallX: 512,
  /** A point beyond the layered wall, on the north side. */
  beyondWall: v3(440, 512, 1),
  /** Top of the stair. */
  landing: v3(32, 784, SHIP.deckRise),
};

function frag(only?: '1971' | '2030'): Fragment {
  /** The era a piece has in the showcase, or `only` everywhere (the single-era twins). */
  const E = <T extends '1971' | '2030' | 'both'>(def: T): T | '1971' | '2030' => only ?? def;
  const parts: Fragment[] = [];
  // ── junctions (corners) ──
  parts.push(
    place(junction({ open: ['east', 'north', 'west'], era: E('1971'), name: 'j_sw' }), v3(0, 0, 0)),
    place(junction({ open: ['west', 'north'], era: E('1971'), name: 'j_se' }), v3(704, 0, 0)),
    place(
      junction({ open: ['east', 'south', 'north'], era: E('2030'), name: 'j_nw' }),
      v3(0, 512, 0),
    ),
    place(junction({ open: ['west', 'south'], era: E('2030'), name: 'j_ne' }), v3(704, 512, 0)),
  );
  // ── SOUTH side, 1971, heading east from x = 64 ──
  parts.push(
    place(
      corridor({ length: 128, era: E('1971'), name: 'c1', doors: [{ at: 64, side: 'right' }] }),
      v3(64, 0, 0),
    ),
    place(hatchway({ door: 'func_door', name: 'hatch1', era: E('1971') }), v3(192, 0, 0)),
    place(
      corridor({ length: 192, era: E('1971'), name: 'c2', doors: [{ at: 96, side: 'right' }] }),
      v3(208, 0, 0),
    ),
    place(
      corridor({ length: 192, era: E('1971'), name: 'c3', doors: [{ at: 96, side: 'right' }] }),
      v3(400, 0, 0),
    ),
    place(corridor({ length: 112, era: E('1971'), name: 'c4' }), v3(592, 0, 0)),
  );
  // rooms south of the corridor (outer face y = -48); local +x points to -y (yaw 270)
  parts.push(
    place(
      cabin({ w: 128, d: 96, bunks: 2, porthole: 'sea', era: E('1971'), name: 'cabin' }),
      v3(128, -48, 0),
      270,
    ),
    place(workshop({ w: 160, d: 160, era: E('1971'), name: 'workshop' }), v3(304, -48, 0), 270),
    place(engineRoomBay({ w: 160, d: 128, era: E('1971'), name: 'engine' }), v3(496, -48, 0), 270),
  );
  // west stub: corridor, a rail along its wall, end bulkhead
  parts.push(
    place(corridor({ length: 64, era: E('1971'), name: 'stub' }), v3(0, 0, 0), 180),
    place(rail({ length: 32 }), v3(-16, 24, 0), 180),
    place(bulkhead({ era: E('1971'), name: 'stub_end' }), v3(-64, 0, 0), 180),
  );
  // ── EAST side: 1971 below, a both-era hatch, 2030 above (yaw 90: local +x = +y) ──
  parts.push(
    place(
      corridor({ length: 240, era: E('1971'), name: 'e1', doors: [{ at: 112, side: 'right' }] }),
      v3(736, 32, 0),
      90,
    ),
    place(hatchway({ door: 'open', era: E('both'), name: 'hatch_e' }), v3(736, 272, 0), 90),
    place(corridor({ length: 192, era: E('2030'), name: 'e3' }), v3(736, 288, 0), 90),
    place(messHall({ w: 192, d: 192, era: E('1971'), name: 'mess' }), v3(784, 144, 0), 0),
  );
  // ── NORTH side, 2030, heading west from x = 704 (yaw 180: local +x = -x) ──
  parts.push(
    place(corridor({ length: 192, era: E('2030'), name: 'n1' }), v3(704, 512, 0), 180),
    place(
      layeredWall({ past: 'open', present: 'solid', tunable: true, name: 'lwall' }),
      v3(512, 512, 0),
      180,
    ),
    place(corridor({ length: 192, era: E('2030'), name: 'n2' }), v3(496, 512, 0), 180),
    place(hatchway({ door: 'func_door', name: 'hatch2', era: E('2030') }), v3(304, 512, 0), 180),
    place(corridor({ length: 128, era: E('2030'), name: 'n3' }), v3(288, 512, 0), 180),
    place(corridor({ length: 96, era: E('2030'), name: 'n4' }), v3(160, 512, 0), 180),
  );
  // ── WEST side: 2030 above, a both-era hatch, 1971 below (yaw 270: local +x = -y) ──
  parts.push(
    place(corridor({ length: 192, era: E('2030'), name: 'w1' }), v3(32, 480, 0), 270),
    place(hatchway({ door: 'open', era: E('both'), name: 'hatch_w' }), v3(32, 288, 0), 270),
    place(corridor({ length: 240, era: E('1971'), name: 'w2' }), v3(32, 272, 0), 270),
  );
  // ── stair up from the NW junction, a landing corridor and a porthole cap ──
  parts.push(
    place(companionway({ era: E('2030'), name: 'stair' }), v3(32, 544, 0), 90),
    place(
      corridor({ length: 96, era: E('2030'), name: 'landing' }),
      v3(32, 784, SHIP.deckRise),
      90,
    ),
    place(porthole({ view: 'ice', era: E('2030'), name: 'cap' }), v3(32, 896, SHIP.deckRise), 270),
  );
  return join(...parts);
}

function entities(): EntitySource[] {
  return [
    { classname: 'info_player_start', origin: DEV_SHIP.start, angles: v3(0, 0, 0) },
    {
      // A wall button on the north corridor's south wall: flips the player's layer.
      classname: 'func_button',
      keys: {
        targetname: 'phase_button',
        movedir: '0 270 0',
        speed: '40',
        wait: '1',
        spawnflags: '1024',
      },
      brushes: [box(v3(580, 480, 40), v3(596, 486, 56), 'harmonic/hazard_stripe')],
      outputs: ['OnPressed harmonic_phase,Toggle,,0,-1'],
    },
  ];
}

/** The showcase loop; `only` rebuilds it with every piece in one era (levels `dev_ship_1971` / `dev_ship_2030`). */
export function devShipSource(only?: '1971' | '2030'): LevelSource {
  const f = frag(only);
  return {
    id: only ? `dev_ship_${only}` : 'dev_ship',
    title: only ? `Dev ship ${only}` : 'Dev ship',
    startLayer: 'present',
    exposure: 'shelter',
    ambientLight: { color: [150, 160, 176], intensity: 0.22 },
    vis: visOf(f, { hops: 3 }),
    world: f.brushes,
    entities: [...f.entities, ...entities()],
  };
}
