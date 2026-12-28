import { useEffect, useState } from 'react';
import type { TFunction } from 'i18next';
import { Download, RotateCcw, Square, WrapText, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { IconButton } from '@/components/ui/icon-button';
import { Textarea } from '@/components/ui/textarea';
import { FileDrop } from '@/components/toolbox/convert/ui/FileDrop';
import { ProgressBar } from '@/components/toolbox/convert/ui/QueueList';
import { LabeledSelect } from '@/components/toolbox/fields';
import { Thumb } from '@/components/toolbox/metadata/CoverBox';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { readJson, writeJson } from '@/lib/core/persist';
import { downloadBlob, safeFileName } from '@/lib/shared/download';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { LOW_CONFIDENCE, OCR_LANGUAGES, isOcrLanguage, joinLines, languageForLocale, modelFor, type OcrLanguage } from '@/lib/toolbox/ocr';
import type { OcrFailure } from './read-picture';
import { useOcr, type OcrItem } from './use-ocr';

const LANGUAGE_KEY = 'rmh-ocr-language';

/** The language read, kept on the device once it is chosen, and the site's own language until then. */
function useOcrLanguage(): [OcrLanguage, (next: OcrLanguage) => void] {
  const { i18n } = useTranslation('toolbox');
  const [chosen, setChosen] = useState<OcrLanguage | null>(null);
  useEffect(() => {
    const saved = readJson<unknown>(LANGUAGE_KEY, null);
    if (isOcrLanguage(saved)) setChosen(saved);
  }, []);
  return [
    chosen ?? languageForLocale(i18n.language || 'en'),
    (next) => {
      writeJson(LANGUAGE_KEY, next);
      setChosen(next);
    },
  ];
}

function failureText(t: TFunction, reason: OcrFailure | undefined): string {
  switch (reason) {
    case 'connection':
      return t('ocr-err-connection', { ns: 'toolbox', defaultValue: 'The text reader could not be downloaded. Check the connection and try again.' });
    case 'outdated':
      return t('fc-err-outdated', { ns: 'toolbox', defaultValue: 'The site was updated while this page was open. Reload the page and add your files again.' });
    case 'memory':
      return t('ocr-err-memory', { ns: 'toolbox', defaultValue: 'The browser ran out of memory. Close other tabs, or crop the picture to the text.' });
    case 'start':
      return t('ocr-err-start', { ns: 'toolbox', defaultValue: 'The text reader stopped. Try again, or use an up-to-date browser.' });
    default:
      return t('ocr-err-unreadable', { ns: 'toolbox', defaultValue: 'This file could not be opened as a picture. Try a PNG or JPEG.' });
  }
}

const saveText = (text: string, name: string) => downloadBlob(new Blob([text], { type: 'text/plain;charset=utf-8' }), `${safeFileName(name.replace(/\.[^.]+$/, ''), 'text')}.txt`);

/**
 * Text out of pictures: photos, scans and screenshots, chosen, dropped or pasted, each read on the device as
 * soon as it is added. The text can be corrected in place, copied, and saved.
 */
export function OcrTool() {
  const { t } = useTranslation('toolbox');
  const [language, setLanguage] = useOcrLanguage();
  const model = modelFor(language);
  const ocr = useOcr(model);

  const busy = ocr.items.some((i) => i.status === 'reading' || i.status === 'waiting');
  const done = ocr.items.filter((i) => i.status === 'done');
  const stale = done.filter((i) => i.readWith !== model);
  const everything = done
    .map((i) => i.text)
    .filter(Boolean)
    .join('\n\n');

  return (
    <ToolFrame slug="ocr">
      <FileDrop
        accept="image/*,.heic,.heif"
        label={t('ocr-drop-label', { defaultValue: 'Choose pictures with text in them' })}
        hint={t('ocr-drop-hint', { defaultValue: 'Photos, scans and screenshots. They stay on this device.' })}
        buttonLabel={t('ocr-choose', { defaultValue: 'Choose pictures' })}
        addLabel={t('ocr-add', { defaultValue: 'Add pictures' })}
        compact={ocr.items.length > 0}
        onFiles={ocr.add}
      />
      <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-48">
            <LabeledSelect
              label={t('ocr-language', { defaultValue: 'Language of the text' })}
              value={language}
              onChange={setLanguage}
              options={OCR_LANGUAGES.map((l) => ({ value: l.code, label: l.name }))}
            />
          </div>
          {busy ? (
            <Button variant="danger" onClick={ocr.stop}>
              <Square aria-hidden />
              {t('fc-stop', { defaultValue: 'Stop' })}
            </Button>
          ) : (
            stale.length > 0 && (
              <Button onClick={() => ocr.again(stale.map((i) => i.id))}>
                <RotateCcw aria-hidden />
                {t('ocr-again', { defaultValue: 'Read again' })}
              </Button>
            )
          )}
      </div>

      {ocr.items.map((item) => (
        <OcrResultSection key={item.id} item={item} ocr={ocr} />
      ))}

      {done.length > 1 && everything && (
        <ToolSection title={t('ocr-all', { defaultValue: 'All the text' })}>
          <div className="flex flex-wrap items-center gap-3">
            <CopyButton variant="primary" value={everything}>
              {t('ocr-copy-all', { defaultValue: 'Copy all' })}
            </CopyButton>
            <Button onClick={() => saveText(everything, 'text')}>
              <Download aria-hidden />
              {t('ocr-save-all', { defaultValue: 'Save as text' })}
            </Button>
          </div>
        </ToolSection>
      )}

      <p className="t-meta">
        {t('ocr-privacy', {
          defaultValue: 'The reading happens in this browser with PaddleOCR, so nothing is uploaded. It needs a one-time download of 10 to 14 MB, or 24 MB for Japanese. Printed text works best.',
        })}
      </p>
    </ToolFrame>
  );
}

function OcrResultSection({ item, ocr }: { item: OcrItem; ocr: ReturnType<typeof useOcr> }) {
  const { t } = useTranslation('toolbox');
  const { id, file, status, stage, text } = item;
  const progress = stage && 'progress' in stage ? stage.progress : null;
  const doing =
    status === 'waiting'
      ? t('ocr-waiting', { defaultValue: 'Waiting' })
      : stage && 'downloaded' in stage
        ? t('ocr-downloading', { defaultValue: 'Downloading the text reader once ({{size}})', size: formatBytes(stage.downloaded) })
        : t('ocr-reading', { defaultValue: 'Reading the text' });

  return (
    <ToolSection title={file.name} action={<IconButton icon={X} label={t('ocr-remove', { defaultValue: 'Remove {{name}}', name: file.name })} onClick={() => ocr.remove(id)} />}>
      <div className="flex items-start gap-4">
        <Thumb blob={file} className="size-20" />
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          {(status === 'waiting' || status === 'reading') && (
            <>
              <p className="t-meta" role="status">
                {doing}
              </p>
              {status === 'reading' && <ProgressBar value={progress} label={doing} />}
            </>
          )}
          {status === 'failed' && <FieldError>{failureText(t, item.error)}</FieldError>}
          {(status === 'failed' || status === 'stopped') && (
            <div>
              <Button onClick={() => ocr.again([id])}>
                <RotateCcw aria-hidden />
                {t('ocr-again', { defaultValue: 'Read again' })}
              </Button>
            </div>
          )}
          {status === 'done' && (
            <p className="t-meta" role="status">
              {item.confidence === 0 && !text
                ? t('ocr-none', { defaultValue: 'No text was found. Try a sharper picture, or crop it to the text.' })
                : item.confidence < LOW_CONFIDENCE
                  ? t('ocr-unsure', { defaultValue: 'This was hard to read, so check it. A sharper picture or another language may do better.' })
                  : t('ocr-done', { defaultValue: 'Text found' })}
            </p>
          )}
        </div>
      </div>
      {status === 'done' && (item.confidence > 0 || text) && (
        <>
          <Textarea aria-label={t('ocr-text-of', { defaultValue: 'Text in {{name}}', name: file.name })} value={text} onChange={(e) => ocr.edit(id, e.target.value)} dir="auto" rows={8} autosize />
          <div className="flex flex-wrap items-center gap-3">
            <CopyButton variant="primary" value={text} disabled={!text}>
              {t('ocr-copy', { defaultValue: 'Copy text' })}
            </CopyButton>
            <Button onClick={() => saveText(text, file.name)} disabled={!text}>
              <Download aria-hidden />
              {t('ocr-save-all', { defaultValue: 'Save as text' })}
            </Button>
            {joinLines(text) !== text && (
              <Button onClick={() => ocr.edit(id, joinLines(text))}>
                <WrapText aria-hidden />
                {t('ocr-join', { defaultValue: 'Join lines' })}
              </Button>
            )}
          </div>
        </>
      )}
    </ToolSection>
  );
}
