import { useEffect } from 'react';
import { registerBranch } from './overlay-layers';

/**
 * Registers `node` as a branch of whatever modal surface is open: focus may move into it (the trap leaves it alone),
 * a press on it is not an outside press, and the page-scroll lock lets it scroll. A menu or picker portaled to
 * `<body>` out of a dialog needs this; with no surface open it does nothing. Replaces `useFocusScopeBranch` from
 * `@radix-ui/react-focus-scope`.
 */
export function useFocusScopeBranch(node: HTMLElement | null): void {
  useEffect(() => (node ? registerBranch(node) : undefined), [node]);
}
