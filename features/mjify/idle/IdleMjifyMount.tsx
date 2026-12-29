/**
 * Mounts the idle takeover (watch.ts). It rides in the shell mounts chunk (every hydrated route), and on a page that
 * does not take part (idle/routes.ts) it adds no listener and starts no timer.
 */
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { idleRouteAllowed } from './routes';
import { watchIdle, type IdleWatch } from './watch';

export default function IdleMjifyMount() {
  const watchRef = useRef<IdleWatch | null>(null);
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const inSiteShell = useRouterState({ select: (s) => s.matches.some((m) => m.routeId === '/_site') });
  const allowed = idleRouteAllowed(pathname, inSiteShell);

  useEffect(() => {
    if (!allowed) return;
    const watch = watchIdle();
    watchRef.current = watch;
    return () => {
      watch.stop();
      watchRef.current = null;
    };
  }, [allowed]);

  useEffect(() => {
    watchRef.current?.interrupt();
  }, [pathname]);

  return null;
}
