import type { TFunction } from 'i18next';
import type { OcrFailure } from './read-picture';

export function failureText(t: TFunction, reason: OcrFailure | undefined): string {
  switch (reason) {
    case 'connection':
      return t('ocr-err-connection', { ns: 'toolbox', defaultValue: 'The text reader could not be downloaded. Check the connection and try again.' });
    case 'outdated':
      return t('fc-err-outdated', { ns: 'toolbox', defaultValue: 'The site was updated while this page was open. Reload the page and add your files again.' });
    case 'memory':
      return t('ocr-err-memory', { ns: 'toolbox', defaultValue: 'The browser ran out of memory. Close other tabs, or try a smaller file.' });
    case 'locked':
      return t('ocr-err-locked', { ns: 'toolbox', defaultValue: 'This PDF needs a password. Save a copy without one and add that.' });
    case 'start':
      return t('ocr-err-start', { ns: 'toolbox', defaultValue: 'The text reader stopped. Try again, or use an up-to-date browser.' });
    default:
      return t('ocr-err-unreadable', { ns: 'toolbox', defaultValue: 'This file could not be opened. Try a PNG, a JPEG or a PDF.' });
  }
}
