/** The way into a match: presses upon presses, and the dashboard after them. */
import {
  buildDashboard,
  FLOW_FILES,
  type DashboardInput,
} from "@/lib/tf2-game/client/flow/flow-scene";
import {
  canQueue,
  CASUAL_MODES,
  flowReducer,
  flowWaits,
  initialFlow,
  modeOn,
  type FlowAction,
  type FlowState,
} from "@/lib/tf2-game/client/flow/flow-state";
import type { Tf2Mode } from "@/lib/tf2-game/data/maps";
import type { Case } from "../../../../scripts/web-rs/compare";
import { askFor, common, dice, hoverOf, said, type Dice } from "./base";

export const KEPT = 60;

const MAPS = [
  "ctf_2fort",
  "ctf_turbine",
  "koth_viaduct",
  "pl_upward",
  "cp_badlands",
];

function some(d: Dice): FlowAction {
  const mode = (): Tf2Mode => d.pick(CASUAL_MODES);
  const kind = () => d.pick(["casual", "mvm"] as const);
  return d.pick<() => FlowAction>([
    () => ({ kind: "find" }),
    () => ({ kind: "open", panel: "casual" }),
    () => ({ kind: "open", panel: "casual" }),
    () => ({ kind: "open", panel: "mvm-modes" }),
    () => ({ kind: "mvm-mode", mannUp: d.next() < 0.5 }),
    () => ({ kind: "mvm-step", step: d.pick(["tour", "missions"] as const) }),
    () => ({ kind: "tour", index: d.upTo(7) }),
    () => ({ kind: "mission", index: d.upTo(10) }),
    () => ({ kind: "mode", mode: d.next() < 0.3 ? "all" : mode() }),
    () => ({ kind: "map", map: d.pick(MAPS) }),
    () => ({ kind: "late" }),
    () => ({ kind: "unfold", mode: mode() }),
    () => ({ kind: "unfold", mode: mode() }),
    () => ({ kind: "scroll", to: d.upTo(500) - 50 }),
    () => ({ kind: "save-maps" }),
    () => ({ kind: "restore-maps" }),
    () => ({ kind: "help", index: d.next() < 0.2 ? null : d.upTo(7) }),
    () => ({ kind: "queue", match: kind() }),
    () => ({ kind: "leave-queue" }),
    () => ({ kind: "join" }),
    () => ({ kind: "close" }),
    () => ({ kind: "return" }),
    () => ({ kind: "started" }),
    () => ({ kind: "tick" }),
  ])();
}

/** Sets have no order. */
const state = (s: FlowState) => ({
  ...s,
  maps: [...s.maps].sort(),
  open: CASUAL_MODES.filter((mode) => s.open.has(mode)),
  saved: [...s.saved].sort(),
  mvm: { ...s.mvm, missions: [...s.mvm.missions].sort((a, b) => a - b) },
  can: [canQueue(s, "casual"), canQueue(s, "mvm")],
  on: CASUAL_MODES.map((mode) => modeOn(s, mode)),
  waits: flowWaits(s),
});

const FLOW = ["kind", "request"];
export function* cases(count: number): Generator<Case> {
  const d = dice(71);
  for (let i = 0; i < count; i++) {
    const ask = askFor(d, FLOW_FILES, { tf_casual_intro: "Tritt ein" });
    const over = { inGame: d.next() < 0.4, bare: d.next() < 0.1 };
    const steps: [FlowAction, number][] = [];
    let flow = initialFlow();
    let now = d.upTo(50);
    const build = () =>
      buildDashboard({ ...common(ask), ...over, flow, now } as DashboardInput);
    for (let n = d.upTo(9); n > 0; n--) {
      now += d.pick([0, 0.5, 1, 3, 4, 10]);
      const can: FlowAction[] =
        d.next() < 0.5
          ? build().targets.flatMap(({ action }) =>
              FLOW.includes(action.kind) || action.kind === "command"
                ? []
                : [action as FlowAction],
            )
          : [];
      const action = can.length ? d.pick(can) : some(d);
      steps.push([action, now]);
      flow = flowReducer(flow, action, now);
    }
    now += d.pick([0, 0.5, 1, 3]);
    ask.hover = hoverOf(d, build());
    yield {
      ask: { ...ask, ...over, steps, now },
      got: { flow: state(flow), made: said(ask, build()) },
    };
  }
}
