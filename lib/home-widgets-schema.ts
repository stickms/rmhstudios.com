/**
 * Home dashboard & sidebar customization (§15) — the zod schema for the layout
 * sync API. Split from `lib/home-widgets.ts`, which the home rail and the
 * settings editor import, so they stay zod-free.
 */
import { z } from 'zod';

import {
  MAX_SIDEBAR_SEGMENT_NAME,
  MAX_SIDEBAR_SEGMENTS,
  MAX_STACK,
  MAX_TOOL_PINS,
  SIDEBAR_ARRANGEABLE_IDS,
  SIDEBAR_HIDEABLE_IDS,
  WIDGET_KINDS,
} from './home-widgets';

const homeStackItemSchema = z.object({
  kind: z.enum(WIDGET_KINDS),
  collapsed: z.boolean().optional(),
});

export const layoutPrefsSchema = z.object({
  sidebar: z
    .object({
      pinned: z.array(z.enum(SIDEBAR_ARRANGEABLE_IDS)).max(SIDEBAR_ARRANGEABLE_IDS.length).optional(),
      hidden: z.array(z.enum(SIDEBAR_HIDEABLE_IDS)).max(SIDEBAR_HIDEABLE_IDS.length).optional(),
      order: z.array(z.enum(SIDEBAR_ARRANGEABLE_IDS)).max(SIDEBAR_ARRANGEABLE_IDS.length).optional(),
      // The viewer's own groups (Settings → Layout). `parseSidebarPref` keeps each place in one group on the way out.
      segments: z
        .array(
          z.object({
            id: z.string().regex(/^[a-z0-9-]{1,24}$/),
            name: z.string().max(MAX_SIDEBAR_SEGMENT_NAME),
            items: z.array(z.enum(SIDEBAR_ARRANGEABLE_IDS)).max(SIDEBAR_ARRANGEABLE_IDS.length),
          }),
        )
        .max(MAX_SIDEBAR_SEGMENTS)
        .optional(),
    })
    .optional(),
  homeStack: z.array(homeStackItemSchema).max(MAX_STACK).optional(),
  // The Toolbox's pinned tools, in order. The handler drops slugs that are not tools (lib/toolbox/pins.ts).
  toolPins: z
    .array(z.string().regex(/^[a-z0-9-]{1,40}$/))
    .max(MAX_TOOL_PINS)
    .optional(),
});

export type LayoutPrefsInput = z.infer<typeof layoutPrefsSchema>;
