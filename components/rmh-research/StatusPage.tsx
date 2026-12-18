/**
 * The microsite's own error and not-found pages, set on the paper: a Notice sheet with a title, one line saying what
 * happened and the next step. Its head (with the search field) and foot come from the layout, so a failed load or a bad
 * address keeps the reader inside RMH Research. Words follow design.md section 6: what happened, then what to do.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Act } from './paper/controls';
import { SheetBody, SheetRecord } from './paper/Sheet';

export function ResearchErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-research:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <div role="alert">
      <SheetBody>
        <SheetRecord
          kind={t('pp-notice-kind', { defaultValue: 'Notice' })}
          title={t('rr-status-error-title', { defaultValue: 'This page did not load.' })}
          lines={[t('pp-status-error-line', { defaultValue: 'Try again, or search for it.' })]}
          actions={
            <>
              <Act primary onClick={retry}>
                {t('rr-retry', { defaultValue: 'Try again' })}
              </Act>
              <Act to="/rmh-research">{t('pp-status-room', { defaultValue: 'Back to the room' })}</Act>
            </>
          }
        />
      </SheetBody>
    </div>
  );
}

export function ResearchNotFoundPage() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-notice-kind', { defaultValue: 'Notice' })}
        title={t('rr-status-missing-title', { defaultValue: 'Nothing at this address.' })}
        lines={[
          t('rr-status-missing-line', { defaultValue: 'No paper, researcher or field has this address. A search usually finds it.' }),
        ]}
        actions={<Act primary to="/rmh-research">{t('pp-status-room', { defaultValue: 'Back to the room' })}</Act>}
      />
    </SheetBody>
  );
}
