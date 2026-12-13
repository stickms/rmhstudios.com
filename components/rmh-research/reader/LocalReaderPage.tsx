/**
 * Open a PDF from this device in the same reader. The file is read by the browser and never sent anywhere: there is
 * no upload, so it works for a paper behind a paywall the reader has access to, or a draft that is not public.
 */
import { useRef, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Trail } from '../chrome';
import { UploadIcon } from '../icons';
import type { PdfSource } from './pdfjs';
import { usePdfViewer } from './useViewer';


/** 200 MB: past this a browser tab may run out of memory holding the file. */
const MAX_BYTES = 200 * 1024 * 1024;

export default function LocalReaderPage() {
  const { t } = useTranslation('c-rmh-research');
  const [file, setFile] = useState<{ name: string; source: PdfSource } | null>(null);
  const [over, setOver] = useState(false);
  const [problem, setProblem] = useState('');
  // The viewer's chunk loads while the reader picks a file, so it opens at once.
  const { Viewer, failed: viewerFailed, retry: retryViewer } = usePdfViewer();
  const input = useRef<HTMLInputElement>(null);

  const take = async (f: File | undefined) => {
    setProblem('');
    if (!f) return;
    if (f.size > MAX_BYTES) {
      setProblem(t('rr-rd-local-large', { defaultValue: 'That file is over 200 MB, more than a browser tab can hold comfortably.' }));
      return;
    }
    const data = new Uint8Array(await f.arrayBuffer());
    // %PDF- in the first kilobyte, the same test the server applies.
    const head = new TextDecoder('latin1').decode(data.subarray(0, 1024));
    if (!head.includes('%PDF-')) {
      setProblem(t('rr-rd-local-not-pdf', { defaultValue: 'That file is not a PDF.' }));
      return;
    }
    setFile({ name: f.name, source: { kind: 'file', data } });
  };

  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    setOver(false);
    void take(e.dataTransfer.files[0]);
  };

  if (file) {
    return (
      <>
        <header className="rd-head">
          <div className="rr-wrap">
            <Trail steps={[{ label: t('rr-rd-local-crumb', { defaultValue: 'Your PDF' }) }]} />
            <div className="rd-head-row">
              <h1 className="rd-title">{file.name}</h1>
              <button type="button" className="rr-btn rr-btn--sm" onClick={() => setFile(null)}>
                {t('rr-rd-local-another', { defaultValue: 'Open another' })}
              </button>
            </div>
            <p className="rd-meta">{t('rr-rd-local-private', { defaultValue: 'Read in your browser. The file has not left this device.' })}</p>
          </div>
        </header>
        {Viewer ? (
          <Viewer
            source={file.source}
            title={file.name}
            onFailure={() => {
              setFile(null);
              setProblem(t('rr-rd-local-broken', { defaultValue: 'The reader could not open that PDF. It may be damaged or locked with a password.' }));
            }}
          />
        ) : (
          <div className="rd">
            <div className="rd-loading" role="status">
              <span className="rd-sheet rd-sheet--ghost" />
              <p className="rr-label">
                {viewerFailed
                  ? t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })
                  : t('rr-rd-opening', { defaultValue: 'Opening the PDF…' })}
              </p>
              {viewerFailed ? (
                <button type="button" className="rr-btn rr-btn--sm" onClick={retryViewer}>
                  {t('rr-retry', { defaultValue: 'Try again' })}
                </button>
              ) : null}
            </div>
          </div>
        )}
      </>
    );
  }

  return (
    <div className="rr-wrap">
      <header className="rr-pagehead">
        <Trail steps={[{ label: t('rr-rd-local-crumb', { defaultValue: 'Your PDF' }) }]} />
        <h1 className="rr-h1">{t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' })}</h1>
        <p className="rr-lede">
          {t('rr-rd-local-lede', {
            defaultValue:
              'Open a paper from this device in the reader: find in the text, the contents, zoom, dimmed pages for night reading. The file stays in your browser and is never uploaded.',
          })}
        </p>
      </header>
      <div
        className="rd-drop"
        data-over={over ? 'true' : undefined}
        onDragOver={(e) => {
          e.preventDefault();
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={onDrop}
      >
        <span className="rd-drop-mark" aria-hidden="true">
          p.
        </span>
        <p className="rd-drop-title">{t('rr-rd-local-drop', { defaultValue: 'Drop a PDF here' })}</p>
        <input
          ref={input}
          id="rd-file"
          className="rd-drop-input"
          type="file"
          accept="application/pdf,.pdf"
          onChange={(e) => void take(e.target.files?.[0])}
        />
        <label htmlFor="rd-file" className="rr-btn rr-btn--primary rr-btn--lg">
          <UploadIcon />
          {t('rr-rd-local-choose', { defaultValue: 'Choose a file' })}
        </label>
        <p className="rr-status" role="alert">
          {problem}
        </p>
      </div>
    </div>
  );
}
