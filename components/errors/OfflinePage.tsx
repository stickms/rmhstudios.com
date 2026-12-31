import { useTranslation } from 'react-i18next';
import { RotateCw } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { OfflineGame } from '@/components/access/OfflineGame';
import { OrbitStand } from '@/components/shell/OrbitStand';
import '@/web-rs/crates/ui/sheets/astray.css';

// Rust answers /offline with a document that needs nothing else (web-rs/crates/server/src/standalone.rs). This is the
// same page for where Rust is off (WEB_RS=0, development).
export function OfflinePage() {
  const { t } = useTranslation(['common', 'c-ui']);
  return (
    <OrbitStand className="astray-page flex min-h-dvh flex-col justify-center px-5">
      <section className="astray">
        <div className="astray-trail">
          <ol>
            <li>
              <span className="astray-stop">{t('c-ui:astray-device', { defaultValue: 'This device' })}</span>
            </li>
          </ol>
        </div>
        <div className="astray-body">
          <h1 className="astray-title">{t('offline-title', { defaultValue: "You're offline" })}</h1>
          <p className="astray-said">
            {t('offline-body', {
              defaultValue: 'RMH Studios needs a connection for this page. Check your network and try again.',
            })}
          </p>
          <div className="astray-ways">
            <Button type="button" variant="primary" onClick={() => window.location.reload()}>
              <RotateCw aria-hidden />
              {t('offline-retry', { defaultValue: 'Try again' })}
            </Button>
          </div>
          <OfflineGame />
        </div>
      </section>
    </OrbitStand>
  );
}
