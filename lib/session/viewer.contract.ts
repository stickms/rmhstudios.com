/** Contract for what the Rust web server asks before it draws a page for one reader (docs/web-rs.md). Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { FontSlot } from '@/lib/appearance/fonts';
import type { Viewer } from '@/lib/session/viewer.server';

export interface ViewerPage {
  /** Null when the session cookie names nobody any more. */
  user: Viewer['user'];
  layout: Viewer['layoutSeed'];
  /** They have excluded themselves from the coin games, which are then not listed (lib/economy/risk-surfaces.ts). */
  riskHidden: boolean;
  /** The `#rmh-prepaint` block, with the account's appearance in it. */
  prepaint: string;
  /** The reader's faces: `<html data-font-*>` for each that is not the default, and what the head links for them. */
  fonts: { chosen: Partial<Record<FontSlot, string>>; preloads: string[]; sheets: string[] };
}

export const viewerApi = endpoint<{ res: ViewerPage }>()({ method: 'GET', path: '/api/viewer' });
