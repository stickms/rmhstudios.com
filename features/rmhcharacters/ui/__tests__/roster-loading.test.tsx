/**
 * The roster while the account's characters load, rendered to markup as the server sends it (the route is no longer
 * ClientOnly): the title, intro and buttons are real, the buttons that write to the roster wait, and the list is
 * skeleton rows with a status, never "No characters yet".
 */
import i18next from 'i18next';
import { I18nextProvider } from 'react-i18next';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ConfirmProvider } from '@/components/ui/confirm-dialog';
import { Roster } from '../Roster';

const i18n = i18next.createInstance();
await i18n.init({ lng: 'en', fallbackLng: 'en', resources: {}, interpolation: { escapeValue: false } });
const html = renderToStaticMarkup(
  <I18nextProvider i18n={i18n}>
    <ConfirmProvider>
      <Roster loading onOpen={() => undefined} />
    </ConfirmProvider>
  </I18nextProvider>,
);

describe('Roster loading', () => {
  it('draws the header and its buttons', () => {
    expect(html).toContain('RMH Dungeons &amp; Finders');
    expect(html).toContain('New D&amp;D 5e character');
    expect(html).toContain('Parties');
    expect(html).toContain('Exit');
  });

  it('shows skeleton rows with a status instead of the empty state', () => {
    expect(html).toContain('role="status"');
    expect(html).toContain('Loading your characters…');
    expect(html).toContain('data-slot="skeleton"');
    expect(html).not.toContain('No characters yet');
  });
});
