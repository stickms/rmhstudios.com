/**
 * A standalone page of the solo game, for sharing a build outside the site. Built by `scripts/keelsong/preview.mjs`;
 * nothing on the site imports it.
 */
import { createRoot } from 'react-dom/client';
import i18next from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { motionStill } from '@/lib/core/motion-still';
import { KeelsongGame } from './ui/KeelsongGame';

const i18n = i18next.createInstance();
void i18n.use(initReactI18next).init({ lng: 'en', fallbackLng: 'en', resources: {}, interpolation: { escapeValue: false } });
const q = new URLSearchParams(location.search);
createRoot(document.getElementById('root')!).render(
  <I18nextProvider i18n={i18n}>
    <KeelsongGame
      quality={q.get('q') === 'low' ? 'low' : 'high'}
      still={motionStill()}
      onStage={(stage, input) => Object.assign(window, { __keelsong: { stage, input } })}
    />
  </I18nextProvider>,
);
