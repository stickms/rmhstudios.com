/**
 * Spine Run's keys (Sprint 16, feature 22, FR-5): declared once, as `game:spine-run` shortcuts, so
 * `findShortcutConflicts()` sees them and the help sheet can list them; the run matches key events against the same table.
 *
 * Declared here and not in `lib/shortcuts/registry.ts`'s seeded list: that module is on the critical path and the game is
 * a lazy chunk, so the entries are registered (`registerSpineRunKeys`) only while the run-out's pad is up. The registry is
 * imported at that moment, dynamically, never statically (the boot preload list must not grow; 12's lesson).
 *
 * Keys use the registry's notation: one lowercased `KeyboardEvent.key` per entry, `space` for the space bar.
 */
import type { Shortcut, ShortcutScope } from '@/lib/shortcuts/registry';

export const SCOPE: ShortcutScope = 'game:spine-run';
/** The namespace that holds the labels (`components/flyover/labels-game.ts`). */
export const LABELS_NS = 'flyover-game';

export type Action = 'hop' | 'left' | 'right' | 'faster' | 'brake' | 'quit';

interface Binding {
  id: string;
  key: string;
  action: Action;
  labelKey: string;
  label: string;
}

export const BINDINGS: readonly Binding[] = [
  { id: 'spine-run.hop', key: 'space', action: 'hop', labelKey: 'game-key-hop', label: 'Hop' },
  { id: 'spine-run.left', key: 'arrowleft', action: 'left', labelKey: 'game-key-left', label: 'Steer left' },
  { id: 'spine-run.left-a', key: 'a', action: 'left', labelKey: 'game-key-left', label: 'Steer left' },
  { id: 'spine-run.right', key: 'arrowright', action: 'right', labelKey: 'game-key-right', label: 'Steer right' },
  { id: 'spine-run.right-d', key: 'd', action: 'right', labelKey: 'game-key-right', label: 'Steer right' },
  { id: 'spine-run.faster', key: 'arrowup', action: 'faster', labelKey: 'game-key-faster', label: 'Faster' },
  { id: 'spine-run.faster-w', key: 'w', action: 'faster', labelKey: 'game-key-faster', label: 'Faster' },
  { id: 'spine-run.brake', key: 'arrowdown', action: 'brake', labelKey: 'game-key-brake', label: 'Brake' },
  { id: 'spine-run.brake-s', key: 's', action: 'brake', labelKey: 'game-key-brake', label: 'Brake' },
  { id: 'spine-run.quit', key: 'escape', action: 'quit', labelKey: 'game-key-quit', label: 'End the run' },
];

/** The shortcuts, as the registry takes them. */
export function spineRunShortcuts(): Shortcut[] {
  return BINDINGS.map((b): Shortcut => ({
    id: b.id,
    keys: [b.key],
    scope: SCOPE,
    labelKey: b.labelKey,
    label: b.label,
    ns: LABELS_NS,
  }));
}

/** Registers the shortcuts; returns the function that removes them. Imports the registry only now. */
export async function registerSpineRunKeys(): Promise<() => void> {
  const { registerShortcuts } = await import('@/lib/shortcuts/registry');
  return registerShortcuts(spineRunShortcuts());
}

export interface KeyLike {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
}

/** The registry's spelling of a key: lowercase, and `space` for the space bar. */
export function keyName(e: Pick<KeyLike, 'key'>): string {
  return e.key === ' ' ? 'space' : e.key.toLowerCase();
}

/** The action a key event means, or null. A key with Ctrl, Meta or Alt held is the browser's and means nothing here. */
export function actionFor(e: KeyLike): Action | null {
  if (e.ctrlKey || e.metaKey || e.altKey) return null;
  const name = keyName(e);
  for (const b of BINDINGS) if (b.key === name) return b.action;
  return null;
}

/** The keys that start a run while the pad's start button has focus: "faster", the reference's "start up". */
export function isStartKey(e: KeyLike): boolean {
  return actionFor(e) === 'faster';
}
