/**
 * Open a PDF from this device in the same reader (FINAL.md section 8.8, "Local reader"). The file is read by the
 * browser and never sent anywhere: there is no upload, so it works for a paper behind a paywall the reader has access
 * to, or a draft that is not public. Before a file: a placard and a rectangle that takes a file by its button or by a
 * drop. With a file open: the reader of the paper's sheet, without Cite and Keep, with the key passages as a fold.
 */
import { useRef, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Act } from '../paper/controls';
import { Failed, Loading } from '../paper/lists';
import { SheetBody, SheetRecord } from '../paper/Sheet';
import type { PdfSource } from './pdfjs';
import { usePdfViewer } from './useViewer';
import PassagesPanel from './PassagesPanel';

/** 200 MB: past this a browser tab may run out of memory holding the file. */
const MAX_BYTES = 200 * 1024 * 1024;

export default function LocalReaderPage() {
  const { t } = useTranslation('c-rmh-research');
  const [file, setFile] = useState<{ name: string; key: string; source: PdfSource } | null>(null);
  const [over, setOver] = useState(false);
  const [problem, setProblem] = useState('');
  const [passages, setPassages] = useState(false);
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
    const placard = (
      <SheetRecord
        kind={t('pp-rd-kind-reader', { defaultValue: 'Reader' })}
        title={<bdi dir="auto">{file.name}</bdi>}
        lines={[t('rr-rd-local-private', { defaultValue: 'Read in your browser. The file has not left this device.' })]}
      />
    );
    const another = <Act onClick={() => setFile(null)}>{t('rr-rd-local-another', { defaultValue: 'Open another' })}</Act>;
    return (
      <SheetBody>
        {Viewer ? (
          <Viewer
            source={file.source}
            title={file.name}
            intro={placard}
            lead={<span className="rd-lead">{<bdi dir="auto">{file.name}</bdi>}</span>}
            trail={another}
            folds={(api) => (
              <details className="rd-fold" id="rd-fold-passages" open={passages} onToggle={(e) => setPassages(e.currentTarget.open)}>
                <summary className="rd-fold-summary">{t('rr-ps-title', { defaultValue: 'Key passages' })}</summary>
                <div className="rd-fold-body">
                  <PassagesPanel
                    api={api}
                    paperKey={file.key}
                    local
                    quoteSource={(n) => t('rr-ps-local-source', { defaultValue: '{{name}}, p. {{n}}', name: file.name, n })}
                  />
                </div>
              </details>
            )}
            onFailure={() => {
              setFile(null);
              setProblem(t('rr-rd-local-broken', { defaultValue: 'The reader could not open that PDF. It may be damaged or locked with a password.' }));
            }}
          />
        ) : (
          <div className="rd">
            {placard}
            <div className="rd-state">
              {viewerFailed ? (
                <Failed onRetry={retryViewer}>{t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })}</Failed>
              ) : (
                <Loading lines={4} label={t('pp-rd-opening', { defaultValue: 'Opening the PDF' })} />
              )}
            </div>
          </div>
        )}
      </SheetBody>
    );
  }

  return (
    <SheetBody>
      <div className="rd">
        <SheetRecord
          kind={t('pp-rd-kind-reader', { defaultValue: 'Reader' })}
          title={t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' })}
          lines={[t('pp-rd-local-line', { defaultValue: 'The file stays on this device.' })]}
        />
        <div
          className="rd-drop"
          data-over={over ? '' : undefined}
          onDragOver={(e) => {
            e.preventDefault();
            setOver(true);
          }}
          onDragLeave={() => setOver(false)}
          onDrop={onDrop}
        >
          <input
            ref={input}
            className="pp-vh"
            type="file"
            accept="application/pdf,.pdf"
            tabIndex={-1}
            aria-hidden="true"
            onChange={(e) => void take(e.target.files?.[0])}
          />
          <Act primary onClick={() => input.current?.click()}>
            {t('rr-rdk-open-pdf', { defaultValue: 'Open a PDF' })}
          </Act>
          <p className="rd-drop-hint">
            {over ? t('rr-rdk-drop-now', { defaultValue: 'Let go to open it.' }) : t('pp-rd-or-drop', { defaultValue: 'or drop one here' })}
          </p>
        </div>
        <div className="rd-problem" aria-live="polite">
          {problem ? <Failed>{problem}</Failed> : null}
        </div>
      </div>
    </SheetBody>
  );
}
