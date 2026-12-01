import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { decodeJwt, jwtStatus } from '@/lib/toolbox/jwt';

export function JwtTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [text, setText] = useState('');
  // The clock is only known in the browser, so the status row waits for it (and ticks, so an expiry can arrive).
  const [now, setNow] = useState<Date | null>(null);
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const result = useMemo(() => (text.trim() ? decodeJwt(text) : null), [text]);
  const date = (d: Date) => new Intl.DateTimeFormat(locale, { dateStyle: 'full', timeStyle: 'long' }).format(d);
  const relative = (d: Date) => {
    if (!now) return '';
    const seconds = Math.round((d.getTime() - now.getTime()) / 1000);
    const abs = Math.abs(seconds);
    const [value, unit] = abs >= 86_400 ? [Math.round(seconds / 86_400), 'day' as const] : abs >= 3600 ? [Math.round(seconds / 3600), 'hour' as const] : abs >= 60 ? [Math.round(seconds / 60), 'minute' as const] : [seconds, 'second' as const];
    return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(value, unit);
  };

  return (
    <ToolFrame slug="jwt">
      <AreaField
        label={t('jwt-token', { defaultValue: 'Token' })}
        value={text}
        onChange={setText}
        rows={5}
        placeholder="eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9..."
        invalid={result?.ok === false}
      />
      {result && !result.ok && (
        <FieldError>
          {result.error === 'format'
            ? t('jwt-error-format', { defaultValue: 'A token has three parts separated by dots.' })
            : result.error === 'header'
              ? t('jwt-error-header', { defaultValue: 'The first part is not valid base64url JSON.' })
              : t('jwt-error-payload', { defaultValue: 'The second part is not valid base64url JSON.' })}
        </FieldError>
      )}
      {result?.ok && (
        <>
          <ToolSection title={t('jwt-summary', { defaultValue: 'Summary' })}>
            <div>
              <ResultRow label={t('jwt-alg', { defaultValue: 'Algorithm' })} value={result.token.algorithm ?? '—'} />
              {now && (
                <ResultRow
                  label={t('jwt-status', { defaultValue: 'Status' })}
                  mono={false}
                  value={(() => {
                    const status = jwtStatus(result.token.times, now);
                    return status === 'expired'
                      ? t('jwt-expired', { defaultValue: 'Expired' })
                      : status === 'valid'
                        ? t('jwt-valid', { defaultValue: 'Not expired' })
                        : status === 'not-yet'
                          ? t('jwt-not-yet', { defaultValue: 'Not valid yet' })
                          : t('jwt-no-expiry', { defaultValue: 'No expiry set' });
                  })()}
                />
              )}
              {result.token.times.expires && <ResultRow label={t('jwt-exp', { defaultValue: 'Expires' })} mono={false} value={`${date(result.token.times.expires)} (${relative(result.token.times.expires)})`} />}
              {result.token.times.issued && <ResultRow label={t('jwt-iat', { defaultValue: 'Issued' })} mono={false} value={`${date(result.token.times.issued)} (${relative(result.token.times.issued)})`} />}
              {result.token.times.notBefore && <ResultRow label={t('jwt-nbf', { defaultValue: 'Not before' })} mono={false} value={date(result.token.times.notBefore)} />}
            </div>
          </ToolSection>
          <AreaField label={t('jwt-header', { defaultValue: 'Header' })} value={JSON.stringify(result.token.header, null, 2)} readOnly rows={5} />
          <AreaField label={t('jwt-payload', { defaultValue: 'Payload' })} value={JSON.stringify(result.token.payload, null, 2)} readOnly rows={9} />
          <p className="t-meta">
            {t('jwt-note', { defaultValue: 'This decodes the token in your browser. It cannot check the signature, so a readable token is not a trustworthy one.' })}
          </p>
        </>
      )}
    </ToolFrame>
  );
}
