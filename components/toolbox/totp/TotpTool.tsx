import { useEffect, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { LabeledSelect, LabeledInput } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { base32Decode, otpauthUri, randomSecret, totp, type TotpAlgorithm } from '@/lib/toolbox/totp';

export function TotpTool() {
  const { t } = useTranslation('toolbox');
  const [secret, setSecret] = useState('JBSWY3DPEHPK3PXP');
  const [digits, setDigits] = useState('6');
  const [period, setPeriod] = useState('30');
  const [algorithm, setAlgorithm] = useState<TotpAlgorithm>('SHA-1');
  const [issuer, setIssuer] = useState('');
  const [label, setLabel] = useState('');
  const [now, setNow] = useState<number | null>(null);
  const [code, setCode] = useState<{ code: string; secondsLeft: number } | null>(null);

  // The clock is only known in the browser; tick once a second so the code and its countdown stay live.
  useEffect(() => {
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const bytes = base32Decode(secret);
  useEffect(() => {
    let cancelled = false;
    if (now === null || !bytes) {
      setCode(null);
      return;
    }
    void totp(bytes, now, { digits: Number(digits), step: Number(period), algorithm }).then((result) => {
      if (!cancelled) setCode(result);
    });
    return () => {
      cancelled = true;
    };
    // `bytes` is derived from `secret`; depending on the string keeps the effect from re-running on every render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [now, secret, digits, period, algorithm]);

  const uri = bytes ? otpauthUri(label || 'account', secret, issuer, { digits: Number(digits), step: Number(period), algorithm }) : '';

  return (
    <ToolFrame slug="totp">
      <div className="flex items-end gap-2">
        <div className="min-w-0 flex-1">
          <LabeledInput label={t('totp-secret', { defaultValue: 'Secret (Base32)' })} value={secret} onChange={setSecret} mono invalid={secret.trim() !== '' && !bytes} />
        </div>
        <Button variant="default" onClick={() => setSecret(randomSecret())}>
          <RefreshCw aria-hidden />
          {t('totp-generate', { defaultValue: 'New secret' })}
        </Button>
      </div>
      {secret.trim() !== '' && !bytes && <FieldError>{t('totp-error', { defaultValue: 'A secret uses the letters A to Z and the digits 2 to 7.' })}</FieldError>}
      <div className="grid gap-4 sm:grid-cols-3">
        <LabeledSelect label={t('totp-digits', { defaultValue: 'Digits' })} value={digits} onChange={setDigits} options={['6', '7', '8'].map((d) => ({ value: d, label: d }))} />
        <LabeledSelect label={t('totp-period', { defaultValue: 'Seconds per code' })} value={period} onChange={setPeriod} options={['30', '60'].map((d) => ({ value: d, label: d }))} />
        <LabeledSelect label={t('totp-algorithm', { defaultValue: 'Algorithm' })} value={algorithm} onChange={setAlgorithm} options={(['SHA-1', 'SHA-256', 'SHA-512'] as const).map((a) => ({ value: a, label: a }))} />
      </div>
      {code && (
        <ToolSection title={t('totp-code', { defaultValue: 'Current code' })} action={<CopyButton value={code.code} />}>
          <p className="t-title font-mono tracking-widest" dir="ltr">
            {code.code}
          </p>
          <p className="t-meta" aria-live="off">
            {t('totp-left', { defaultValue: 'Changes in {{seconds}} s', seconds: code.secondsLeft })}
          </p>
        </ToolSection>
      )}
      {bytes && (
        <ToolSection title={t('totp-uri', { defaultValue: 'Authenticator link' })}>
          <div className="grid gap-4 sm:grid-cols-2">
            <LabeledInput label={t('totp-issuer', { defaultValue: 'Issuer' })} value={issuer} onChange={setIssuer} />
            <LabeledInput label={t('totp-label', { defaultValue: 'Account' })} value={label} onChange={setLabel} placeholder="you@example.com" />
          </div>
          <ResultRow label="otpauth://" value={uri} action={<CopyButton value={uri} />} />
        </ToolSection>
      )}
      <p className="t-meta">
        {t('totp-note', { defaultValue: 'Everything is computed in your browser. Still, treat a real account secret like a password and do not paste one you are not willing to expose.' })}
      </p>
    </ToolFrame>
  );
}
