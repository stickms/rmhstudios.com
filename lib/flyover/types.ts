/**
 * The flyover's shared types (docs/flyover.md). The flyover is a stylesheet (`components/flyover/flyover.css`); these
 * are the names the site writes for it.
 */

/** The Appearance setting: `'off'` is stored, `'on'` is the default and is stored as absent. */
export type FlyoverSetting = 'on' | 'off';

/**
 * What a page's surface holds, written as `data-flyover-surface="<kind>"` on the list or spine whose rows fly. The
 * stylesheet treats every kind the same today; the kind names the page for tests and future tuning.
 */
export type SurfaceKind = 'feed' | 'thread' | 'profile' | 'discovery' | 'inbox' | 'collection' | 'reading';
