/**
 * What Gabriel's Horn in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The drawings are the React components' own markup.
 */
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ArrowLeft,
  BookOpen,
  Bot,
  Check,
  Copy,
  Crown,
  Dices,
  Eye,
  Flame,
  Hand,
  Link2,
  ListOrdered,
  LoaderCircle,
  LogOut,
  Megaphone,
  Play,
  Plus,
  RefreshCw,
  Repeat2,
  ScanEye,
  Send,
  Shield,
  Sparkles,
  Trophy,
  UserX,
  Users,
  Wand2,
  WifiOff,
  X,
} from "lucide-react";
import * as rules from "@features/gabriels-horn/engine/constants";
import {
  DEFAULT_HOUSE_RULES,
  HOUSE_RULE_BOUNDS,
} from "@features/gabriels-horn/engine/house-rules";
import { MAX_CLAIM_MS } from "@features/gabriels-horn/engine/table-read";
import {
  HornStillLife,
  MenuBackdrop,
} from "@features/gabriels-horn/ui/MenuScene";

/** The inside of an icon: the `<svg>` around it is written where it is used. */
const inside = (icon: typeof X) =>
  renderToStaticMarkup(createElement(icon))
    .replace(/^<svg[^>]*>/, "")
    .replace(/<\/svg>$/, "");

export default {
  rules: {
    minPlayers: rules.MIN_PLAYERS,
    maxPlayers: rules.MAX_PLAYERS,
    mirrorName: rules.MIRROR_NAME,
    diceCount: rules.DICE_COUNT,
    dieFaces: rules.DIE_FACES,
    startingHand: rules.STARTING_HAND,
    penaltyDraw: rules.PENALTY_DRAW,
    playDraw: rules.PLAY_DRAW,
    swapRank: rules.SWAP_RANK,
    colors: rules.COLORS.map((color) => [color, rules.COLOR_EFFECT[color]]),
    ranks: rules.RANKS,
    phaseMs: rules.PHASE_MS,
    reconnectGraceMs: rules.RECONNECT_GRACE_MS,
    chatMaxLength: rules.CHAT_MAX_LENGTH,
    chatHistory: rules.CHAT_HISTORY,
    botLevels: rules.BOT_LEVELS,
    maxClaimMs: MAX_CLAIM_MS,
    defaults: DEFAULT_HOUSE_RULES,
    bounds: HOUSE_RULE_BOUNDS,
  },
  art: {
    stillLife: renderToStaticMarkup(
      createElement(HornStillLife, { className: "ghm-art" }),
    ),
    backdrop: renderToStaticMarkup(createElement(MenuBackdrop)),
    icons: Object.fromEntries(
      Object.entries({
        arrowLeft: ArrowLeft,
        bookOpen: BookOpen,
        bot: Bot,
        check: Check,
        copy: Copy,
        crown: Crown,
        dices: Dices,
        eye: Eye,
        flame: Flame,
        hand: Hand,
        link: Link2,
        listOrdered: ListOrdered,
        loader: LoaderCircle,
        logOut: LogOut,
        megaphone: Megaphone,
        play: Play,
        plus: Plus,
        refresh: RefreshCw,
        repeat: Repeat2,
        scanEye: ScanEye,
        send: Send,
        shield: Shield,
        sparkles: Sparkles,
        trophy: Trophy,
        userX: UserX,
        users: Users,
        wand: Wand2,
        wifiOff: WifiOff,
        x: X,
      }).map(([name, icon]) => [name, inside(icon)]),
    ),
  },
};
