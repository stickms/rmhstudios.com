/** The campaign's data, taken from the TypeScript (`pnpm games:tables velum2099`). */
import {
  ENDINGS,
  EVIDENCE,
  FACTIONS,
  SPEAKERS,
  STORY_MISSIONS,
  STORY_TITLE,
} from "@/components/velum2099/game/story/StoryData";
import { _SCROLL_PHRASES } from "@/components/velum2099/game/main";
import {
  PALETTE_TONE,
  PALETTES,
} from "@/components/velum2099/game/scene/CyberpunkScene";
import { CSS as storyCss } from "@/components/velum2099/game/story/StoryHud";
import {
  ASCII_BANNER,
  BOOT_SEQUENCE,
  MENU_ITEMS,
  PALETTE_NAMES,
} from "@/components/velum2099/game/terminal/Terminal";
import { CSS as hudCss } from "@/components/velum2099/game/ui/GameHud";
import { CSS as mapCss } from "@/components/velum2099/game/ui/Minimap";
import { CSS as touchCss } from "@/components/velum2099/game/ui/MobileControls";

const pairs = <T extends object>(of: Record<string, T>) =>
  Object.entries(of).map(([id, v]) => ({ id, ...v }));

export default {
  screens: {
    banner: ASCII_BANNER,
    boot: BOOT_SEQUENCE,
    menu: MENU_ITEMS.map(({ label, action }) => ({ label, action })),
    paletteNames: PALETTE_NAMES,
    phrases: _SCROLL_PHRASES,
    // The sheets the page's scripts put into the head.
    css: [hudCss, storyCss, mapCss, touchCss].join("\n"),
    palettes: PALETTES.map((p, i) => ({
      ...p,
      dark: PALETTE_TONE[i] === "dark",
    })),
  },
  story: {
    title: STORY_TITLE,
    speakers: pairs(SPEAKERS),
    factions: pairs(FACTIONS),
    evidence: pairs(EVIDENCE),
    // `available` is code: `engine/story.rs` has it by the ending's id.
    endings: ENDINGS.map(({ available: _, ...ending }) => ending),
    missions: STORY_MISSIONS,
  },
};
