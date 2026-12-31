/** The lists of lib/tf2-game/client that Rust takes as data (`pnpm games:tables tf2-client`). */
import { ADVANCED_FALLBACK, ADVANCED_LABELS, OPTION_CONTROLS, OPTIONS_FILES, OPTIONS_TABS, TAB_TOKENS } from '@/lib/tf2-game/client/menus/options';

export default {
  options: {
    tabs: OPTIONS_TABS.map((id) => ({ id, token: TAB_TOKENS[id] })),
    controls: OPTION_CONTROLS,
    advanced: ADVANCED_FALLBACK,
    labels: ADVANCED_LABELS,
    files: Object.values(OPTIONS_FILES),
  },
};
