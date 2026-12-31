/**
 * The Slot Vault's levers can all be pulled. A save that cannot win the second Vault Key cannot be finished, and lv1
 * once stood where Vesper and the plaque took every E press.
 */
// @vitest-environment node
import { describe, expect, it, vi } from "vitest";

vi.hoisted(() => {
  const kept = new Map<string, string>();
  const fake = {
    getItem: (k: string) => kept.get(k) ?? null,
    setItem: (k: string, v: string) => void kept.set(k, String(v)),
    removeItem: (k: string) => void kept.delete(k),
  };
  (globalThis as unknown as { localStorage: typeof fake }).localStorage = fake;
  (globalThis as unknown as { window: unknown }).window = globalThis;
});

import { TILE_SIZE } from "../constants";
import { Input } from "../input";
import { WorldScene } from "../scenes/WorldScene";
import { ROOMS } from "../world/rooms";

/** A fresh run, standing in the Slot Vault. */
function enter() {
  const flags = new Map<string, boolean>();
  const store = {
    getFlag: (k: string) => flags.get(k) ?? false,
    setFlag: (k: string, v: boolean) => void flags.set(k, v),
    getCheckpoint: () => ({ room: "slotVault", id: "fromLobby" }),
    hasAbility: () => false,
    getDebt: () => 0,
    getChips: () => 0,
    getKeys: () => 0,
    markVisited: () => {},
    getQuestState: () => ({
      flags: {},
      abilities: { doubleJump: false, dash: false, wallGrip: false },
      keys: 0,
      chips: 0,
      debt: 0,
    }),
  };
  const engine = {
    store,
    toast: () => {},
    onHudChange: () => {},
    setArea: () => {},
    playMusic: () => {},
  };
  const world = new WorldScene(engine as never);
  world.enter();
  /* eslint-disable-next-line @typescript-eslint/no-explicit-any -- the player and the prompt are private */
  return { world, inside: world as any, flags };
}

/** Where the prompt under a column of the room is `prompt`, standing on the floor there or on either side. */
function standFor(
  run: ReturnType<typeof enter>,
  col: number,
  prompt: string,
): boolean {
  const { world, inside } = run;
  for (
    let x = Math.max(col - 2, 1) * TILE_SIZE;
    x <= (col + 3) * TILE_SIZE;
    x += 2
  ) {
    inside.fadeDir = 0;
    Object.assign(inside.player, { x, y: 16 * TILE_SIZE, vx: 0, vy: 0 });
    for (let i = 0; i < 30; i++) world.update(1 / 60);
    if (inside.player.grounded && inside.prompt === prompt) return true;
  }
  return false;
}

function press({ world }: ReturnType<typeof enter>) {
  Input.press("KeyE");
  world.update(1 / 60);
  Input.release("KeyE");
  Input.endFrame();
}

describe("the Slot Vault", () => {
  const room = ROOMS.slotVault;
  const at = (id: string) =>
    [...room.entities, ...room.npcs].find((e) => e.id === id)!.col;

  it.each([
    ["slotSign", "Press E — read", "Plaque"],
    ["witch", "Press E — talk to Vesper", "Vesper"],
  ])("lets %s be used", (id, prompt, speaker) => {
    const run = enter();
    expect(standFor(run, at(id), prompt)).toBe(true);
    press(run);
    expect(run.inside.activeDialogue?.lines[0].speaker).toBe(speaker);
  });

  it("gives all three levers to a player on the floor, and three bells drop the cage", () => {
    const run = enter();
    for (const id of ["lv1", "lv2", "lv3"]) {
      expect(standFor(run, at(id), "Press E — pull lever"), id).toBe(true);
      press(run);
      press(run);
    }
    expect(run.flags.get("puzzle:slotPuzzle")).toBe(true);
  });
});
