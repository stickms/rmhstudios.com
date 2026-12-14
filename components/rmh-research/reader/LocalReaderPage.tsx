/**
 * Open a PDF from this device in the same reader (FINAL.md section 8.8, "Local reader"). The file is read by the
 * browser and never sent anywhere: there is no upload, so it works for a paper behind a paywall the reader has access
 * to, or a draft that is not public. The drop zone is drawn as an empty sheet with its judgement bar, and is also the
 * button. The open file gets the same desk; its dock holds the page field and Key passages, which opens the panel's
 * sheet on a phone, where the rail is not drawn.
 */
import { useRef, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { KindMark } from '../notation';
import { Plate } from '../Plate';
import { ReaderNot } from './not';
import type { PdfSource } from './pdfjs';
import { usePdfViewer } from './useViewer';
import PassagesPanel from './PassagesPanel';
import { PaperSign } from './signs';

/** 200 MB: past this a browser tab may run out of memory holding the file. */
const MAX_BYTES = 200 * 1024 * 1024;

export default function LocalReaderPage() {
  const { t } = useTranslation('c-rmh-research');
  const [file, setFile] = useState<{ name: string; key: string; source: PdfSource } | null>(null);
  const [over, setOver] = useState(false);
  const [problem, setProblem] = useState('');
  // Bumped by the dock's Key passages: the viewer shows its aside in the rail when it is drawn, otherwise in a sheet.
  const [asideRequest, setAsideRequest] = useState(0);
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
    // the passages found are held by name, size and date for the session; the file itself is never sent anywhere
    setFile({ name: f.name, key: `file:${f.name}:${f.size}:${f.lastModified}`, source: { kind: 'file', data } });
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
          <div className="rr-wrap rd-head-in">
            <span className="rd-back">
              <span className="rr-tee rr-tee--sm" aria-hidden="true" />
              {t('rr-rd-local-crumb', { defaultValue: 'Your PDF' })}
            </span>
            <div className="rd-head-title">
              <h1 className="rd-title">
                <bdi dir="auto">{file.name}</bdi>
              </h1>
              <p className="rd-meta">{t('rr-rd-local-private', { defaultValue: 'Read in your browser. The file has not left this device.' })}</p>
            </div>
            <div className="rd-head-acts">
              <button type="button" className="rr-btn rr-btn--sm" onClick={() => setFile(null)}>
                {t('rr-rd-local-another', { defaultValue: 'Open another' })}
              </button>
            </div>
          </div>
        </header>
        {Viewer ? (
          <Viewer
            source={file.source}
            title={file.name}
            asideLabel={t('rr-ps-title', { defaultValue: 'Key passages' })}
            aside={(api) => (
              <PassagesPanel
                api={api}
                paperKey={file.key}
                local
                headingLevel={2}
                quoteSource={(n) => t('rr-ps-local-source', { defaultValue: '{{name}}, p. {{n}}', name: file.name, n })}
              />
            )}
            citeRequest={asideRequest}
            dock={
              <button type="button" onClick={() => setAsideRequest((n) => n + 1)}>
                <PaperSign />
                {t('rr-ps-title', { defaultValue: 'Key passages' })}
              </button>
            }
            onFailure={() => {
              setFile(null);
              setProblem(t('rr-rd-local-broken', { defaultValue: 'The reader could not open that PDF. It may be damaged or locked with a password.' }));
            }}
          />
        ) : viewerFailed ? (
          <ReaderNot
            alert
            actions={
              <button type="button" className="rr-btn rr-btn--primary" onClick={retryViewer}>
                {t('rr-retry', { defaultValue: 'Try again' })}
              </button>
            }
          >
            {t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })}
          </ReaderNot>
        ) : (
          <div className="rd">
            <div className="rd-loading" role="status">
              <span className="rd-sheet rd-sheet--ghost" />
              <p className="rr-label">{t('rr-rd-opening', { defaultValue: 'Opening the PDF…' })}</p>
            </div>
          </div>
        )}
      </>
    );
  }

  return (
    <div className="rr-wrap rd-local">
      <header className="rd-local-head">
        <KindMark kind="object" detail={t('rr-rdk-local-kind', { defaultValue: 'a PDF from this device' })} />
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
        <input
          ref={input}
          id="rd-file"
          className="rd-drop-input"
          type="file"
          accept="application/pdf,.pdf"
          onChange={(e) => void take(e.target.files?.[0])}
        />
        <label htmlFor="rd-file" className="rd-drop-sheet">
          <span className="rd-drop-bar" aria-hidden="true" />
          <span className="rd-drop-title">{t('rr-rdk-open-pdf', { defaultValue: 'Open a PDF' })}</span>
          <span className="rd-drop-hint">
            {over ? t('rr-rdk-drop-now', { defaultValue: 'Let go to open it.' }) : t('rr-rd-local-drop', { defaultValue: 'Drop a PDF here' })}
          </span>
        </label>
      </div>
      <div className="rd-local-problem" role="alert">
        {problem ? (
          <p className="rd-gone-line">
            <span className="rd-gone-mark" aria-hidden="true">
              <span className="rd-gone-stroke" />
              <span className="rr-tick" />
            </span>
            <span>{problem}</span>
          </p>
        ) : null}
      </div>
      <Plate placement="reader" className="rd-plate" />
    </div>
  );
}
