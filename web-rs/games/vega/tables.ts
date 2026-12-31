/**
 * What Vega in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The wave multipliers are written out so that both engines use the same numbers: `Math.pow` of the
 * two need not agree in the last bit.
 */
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ArrowLeft,
  BookOpen,
  FastForward,
  Pause,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { ACHIEVEMENTS } from "@/lib/achievements/catalog";
import {
  P,
  P_SAFE,
  SPECIMEN_LOOK,
  SPECIMEN_LOOK_SAFE,
} from "@features/vega/engine/art";
import { SPECIMEN_GLYPH } from "@features/vega/engine/assist-profile";
import {
  BOSS_CYCLE,
  BOSS_EVERY,
  ECONOMY,
  ENEMIES,
  INTRODUCED_AT,
  MAP_ORDER,
  MAPS,
  SCORE,
  SELL_REFUND,
  TOWER_ORDER,
  TOWERS,
  WAVES,
  hpScale,
} from "@features/vega/engine/data";
import { MapPreview, MenuBackdrop } from "@features/vega/ui/Menu";

const icon = (of: typeof X, size: number) =>
  renderToStaticMarkup(createElement(of, { "aria-hidden": true, size }));

export default {
  rules: {
    towers: TOWER_ORDER.map((type) => TOWERS[type]),
    // In the order the objects are written in: the wave pool and the new specimens are drawn in it.
    enemies: Object.values(ENEMIES),
    introduced: Object.entries(INTRODUCED_AT),
    bossCycle: BOSS_CYCLE,
    bossEvery: BOSS_EVERY,
    waves: WAVES,
    // hpScale(wave) for wave 1 and on, past the cap too.
    hp: Array.from({ length: WAVES.CAP + 20 }, (_, i) => hpScale(i + 1)),
    economy: ECONOMY,
    maps: MAP_ORDER.map((id) => MAPS[id]),
    score: SCORE,
    sellRefund: SELL_REFUND,
  },
  looks: {
    palette: P,
    safe: P_SAFE,
    specimens: Object.keys(ENEMIES).map((type) => ({
      look: SPECIMEN_LOOK[type as keyof typeof ENEMIES],
      safe: SPECIMEN_LOOK_SAFE[type as keyof typeof ENEMIES],
      glyph: SPECIMEN_GLYPH[type as keyof typeof ENEMIES],
    })),
  },
  art: {
    back: icon(ArrowLeft, 16),
    backHud: icon(ArrowLeft, 18),
    speed: icon(FastForward, 18),
    muted: icon(VolumeX, 18),
    sound: icon(Volume2, 18),
    manual: icon(BookOpen, 18),
    pause: icon(Pause, 18),
    close: icon(X, 18),
    closeSmall: icon(X, 16),
    backdrop: renderToStaticMarkup(createElement(MenuBackdrop)),
    maps: MAP_ORDER.map((id) =>
      renderToStaticMarkup(createElement(MapPreview, { id })),
    ),
    achievements: ACHIEVEMENTS.filter((a) => a.id.startsWith("game.vega.")).map(
      (a) => ({
        id: a.id,
        name: a.name,
        description: a.description,
        coins: a.coinReward,
      }),
    ),
  },
};
