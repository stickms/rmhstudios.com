/**
 * The lists and drawings the Rust pages take from the React app's own modules, so that each has one source. `bridge.ts`
 * puts them in `web-rs.json`; a page names the one it is drawn from (`Page::data`).
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { CREDIT_KINDS, licencePage } from '@/components/credits/credit-types';
import { CREDIT_RECORDS, CREDIT_ROWS } from '@/components/credits/credits.gen';
import { SERVICES, VENTURES } from '@/components/hubs/identities';
import { Scene } from '@/components/hubs/scenes';
import { Thing } from '@/components/hubs/things';
import { Wordmark, WordmarkSprite } from '@/components/hubs/Wordmark';
import { DEVELOPER_DOCS_URL } from '@/lib/docs-site';
import { LOCALES } from '@/lib/i18n/config';

const draw = renderToStaticMarkup;

/** /credits: the rows by kind, each with its licence's page, and every count as each language writes it. */
function credits() {
  const rows = CREDIT_ROWS.map(({ k, n, a, l, lu, u }) => ({ k, n, a, l, u, lu: licencePage({ l, lu }) }));
  const kinds = CREDIT_KINDS.map((kind) => ({ kind, rows: rows.filter((row) => row.k === kind) })).filter(
    (group) => group.rows.length > 0,
  );
  const totals = [rows.length, ...kinds.map((group) => group.rows.length)];
  const numbers = Object.fromEntries(
    LOCALES.map((locale) => [locale, totals.map((n) => new Intl.NumberFormat(locale).format(n))]),
  );
  return { kinds, records: CREDIT_RECORDS, numbers };
}

const wordmarks = (entries: typeof SERVICES | typeof VENTURES) =>
  entries.map(({ id, chip, href, name }) => ({
    id,
    chip,
    href,
    name,
    wordmark: draw(createElement(Wordmark, { chip, name })),
  }));

export function pageData() {
  return {
    credits: credits(),
    developer: { docs: DEVELOPER_DOCS_URL },
    services: {
      sprite: draw(createElement(WordmarkSprite, { chips: SERVICES.map((s) => s.chip) })),
      entries: wordmarks(SERVICES).map((entry) => ({
        ...entry,
        art: draw(createElement(Thing, { id: entry.id as (typeof SERVICES)[number]['id'] })),
      })),
    },
    ventures: {
      sprite: draw(createElement(WordmarkSprite, { chips: VENTURES.map((v) => v.chip) })),
      entries: wordmarks(VENTURES).map((entry) => ({
        ...entry,
        art: draw(createElement(Scene, { id: entry.id as (typeof VENTURES)[number]['id'] })),
      })),
    },
  };
}
