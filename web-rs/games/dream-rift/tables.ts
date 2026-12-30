/**
 * What Dream Rift in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The menus' backdrop is the React component's own markup.
 */
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { BULLET_RING_DASH } from "@features/dream-rift/engine/assist-profile";
import { CHAR_STATS, DIFFICULTY } from "@features/dream-rift/engine/constants";
import { POOLS } from "@features/dream-rift/engine/data/comments";
import { STORY } from "@features/dream-rift/engine/data/script";
import { STAGES } from "@features/dream-rift/engine/data/stages";
import {
  DIRECTIONAL,
  SHAPE_RADIUS,
} from "@features/dream-rift/engine/render/bullets";
import {
  BULLET_COLORS,
  STAGE_THEMES,
} from "@features/dream-rift/engine/render/palette";
import { COLOR_HEX } from "@features/dream-rift/engine/render/renderer";
import {
  BOSS_THEMES,
  CHARACTERS,
} from "@features/dream-rift/engine/render/sprites";
import { SCALES, TRACKS } from "@features/dream-rift/engine/sound/music";
import { MenuBackdrop } from "@features/dream-rift/ui/MenuBackdrop";

export default {
  game: {
    difficulty: DIFFICULTY,
    stats: CHAR_STATS,
    chars: Object.values(CHARACTERS),
    stages: STAGES,
    story: STORY,
    comments: POOLS,
    themes: STAGE_THEMES,
    shapes: Object.fromEntries(
      Object.entries(SHAPE_RADIUS).map(([shape, radius]) => [
        shape,
        { radius, directional: DIRECTIONAL[shape as keyof typeof DIRECTIONAL] },
      ]),
    ),
  },
  art: {
    bosses: BOSS_THEMES,
    bulletColors: BULLET_COLORS,
    shotColors: COLOR_HEX,
    ringDash: BULLET_RING_DASH,
    scales: SCALES,
    tracks: TRACKS,
    backdrop: renderToStaticMarkup(createElement(MenuBackdrop, {})),
  },
};
