import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { filesFromClipboard, filesFromPaste, pasteButtonHelps } from '@/lib/toolbox/clipboard-files';

/** Takes files pasted anywhere on the page. A paste of text into a text field stays with the field. */
export function useFilePaste(onFiles: (files: File[]) => void, enabled = true): void {
  const latest = useRef(onFiles);
  useEffect(() => {
    latest.current = onFiles;
  });
  useEffect(() => {
    if (!enabled) return;
    const onPaste = (event: ClipboardEvent) => {
      if (event.defaultPrevented) return;
      const files = filesFromPaste(event.clipboardData, event.target as HTMLElement | null);
      if (files.length === 0) return;
      event.preventDefault();
      latest.current(files);
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [enabled]);
}

export interface PasteButton {
  shown: boolean;
  paste: () => Promise<void>;
}

/**
 * Pasting with a button, for a phone or tablet, which has no Ctrl+V. `shown` is false where a keyboard is the usual way
 * in, where the browser cannot read the clipboard, and where the tool takes nothing a browser would hand over.
 */
export function usePasteButton(onFiles: (files: File[]) => void, accept?: string): PasteButton {
  const { t } = useTranslation('toolbox');
  // The server cannot know what this device has, so the button comes after the first paint.
  const [touch, setTouch] = useState(false);
  useEffect(() => {
    setTouch(typeof navigator.clipboard?.read === 'function' && window.matchMedia('(pointer: coarse)').matches);
  }, []);

  const paste = async () => {
    let files: File[];
    try {
      files = await filesFromClipboard(await navigator.clipboard.read());
    } catch {
      toast.error(t('paste-blocked', { defaultValue: 'The clipboard could not be read. Allow pasting when the browser asks, or choose a file.' }));
      return;
    }
    if (files.length > 0) onFiles(files);
    else toast.error(t('paste-empty', { defaultValue: 'There is no picture on the clipboard. Copy one and try again.' }));
  };
  return { shown: touch && pasteButtonHelps(accept), paste };
}
