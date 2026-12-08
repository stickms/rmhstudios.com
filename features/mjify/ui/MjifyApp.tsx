import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { ACCEPTED_IMAGE_EXTENSIONS } from '../engine/constants';
import { Controls } from './Controls';
import { DrawControls } from './DrawControls';
import { GifDialog } from './GifDialog';
import { NewImageDialog } from './NewImageDialog';
import { ProgressRow } from './ProgressRow';
import { Stage } from './Stage';
import { useMjify } from './useMjify';

/** The idle-takeover preference lives with the storage module, which only loads on the client. */
function IdleSwitch() {
  const { t } = useTranslation('mjify');
  const [on, setOn] = useState(true);
  useEffect(() => {
    void import('../engine/storage').then((s) => setOn(s.readIdlePref() !== 'off'));
  }, []);
  const label = t('idle', { defaultValue: "MJify the site when I'm idle" });
  return (
    <span className="flex items-center gap-2">
      <Switch
        aria-labelledby="mjify-idle-label"
        checked={on}
        onCheckedChange={(next) => {
          setOn(next);
          void import('../engine/storage').then((s) => s.writeIdlePref(next ? 'on' : 'off'));
        }}
        data-testid="mjify-idle"
      />
      <Label id="mjify-idle-label">{label}</Label>
    </span>
  );
}

export default function MjifyApp() {
  const { t } = useTranslation('mjify');
  const mj = useMjify();
  const fileRef = useRef<HTMLInputElement | null>(null);
  const pickTarget = useRef<'source' | 'target'>('source');

  const pick = (target: 'source' | 'target') => {
    pickTarget.current = target;
    fileRef.current?.click();
  };

  const previousState = useRef(mj.state);
  useEffect(() => {
    const from = previousState.current;
    previousState.current = mj.state;
    if (from === mj.state) return;
    const focus = (testId: string) => document.querySelector<HTMLElement>(`[data-testid="${testId}"]`)?.focus();
    // One focus() per state change. Focus for a starting solve is set by the dialog's onCloseAutoFocus (Cancel, or
    // Radix restores it), not here, because the dialog's focus trap is still active when the state changes.
    if (mj.state === 'drawing') focus(`mjify-swatch-${mj.drawColor + 1}`);
    else if (from === 'drawing' && mj.state === 'ready') focus('mjify-draw');
    else if (from === 'solving' && mj.state === 'ready') {
      const active = document.activeElement;
      if (!active || active === document.body) focus('mjify-new');
    }
    // Only a state change moves focus; the colour is read as it is at that moment.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mj.state]);

  const solving = mj.state === 'solving';
  const drawing = mj.state === 'drawing';

  return (
    <PageLayout
      title={t('title', { defaultValue: 'MJify' })}
      description={t('description', { defaultValue: 'Turn any image into Marlon Jack.' })}
      headerRight={<IdleSwitch />}
    >
      {/* The stage and its controls sit side by side where the column has room for both (a container query, so it
          follows the site column, not the window); a narrower column stacks the controls under the stage. */}
      <div className="@container">
        <div className="grid gap-6 @xl:grid-cols-[minmax(0,1fr)_15rem] @xl:items-start">
          <div className="flex min-w-0 flex-col gap-4">
            <Stage mj={mj} onDropFile={(file) => void mj.chooseFile(file, 'source')} />
            {solving ? (
              <ProgressRow
                label={
                  mj.solve.started
                    ? t('solving.processing', { defaultValue: 'Processing…' })
                    : t('solving.preparing', { defaultValue: 'Preparing…' })
                }
                percent={mj.solve.percent}
                cancelLabel={t('cancel', { defaultValue: 'Cancel' })}
                onCancel={mj.cancelJob}
                testId="mjify-progress"
              />
            ) : null}
          </div>
          <div className="min-w-0">
            {drawing ? (
              <DrawControls
                color={mj.drawColor}
                onColor={mj.setDrawColor}
                onReset={mj.resetDraw}
                onBack={mj.backFromDraw}
              />
            ) : (
              <Controls mj={mj} onNewImage={() => (mj.hasLastImage ? mj.openDialog() : pick('source'))} />
            )}
          </div>
        </div>
      </div>

      <Input
        ref={fileRef}
        type="file"
        accept={ACCEPTED_IMAGE_EXTENSIONS}
        className="sr-only"
        tabIndex={-1}
        aria-label={t('file', { defaultValue: 'Choose an image' })}
        data-testid="mjify-file"
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) void mj.chooseFile(file, pickTarget.current);
        }}
      />

      {mj.engine && mj.draft ? (
        <NewImageDialog
          key={mj.dialogKey}
          open={mj.dialogOpen}
          engine={mj.engine}
          draft={mj.draft}
          error={mj.imageError}
          onChange={(update) => mj.setDraft((d) => (d ? update(d) : d))}
          onPickFile={pick}
          onStart={() => void mj.startSolve()}
          onClose={mj.closeDialog}
          // Focus once the dialog has closed: Cancel if a solve is running, else "MJify an image" if enabled, else the
          // default restore. (A dialog opened by dropping a file has no opener, so that left focus on the body.)
          onCloseFocus={() => {
            const cancel = document.querySelector<HTMLElement>('[data-testid="mjify-cancel"]');
            if (cancel) {
              cancel.focus();
              return true;
            }
            const fresh = document.querySelector<HTMLButtonElement>('[data-testid="mjify-new"]');
            if (fresh && !fresh.disabled) {
              fresh.focus();
              return true;
            }
            return false;
          }}
        />
      ) : null}
      <GifDialog open={mj.state === 'recording'} frames={mj.gif.frames} total={mj.gif.total} onCancel={mj.cancelJob} />
    </PageLayout>
  );
}
