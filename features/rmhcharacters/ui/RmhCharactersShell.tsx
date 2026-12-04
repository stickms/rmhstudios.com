/**
 * RMHCharacters' root wrapper: the palette and the shared AppShell. Appearance
 * follows the system light/dark setting. The server cannot see that setting, so
 * it renders the light class and the client switches after hydration; until
 * then rmhcharacters.css draws the dark palette under a dark system preference
 * (`prefers-color-scheme`), so a dark-mode reader never sees a light first paint.
 */
import { useSyncExternalStore, type ReactNode } from 'react';
import AppShell from '@/components/shared/AppShell';

const QUERY = '(prefers-color-scheme: dark)';

function subscribe(cb: () => void) {
  const mq = window.matchMedia(QUERY);
  mq.addEventListener('change', cb);
  return () => mq.removeEventListener('change', cb);
}

export default function RmhCharactersShell({ children }: { children: ReactNode }) {
  const theme = useSyncExternalStore(
    subscribe,
    () => (window.matchMedia(QUERY).matches ? 'dark' : 'light'),
    () => 'light',
  );
  return (
    <AppShell appClassName="rmhc-app" theme={theme}>
      {children}
    </AppShell>
  );
}
