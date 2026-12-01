import { useMemo, useState } from 'react';
import { Download } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledInput, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { FieldError, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { emailPayload, phonePayload, qrMatrix, qrPath, qrSvgString, vcardPayload, wifiPayload, type ErrorLevel, type WifiSecurity } from '@/lib/toolbox/qr';

type Kind = 'text' | 'wifi' | 'contact' | 'email' | 'phone';

function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function QrTool() {
  const { t } = useTranslation('toolbox');
  const [kind, setKind] = useState<Kind>('text');
  const [text, setText] = useState('https://rmhstudios.com');
  const [ssid, setSsid] = useState('');
  const [password, setPassword] = useState('');
  const [security, setSecurity] = useState<WifiSecurity>('WPA');
  const [hidden, setHidden] = useState(false);
  const [name, setName] = useState('');
  const [phone, setPhone] = useState('');
  const [email, setEmail] = useState('');
  const [org, setOrg] = useState('');
  const [url, setUrl] = useState('');
  const [subject, setSubject] = useState('');
  const [body, setBody] = useState('');
  const [level, setLevel] = useState<ErrorLevel>('M');
  const [margin, setMargin] = useState('4');
  const [pixels, setPixels] = useState('512');

  const payload =
    kind === 'text'
      ? text
      : kind === 'wifi'
        ? ssid
          ? wifiPayload(ssid, password, security, hidden)
          : ''
        : kind === 'contact'
          ? name
            ? vcardPayload({ name, phone, email, organization: org, url })
            : ''
          : kind === 'email'
            ? email
              ? emailPayload(email, subject, body)
              : ''
            : phone
              ? phonePayload(phone)
              : '';

  const result = useMemo(() => qrMatrix(payload, level), [payload, level]);
  const m = Math.max(0, Math.min(16, Math.floor(Number(margin) || 0)));
  const px = Math.max(64, Math.min(4096, Math.floor(Number(pixels) || 512)));
  const path = result.ok ? qrPath(result.matrix, m) : null;

  const saveSvg = () => {
    if (result.ok) download('qr-code.svg', new Blob([qrSvgString(result.matrix, m, px)], { type: 'image/svg+xml' }));
  };
  const savePng = () => {
    if (!result.ok || !path) return;
    const canvas = document.createElement('canvas');
    // Whole pixels per module keep the edges sharp when the code is scanned from the file.
    const scale = Math.max(1, Math.floor(px / path.size));
    canvas.width = canvas.height = scale * path.size;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = '#000000';
    result.matrix.forEach((row, r) => row.forEach((dark, c) => dark && ctx.fillRect((c + m) * scale, (r + m) * scale, scale, scale)));
    canvas.toBlob((blob) => blob && download('qr-code.png', blob), 'image/png');
  };

  return (
    <ToolFrame slug="qr">
      <Tabs
        value={kind}
        onChange={(id) => setKind(id as Kind)}
        aria-label={t('qr-kind', { defaultValue: 'What the code holds' })}
        tabs={[
          { id: 'text', label: t('qr-text', { defaultValue: 'Text or link' }) },
          { id: 'wifi', label: t('qr-wifi', { defaultValue: 'Wi-Fi' }) },
          { id: 'contact', label: t('qr-contact', { defaultValue: 'Contact' }) },
          { id: 'email', label: t('qr-email', { defaultValue: 'Email' }) },
          { id: 'phone', label: t('qr-phone', { defaultValue: 'Phone' }) },
        ]}
      />
      {kind === 'text' && <AreaField label={t('qr-content', { defaultValue: 'Content' })} value={text} onChange={setText} rows={4} mono={false} />}
      {kind === 'wifi' && (
        <>
          <div className="grid gap-4 sm:grid-cols-2">
            <LabeledInput label={t('qr-ssid', { defaultValue: 'Network name' })} value={ssid} onChange={setSsid} />
            <LabeledInput label={t('qr-password', { defaultValue: 'Password' })} value={password} onChange={setPassword} />
            <LabeledSelect
              label={t('qr-security', { defaultValue: 'Security' })}
              value={security}
              onChange={setSecurity}
              options={[
                { value: 'WPA', label: 'WPA / WPA2 / WPA3' },
                { value: 'WEP', label: 'WEP' },
                { value: 'nopass', label: t('qr-open', { defaultValue: 'No password' }) },
              ]}
            />
          </div>
          <ToolSwitch label={t('qr-hidden', { defaultValue: 'Hidden network' })} checked={hidden} onCheckedChange={setHidden} />
        </>
      )}
      {kind === 'contact' && (
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledInput label={t('qr-name', { defaultValue: 'Name' })} value={name} onChange={setName} />
          <LabeledInput label={t('qr-org', { defaultValue: 'Organisation' })} value={org} onChange={setOrg} />
          <LabeledInput label={t('qr-phone-field', { defaultValue: 'Phone' })} value={phone} onChange={setPhone} />
          <LabeledInput label={t('qr-email-field', { defaultValue: 'Email' })} value={email} onChange={setEmail} />
          <LabeledInput label={t('qr-website', { defaultValue: 'Website' })} value={url} onChange={setUrl} />
        </div>
      )}
      {kind === 'email' && (
        <div className="grid gap-4">
          <LabeledInput label={t('qr-email-to', { defaultValue: 'To' })} value={email} onChange={setEmail} />
          <LabeledInput label={t('qr-subject', { defaultValue: 'Subject' })} value={subject} onChange={setSubject} />
          <AreaField label={t('qr-message', { defaultValue: 'Message' })} value={body} onChange={setBody} rows={3} mono={false} />
        </div>
      )}
      {kind === 'phone' && <LabeledInput label={t('qr-phone-number', { defaultValue: 'Phone number' })} value={phone} onChange={setPhone} />}

      <ToolSection title={t('qr-options', { defaultValue: 'Options' })}>
        <div className="grid gap-4 sm:grid-cols-3">
          <LabeledSelect
            label={t('qr-level', { defaultValue: 'Error correction' })}
            value={level}
            onChange={setLevel}
            options={[
              { value: 'L', label: t('qr-level-l', { defaultValue: 'Low (7%)' }) },
              { value: 'M', label: t('qr-level-m', { defaultValue: 'Medium (15%)' }) },
              { value: 'Q', label: t('qr-level-q', { defaultValue: 'Quartile (25%)' }) },
              { value: 'H', label: t('qr-level-h', { defaultValue: 'High (30%)' }) },
            ]}
          />
          <NumberField label={t('qr-margin', { defaultValue: 'Border (modules)' })} value={margin} onChange={setMargin} min={0} max={16} step="1" />
          <NumberField label={t('qr-size', { defaultValue: 'Download size (px)' })} value={pixels} onChange={setPixels} min={64} max={4096} step="1" />
        </div>
      </ToolSection>

      {!result.ok && payload !== '' && <FieldError>{t('qr-too-long', { defaultValue: 'That is too much data for one QR code. Shorten it or lower the error correction.' })}</FieldError>}
      {result.ok && path && (
        <ToolSection title={t('qr-code', { defaultValue: 'Your code' })}>
          <svg
            role="img"
            aria-label={t('qr-code-label', { defaultValue: 'QR code' })}
            viewBox={`0 0 ${path.size} ${path.size}`}
            shapeRendering="crispEdges"
            className="h-auto w-full max-w-72 self-start"
          >
            <rect width={path.size} height={path.size} fill="#ffffff" />
            <path d={path.d} fill="#000000" />
          </svg>
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" onClick={savePng}>
              <Download aria-hidden />
              PNG
            </Button>
            <Button variant="default" onClick={saveSvg}>
              <Download aria-hidden />
              SVG
            </Button>
          </div>
          <p className="t-meta">{t('qr-note', { defaultValue: 'Made in your browser. The code is always black on white, which scans most reliably.' })}</p>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
