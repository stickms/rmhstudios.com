import { useEffect } from 'react';
import { ScanText, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { LabeledSelect } from '@/components/toolbox/fields';
import { ProgressBar } from '@/components/toolbox/convert/ui/QueueList';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { OCR_LANGUAGES } from '@/lib/toolbox/ocr';
import type { EditedPage } from '@/lib/toolbox/pdf/edits';
import { failureText } from '../ocr/failure-text';
import { readKey, type PageFacts } from './facts';
import type { Pdf } from './use-pdf';

/** Over a page that is a picture: its words have to be read before they can be changed. Once one is read, the others are as they come into view. */
export function ReadNotice({ pdf, page, facts, near }: { pdf: Pdf; page: EditedPage; facts: PageFacts; near: boolean }) {
  const { t } = useTranslation('toolbox');
  const key = readKey(page);
  const state = pdf.reading.get(key);
  const read = pdf.session?.read.get(key);
  const needed = facts.scan && facts.lines.length === 0 && !read;
  const { readWords } = pdf;
  const idle = pdf.reading.size === 0;
  const follows = needed && near && idle && (pdf.session?.read.size ?? 0) > 0;
  useEffect(() => {
    if (follows) void readWords(page);
  }, [follows, readWords, page]);

  if (state && 'stage' in state) {
    const { stage } = state;
    const doing = 'downloaded' in stage ? t('ocr-downloading', { defaultValue: 'Downloading the text reader once ({{size}})', size: formatBytes(stage.downloaded) }) : t('ocr-reading', { defaultValue: 'Reading the text' });
    return (
      <div className="flex items-center gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-2">
          <p className="t-meta" role="status">
            {doing}
          </p>
          <ProgressBar value={'progress' in stage ? stage.progress : null} label={doing} />
        </div>
        <Button onClick={pdf.stopReading}>
          <Square aria-hidden />
          {t('fc-stop', { defaultValue: 'Stop' })}
        </Button>
      </div>
    );
  }
  if (read && read.length === 0) return <p className="t-meta">{t('pdf-read-none', { defaultValue: 'No words were found on this page.' })}</p>;
  if (!needed) {
    if (!facts.pictures || facts.scan || read) return null;
    return (
      <div>
        <Button size="sm" disabled={!idle} onClick={() => void readWords(page)}>
          <ScanText aria-hidden />
          {t('pdf-read-pictures', { defaultValue: 'Read pictures' })}
        </Button>
        {state && <FieldError>{failureText(t, state.failed)}</FieldError>}
      </div>
    );
  }
  return (
      <div className="flex flex-col gap-3 pb-2">
        <p className="t-body">{t('pdf-scan', { defaultValue: 'This page is a scan. Read its words to change them. That takes one download of 10 to 14 MB, and the page stays on this device.' })}</p>
        {state && <FieldError>{failureText(t, state.failed)}</FieldError>}
        <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-44">
            <LabeledSelect label={t('ocr-language', { defaultValue: 'Language of the text' })} value={pdf.language} onChange={pdf.setLanguage} options={OCR_LANGUAGES.map((l) => ({ value: l.code, label: l.name }))} />
          </div>
          <Button variant="primary" disabled={!idle && !state} onClick={() => void readWords(page)}>
            <ScanText aria-hidden />
            {t('pdf-read', { defaultValue: 'Read the words' })}
          </Button>
        </div>
      </div>
  );
}
