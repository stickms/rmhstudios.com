import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readJson, writeJson } from '@/lib/core/persist';
import { isOcrLanguage, languageForLocale, type OcrLanguage } from '@/lib/toolbox/ocr';

const LANGUAGE_KEY = 'rmh-ocr-language';

/** The language read, kept on the device once it is chosen, and the site's own language until then. */
export function useOcrLanguage(): [OcrLanguage, (next: OcrLanguage) => void] {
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
