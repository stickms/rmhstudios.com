import { clientI18n } from '@/lib/i18n/instances';
import { toast } from '@/lib/toast';

/** The shortcut's help row label (`lib/shortcuts/registry.ts` names the key; declared here, where the extractor sees it). */
export function flyoverShortcutLabel(t: (key: string, opts: { ns: string; defaultValue: string }) => string): string {
  return t('setting-shortcut', { ns: 'flyover-settings', defaultValue: 'Flyover on this page' });
}

/**
 * Say what the page toggle did (docs/flyover.md), as a short toast, which a screen reader hears from the toaster's live
 * region. Loaded on the first toggle (`MarginActions`), so the toggle costs the critical path nothing. The strings live in the
 * `flyover-settings` namespace; the `t()` calls below are what the extractor reads.
 */
export async function announceFlyoverPage(off: boolean): Promise<void> {
  await clientI18n.loadNamespaces?.('flyover-settings');
  const t = clientI18n.getFixedT(null, 'flyover-settings');
  toast(
    off
      ? t('setting-announce-off', { ns: 'flyover-settings', defaultValue: 'Flat page for this page' })
      : t('setting-announce-on', { ns: 'flyover-settings', defaultValue: 'Flyover on for this page' }),
  );
}
