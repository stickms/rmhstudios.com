import type { ReactNode } from 'react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { Act, ActLine } from '@/components/rmh-research/paper/controls';
import { Record as DetailList, Row, Rows, Table } from '@/components/rmh-research/paper/lists';
import { Part, SheetBody, SheetRecord } from '@/components/rmh-research/paper/Sheet';
import { ContentsAct, ContentsPart } from '@/components/rmh-research/ReportContents';

/**
 * /rmh-research/reports/feature-leak — "Feature Leak: The True Origins of X".
 *
 * An RMH Research report on the paper kit (plan 5.14): a placard, then the report's own parts, each named in the
 * margin. Its five facts are a numbered list, the ship-date ledger a table, the evidence records, the nine departures
 * rows, and the map of the two offices a figure in ink. It was the standalone /covid page, which redirects here.
 *
 * MAINTAINERS: everything on this page is fiction, in the same in-universe register as /rmh-capital and /rmh-pmc — the
 * office, the case number, the exhibits, the ledger dates and the nine departures were written for the bit. It is played
 * entirely straight by editorial choice: the parody notice, the disclosure FAQ and the footer disclaimer were removed on
 * request. Keep the one hard rule that remains — no real person is ever named or depicted here (docs/people.md §4).
 * The words are the page's own and are not to be rewritten when it is redrawn.
 *
 * Design: `components/rmh-research/pages/leak.css`, prefix `pp-leak-`, on the paper's tokens.
 */

/* ── The map plate. City blocks + a river, drawn deterministically so the
   server and client markup match exactly; labels are HTML chips on top so
   they stay legible at any width. ─────────────────────────────────────────── */
const BLOCKS: { x: number; y: number; w: number; h: number; o: number }[] = (() => {
  const out: { x: number; y: number; w: number; h: number; o: number }[] = [];
  // Fixed-seed LCG rather than Math.random: the SVG is generated at module
  // scope and rendered on the server, so it has to come out identical on the
  // client or hydration mismatches.
  let seed = 20260417;
  const rnd = () => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return seed / 2147483648;
  };
  // A coarse grid with gaps, jitter and varied footprints reads as a city;
  // a uniform grid reads as a checkerboard. Extends past the viewBox because
  // the whole group is rotated off-axis.
  for (let col = -2; col < 20; col++) {
    for (let row = -2; row < 12; row++) {
      if (rnd() < 0.2) continue; // vacant lot
      const wide = rnd() < 0.18;
      const w = wide ? 110 + rnd() * 80 : 34 + rnd() * 62;
      const h = 24 + rnd() * 66;
      out.push({
        x: col * 96 + rnd() * 22,
        y: row * 78 + rnd() * 20,
        w,
        h,
        o: 0.04 + rnd() * 0.2,
      });
    }
  }
  return out;
})();

function MapPlate() {
  return (
    <svg className="pp-leak-map" viewBox="0 0 1600 720" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <rect className="pp-leak-map-ground" width="1600" height="720" />
      {/* the water */}
      <path className="pp-leak-map-water" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760 L1600 760 L1600 -40 Z" />
      <path className="pp-leak-map-shore" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760" />
      {/* blocks — rotated a few degrees so the street grid isn't axis-aligned */}
      <g className="pp-leak-map-blocks" transform="rotate(-7 800 360)">
        {BLOCKS.map((b, i) => (
          <rect key={i} x={b.x} y={b.y} width={b.w} height={b.h} opacity={b.o} />
        ))}
      </g>
      {/* the connector between the two sites */}
      <line className="pp-leak-map-route" x1="416" y1="173" x2="1120" y2="533" />
      <circle className="pp-leak-map-pin" cx="416" cy="173" r="15" />
      <circle className="pp-leak-map-pin" cx="1120" cy="533" r="15" />
    </svg>
  );
}

/* ── Content ───────────────────────────────────────────────────────────────── */

type T = TFunction<'c-rmh-research'>;

function getFigures(t: T): { figure: string; label: string }[] {
  return [
    { figure: '01', label: t('lk-fig-1', { ns: 'c-rmh-research', defaultValue: 'index case, one departing engineer, one Thursday afternoon' }) },
    { figure: '17', label: t('lk-fig-2', { ns: 'c-rmh-research', defaultValue: 'RMH features that surfaced on a rival platform within nine months' }) },
    { figure: '09', label: t('lk-fig-3', { ns: 'c-rmh-research', defaultValue: 'staff who left for a company that had never heard of us' }) },
    { figure: '00', label: t('lk-fig-4', { ns: 'c-rmh-research', defaultValue: 'citations, credits, or thank-you notes received to date' }) },
  ];
}

/* The five numbered claims, in the clipped register of the page being
   parodied: one assertion each, emphasis in italics. A sentence around its emphasis is three keys. */
function getCase(t: T): ReactNode[] {
  return [
    <>
      {t('lk-case-1a', { ns: 'c-rmh-research', defaultValue: 'The product possesses a design characteristic that is' })}{' '}
      <em>{t('lk-case-1b', { ns: 'c-rmh-research', defaultValue: 'not found in nature' })}</em>
      {t('lk-case-1c', { ns: 'c-rmh-research', defaultValue: ', a three-degree card rake that no team has ever arrived at on its own.' })}
    </>,
    <>
      {t('lk-case-2a', { ns: 'c-rmh-research', defaultValue: 'Data shows that all seventeen affected features stem from' })}{' '}
      <em>{t('lk-case-2b', { ns: 'c-rmh-research', defaultValue: 'a single introduction into their codebase' })}</em>
      {t('lk-case-2c', { ns: 'c-rmh-research', defaultValue: '. This runs contrary to previous copycat episodes, where there were multiple spillover events.' })}
    </>,
    <>
      <em>{t('lk-case-3a', { ns: 'c-rmh-research', defaultValue: 'San Francisco is home to the industry’s foremost engagement laboratory' })}</em>
      {t('lk-case-3b', { ns: 'c-rmh-research',
        defaultValue: ', which has a history of conducting gain-of-function retention research at inadequate design-safety levels.',
      })}
    </>,
    <>
      {t('lk-case-4a', { ns: 'c-rmh-research', defaultValue: 'Engineers at that laboratory were' })}{' '}
      <em>{t('lk-case-4b', { ns: 'c-rmh-research', defaultValue: 'shipping RMH-like symptoms in the autumn of last year' })}</em>
      {t('lk-case-4c', { ns: 'c-rmh-research', defaultValue: ', months before any of it was announced.' })}
    </>,
    <>
      {t('lk-case-5a', { ns: 'c-rmh-research', defaultValue: 'By nearly all measures of design, if there were evidence of independent origin' })}{' '}
      <em>{t('lk-case-5b', { ns: 'c-rmh-research', defaultValue: 'it would have already surfaced' })}</em>
      {t('lk-case-5c', { ns: 'c-rmh-research', defaultValue: '. But it hasn’t.' })}
    </>,
  ];
}

interface Beat {
  day: string;
  title: string;
  body: string;
}

function getChronology(t: T): Beat[] {
  return [
    {
      day: t('lk-chron-1-day', { ns: 'c-rmh-research', defaultValue: 'Day 0' }),
      title: t('lk-chron-1-title', { ns: 'c-rmh-research', defaultValue: 'Index case' }),
      body: t('lk-chron-1-body', { ns: 'c-rmh-research',
        defaultValue:
          'A senior front-end engineer on the radial shell team accepts an offer from a company that, at the time, did not have a design system. We wished them well. We still do. We simply also kept a calendar.',
      }),
    },
    {
      day: t('lk-chron-2-day', { ns: 'c-rmh-research', defaultValue: 'Day 1 – 89' }),
      title: t('lk-chron-2-title', { ns: 'c-rmh-research', defaultValue: 'Incubation' }),
      body: t('lk-chron-2-body', { ns: 'c-rmh-research',
        defaultValue:
          'No outward symptoms. Two commits to a private repository named north-star-v2, a name chosen by somebody who has never had to explain a name to a court.',
      }),
    },
    {
      day: t('lk-chron-3-day', { ns: 'c-rmh-research', defaultValue: 'Day 90' }),
      title: t('lk-chron-3-title', { ns: 'c-rmh-research', defaultValue: 'First symptoms' }),
      body: t('lk-chron-3-body', { ns: 'c-rmh-research',
        defaultValue:
          'A rounded corner appears where a square corner had been for eleven years. Nobody on their design team claims it. Nobody on ours is surprised.',
      }),
    },
    {
      day: t('lk-chron-4-day', { ns: 'c-rmh-research', defaultValue: 'Day 140' }),
      title: t('lk-chron-4-title', { ns: 'c-rmh-research', defaultValue: 'Community spread' }),
      body: t('lk-chron-4-body', { ns: 'c-rmh-research',
        defaultValue:
          'Four more engineers depart inside six weeks, three of them to the same floor of the same building. Recruiters call this “the market”. We call it the market, on our floor, holding our floor plan.',
      }),
    },
    {
      day: t('lk-chron-5-day', { ns: 'c-rmh-research', defaultValue: 'Day 210' }),
      title: t('lk-chron-5-title', { ns: 'c-rmh-research', defaultValue: 'Sustained transmission' }),
      body: t('lk-chron-5-body', { ns: 'c-rmh-research',
        defaultValue:
          'The radial hub ships under a different name with a different easing curve. It has the same defect, a one-frame flash on first open that only occurs if you copied the animation instead of writing it.',
      }),
    },
    {
      day: t('lk-chron-6-day', { ns: 'c-rmh-research', defaultValue: 'Day 400' }),
      title: t('lk-chron-6-title', { ns: 'c-rmh-research', defaultValue: 'Endemic' }),
      body: t('lk-chron-6-body', { ns: 'c-rmh-research',
        defaultValue:
          'Their onboarding now teaches our gestures to people who have never heard of us. That is the clinical definition of endemic. It is also the commercial definition of losing.',
      }),
    },
  ];
}

interface LedgerRow {
  feature: string;
  ours: string;
  theirs: string;
  gap: string;
  flag?: boolean;
}

function getLedger(t: T): LedgerRow[] {
  return [
    {
      feature: t('lk-led-1-feature', { ns: 'c-rmh-research', defaultValue: 'Radial navigation hub' }),
      ours: t('lk-led-1-ours', { ns: 'c-rmh-research', defaultValue: 'Mar 2024' }),
      theirs: t('lk-led-1-theirs', { ns: 'c-rmh-research', defaultValue: 'Nov 2024' }),
      gap: t('lk-led-1-gap', { ns: 'c-rmh-research', defaultValue: '8 months' }),
    },
    {
      feature: t('lk-led-2-feature', { ns: 'c-rmh-research', defaultValue: 'Card-wheel timeline' }),
      ours: t('lk-led-2-ours', { ns: 'c-rmh-research', defaultValue: 'Jun 2024' }),
      theirs: t('lk-led-2-theirs', { ns: 'c-rmh-research', defaultValue: 'Feb 2025' }),
      gap: t('lk-led-2-gap', { ns: 'c-rmh-research', defaultValue: '8 months' }),
    },
    {
      feature: t('lk-led-3-feature', { ns: 'c-rmh-research', defaultValue: 'Coin economy with tipping' }),
      ours: t('lk-led-3-ours', { ns: 'c-rmh-research', defaultValue: 'Sep 2023' }),
      theirs: t('lk-led-3-theirs', { ns: 'c-rmh-research', defaultValue: 'Aug 2025' }),
      gap: t('lk-led-3-gap', { ns: 'c-rmh-research', defaultValue: '23 months' }),
    },
    {
      feature: t('lk-led-4-feature', { ns: 'c-rmh-research', defaultValue: 'Long-form composer' }),
      ours: t('lk-led-4-ours', { ns: 'c-rmh-research', defaultValue: 'Jan 2024' }),
      theirs: t('lk-led-4-theirs', { ns: 'c-rmh-research', defaultValue: 'Jun 2024' }),
      gap: t('lk-led-4-gap', { ns: 'c-rmh-research', defaultValue: '5 months' }),
    },
    {
      feature: t('lk-led-5-feature', { ns: 'c-rmh-research', defaultValue: 'Passkey-first sign-in' }),
      ours: t('lk-led-5-ours', { ns: 'c-rmh-research', defaultValue: 'Feb 2025' }),
      theirs: t('lk-led-5-theirs', { ns: 'c-rmh-research', defaultValue: 'Oct 2025' }),
      gap: t('lk-led-5-gap', { ns: 'c-rmh-research', defaultValue: '8 months' }),
    },
    {
      feature: t('lk-led-6-feature', { ns: 'c-rmh-research', defaultValue: 'Per-community theming' }),
      ours: t('lk-led-6-ours', { ns: 'c-rmh-research', defaultValue: 'Nov 2024' }),
      theirs: t('lk-led-6-theirs', { ns: 'c-rmh-research', defaultValue: 'Jul 2025' }),
      gap: t('lk-led-6-gap', { ns: 'c-rmh-research', defaultValue: '8 months' }),
    },
    {
      feature: t('lk-led-7-feature', { ns: 'c-rmh-research', defaultValue: 'Off-by-one in the character counter' }),
      ours: t('lk-led-7-ours', { ns: 'c-rmh-research', defaultValue: 'Apr 2024' }),
      theirs: t('lk-led-7-theirs', { ns: 'c-rmh-research', defaultValue: 'Apr 2025' }),
      gap: t('lk-led-7-gap', { ns: 'c-rmh-research', defaultValue: 'identical' }),
      flag: true,
    },
  ];
}

/** Named `Evidence` rather than `Record` so it doesn't shadow the built-in. */
interface Evidence {
  term: string;
  body: ReactNode[];
}

function getRecord(t: T): Evidence[] {
  return [
    {
      term: t('lk-rec-1-term', { ns: 'c-rmh-research', defaultValue: 'Exit interviews' }),
      body: [
        t('lk-rec-1-body', { ns: 'c-rmh-research',
          defaultValue:
            'Nine of them, each one cordial, each one ending with “I’m not allowed to say where.” Transcripts retained; names withheld, because the people are not the story and never were.',
        }),
      ],
    },
    {
      term: t('lk-rec-2-term', { ns: 'c-rmh-research', defaultValue: 'The farewell cake' }),
      body: [
        t('lk-rec-2-body', { ns: 'c-rmh-research',
          defaultValue:
            'Photographed for morale purposes on the Thursday in question. The photograph is timestamped, and it is the only exhibit in this file we are genuinely proud of.',
        }),
      ],
    },
    {
      term: t('lk-rec-3-term', { ns: 'c-rmh-research', defaultValue: 'Stylesheet diff' }),
      body: [
        <>
          {t('lk-rec-3-a', { ns: 'c-rmh-research', defaultValue: 'Ours and theirs, compared line by line.' })} <b>{t('lk-rec-3-b', { ns: 'c-rmh-research', defaultValue: 'Forty-one per cent' })}</b>{' '}
          {t('lk-rec-3-c', { ns: 'c-rmh-research',
            defaultValue:
              'of their custom-property names match ours, including the one we spelled wrong and never fixed, because fixing it would have broken four pages.',
          })}
        </>,
      ],
    },
    {
      term: t('lk-rec-4-term', { ns: 'c-rmh-research', defaultValue: 'Deleted screenshots' }),
      body: [
        <>
          {t('lk-rec-4-a', { ns: 'c-rmh-research',
            defaultValue: 'Four build screenshots, posted publicly in the autumn, showing our empty-state copy still in frame:',
          })}{' '}
          <em>{t('lk-rec-4-b', { ns: 'c-rmh-research', defaultValue: '“Nothing here yet. That is not a bug, it is an invitation.”' })}</em>
        </>,
        t('lk-rec-4-c', { ns: 'c-rmh-research',
          defaultValue:
            'All four have since been removed. We note this without further comment, in the way people say “without further comment” when they intend the comment to be obvious.',
        }),
      ],
    },
    {
      term: t('lk-rec-5-term', { ns: 'c-rmh-research', defaultValue: 'The off-by-one' }),
      body: [
        t('lk-rec-5-body', { ns: 'c-rmh-research',
          defaultValue:
            'Both character counters permit one grapheme more than they advertise, and both fail on the same emoji. A defect is not a good idea that two teams can independently have. It is a fingerprint.',
        }),
      ],
    },
    {
      term: t('lk-rec-6-term', { ns: 'c-rmh-research', defaultValue: 'No litigation' }),
      body: [
        t('lk-rec-6-body', { ns: 'c-rmh-research',
          defaultValue:
            'We are a personal web platform with a coin economy and eighteen browser games. Litigation is not on the roadmap. A page was on the roadmap. This is the page.',
        }),
      ],
    },
  ];
}

function getElsewhere(t: T): Evidence[] {
  return [
    {
      term: t('lk-else-1-term', { ns: 'c-rmh-research', defaultValue: 'Checkmark mandates' }),
      body: [
        t('lk-else-1-body', { ns: 'c-rmh-research',
          defaultValue:
            'Verification was quietly reassigned from “who you are” to “whose card is on file”, and the public was told this was democratisation. Ours stays free, unpurchasable, and boring, which is the entire job description of verification.',
        }),
      ],
    },
    {
      term: t('lk-else-2-term', { ns: 'c-rmh-research', defaultValue: 'Rate limits' }),
      body: [
        t('lk-else-2-body', { ns: 'c-rmh-research',
          defaultValue:
            'Users were instructed to stand six hundred posts apart for their own protection. The measure appeared overnight, had no author, and was withdrawn without explanation, the three reliable properties of a policy nobody modelled.',
        }),
      ],
    },
    {
      term: t('lk-else-3-term', { ns: 'c-rmh-research', defaultValue: 'The API lockdown' }),
      body: [
        t('lk-else-3-body', { ns: 'c-rmh-research',
          defaultValue:
            'An ecosystem of clients, researchers, and hobby projects was shut in overnight at a price set to make a point. We shipped a scoped developer API instead: keys anyone can request, quotas printed on the page, no negotiation.',
        }),
      ],
    },
    {
      term: t('lk-else-4-term', { ns: 'c-rmh-research', defaultValue: 'Algorithmic suppression' }),
      body: [
        t('lk-else-4-body', { ns: 'c-rmh-research',
          defaultValue:
            'Reach was throttled for posts pointing anywhere else, and the throttle was denied while it was running. Our feed ranks a link away from us exactly as it ranks a link toward us. That is not generosity. It is the floor.',
        }),
      ],
    },
    {
      term: t('lk-else-5-term', { ns: 'c-rmh-research', defaultValue: 'The rebrand' }),
      body: [
        t('lk-else-5-body', { ns: 'c-rmh-research',
          defaultValue:
            'A bird with fifteen years of public recognition was retired in favour of a single letter that was already somebody else’s trademark, twice. Our name is four syllables and still says what the thing is.',
        }),
      ],
    },
    {
      term: t('lk-else-6-term', { ns: 'c-rmh-research', defaultValue: 'Suppression of dissent' }),
      body: [
        t('lk-else-6-body', { ns: 'c-rmh-research',
          defaultValue:
            'The accounts cataloguing all of this were quote-posted into the ground by the account with the most followers on the platform. This page has no followers. It will simply continue to be here.',
        }),
      ],
    },
  ];
}

/** The parts in order: the id each `Part` carries and the name the contents lists and the part wears. */
function getParts(t: T): { id: string; label: string }[] {
  return [
    { id: 'origin', label: t('lk-part-origin', { ns: 'c-rmh-research', defaultValue: 'The Origin' }) },
    { id: 'chronology', label: t('lk-part-chronology', { ns: 'c-rmh-research', defaultValue: 'Chronology' }) },
    { id: 'ledger', label: t('lk-part-ledger', { ns: 'c-rmh-research', defaultValue: 'The Ledger' }) },
    { id: 'coverup', label: t('lk-part-coverup', { ns: 'c-rmh-research', defaultValue: 'The Cover-Up' }) },
    { id: 'record', label: t('lk-part-record', { ns: 'c-rmh-research', defaultValue: 'The Record' }) },
    { id: 'finding', label: t('lk-part-finding', { ns: 'c-rmh-research', defaultValue: 'Findings' }) },
  ];
}

/** Evidence as a record: the term in the margin, its paragraphs in the text column. */
function Evidences({ items }: { items: Evidence[] }) {
  return (
    <DetailList
      rows={items.map((r) => ({
        label: r.term,
        value: (
          <div className="pp-leak-body">
            {r.body.map((p, i) => (
              <p key={i}>{p}</p>
            ))}
          </div>
        ),
      }))}
    />
  );
}

export function CovidPage() {
  const { t } = useTranslation('c-rmh-research');
  const parts = getParts(t);
  const partLabel = (id: string) => parts.find((p) => p.id === id)?.label ?? '';
  const PINS = [
    { id: 'a', x: '26%', y: '24%', label: t('lk-pin-ours', { defaultValue: 'RMH Studios, 4th floor' }) },
    { id: 'b', x: '70%', y: '74%', label: t('lk-pin-theirs', { defaultValue: 'The other platform, 11th floor' }) },
    { id: 'c', x: '48%', y: '49%', label: t('lk-pin-miles', { defaultValue: '0.4 miles' }) },
  ];
  const floor = (n: number | null) =>
    n === null ? t('lk-nine-undisclosed', { defaultValue: 'Floor not disclosed' }) : t('lk-nine-floor', { defaultValue: 'Floor {{n}}', n });
  const departures = [
    { day: 0, floor: 11, team: t('lk-team-1', { defaultValue: 'Radial shell' }) },
    { day: 140, floor: 11, team: t('lk-team-2', { defaultValue: 'Card wheel' }) },
    { day: 152, floor: 11, team: t('lk-team-3', { defaultValue: 'Coin economy' }) },
    { day: 171, floor: 11, team: t('lk-team-4', { defaultValue: 'Sign-in' }) },
    { day: 178, floor: null, team: t('lk-team-5', { defaultValue: 'Composer' }) },
    { day: 236, floor: null, team: t('lk-team-6', { defaultValue: 'Community theming' }) },
    { day: 274, floor: null, team: t('lk-team-7', { defaultValue: 'Feed ranking' }) },
    { day: 318, floor: null, team: t('lk-team-8', { defaultValue: 'Games' }) },
    { day: 365, floor: null, team: t('lk-team-9', { defaultValue: 'Platform' }) },
  ];
  const issued = t('lk-issued-date', { defaultValue: '30 July 2026' });
  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-report-kind', { defaultValue: 'Report' })}
        title={t('lk-title', { defaultValue: 'Feature Leak' })}
        lines={[
          <>
            {t('lk-lede-a', { defaultValue: 'The true origins of' })} <em>{t('lk-lede-b', { defaultValue: 'X' })}</em>
          </>,
        ]}
        typed={t('lk-typed', { defaultValue: 'Case RMH-OPI-2026-0417 · Office of Platform Integrity · Issued 30 July 2026' })}
        actions={<ContentsAct />}
      />

      <ContentsPart items={parts} />

      <Part label={t('lk-figures-aria', { defaultValue: 'Key figures' })} id="figures" wide>
        <Rows numbered>
          {getFigures(t).map((f) => (
            <Row key={f.figure} n={<bdi dir="ltr">{f.figure}</bdi>}>
              <p>{f.label}</p>
            </Row>
          ))}
        </Rows>
      </Part>

      <Part label={partLabel('origin')} id="origin" wide>
        <p className="pp-leak-note">{t('lk-label-exhibits', { defaultValue: 'Exhibits A to F' })}</p>
        <p className="pp-leak-intro">
          {t('lk-origin-a', {
            defaultValue:
              'The “Convergent Evolution” design review, cited repeatedly by their communications team and the trade press to discredit the leak theory, was commissioned by the platform under review to push the preferred narrative that the resemblance',
          })}{' '}
          <em>{t('lk-origin-b', { defaultValue: 'arose naturally' })}</em>
          {t('lk-origin-c', { defaultValue: '.' })}
        </p>
        <Rows ordered numbered>
          {getCase(t).map((claim, i) => (
            <Row key={i} n={String.fromCharCode(65 + i)}>
              <p className="pp-leak-fact">{claim}</p>
            </Row>
          ))}
        </Rows>

        <figure className="pp-leak-plate">
          <div className="pp-leak-mat" dir="ltr">
            <MapPlate />
            {PINS.map((p, i) => (
              <span key={p.id} className="pp-leak-chip" style={{ left: p.x, top: p.y }} aria-hidden="true">
                {i + 1}
              </span>
            ))}
          </div>
          <ol className="pp-leak-key">
            {PINS.map((p) => (
              <li key={p.id}>{p.label}</li>
            ))}
          </ol>
          <figcaption>
            <b>{t('lk-exhibit-f', { defaultValue: 'Exhibit F' })}</b>{' '}
            {t('lk-exhibit-f-cap', { defaultValue: 'Proximity of the two offices. The Office notes that this is walking distance, and that people walk.' })}
          </figcaption>
        </figure>

        <div className="pp-leak-nine">
          <h3 className="pp-leak-h3">{t('lk-nine-h', { defaultValue: 'Nine departures' })}</h3>
          <p>{t('lk-nine-note', { defaultValue: 'Names withheld, because the people are not the story and never were.' })}</p>
          <p>
            <b>5</b> {t('lk-nine-tally', { defaultValue: 'of the nine left inside the first six months, four of them for the same floor.' })}
          </p>
          <Rows ordered numbered>
            {departures.map((d, i) => (
              <Row key={i} n={`E-0${i + 1}`}>
                <p className="pp-leak-team">{d.team}</p>
                <p className="pp-leak-typed">
                  {t('lk-nine-day', { defaultValue: 'Day {{n}}', n: d.day })} · {floor(d.floor)} · {t('lk-nine-withheld', { defaultValue: 'Name withheld' })}{' '}
                  <span className="pp-leak-redact" aria-hidden="true" />
                </p>
              </Row>
            ))}
          </Rows>
        </div>
      </Part>

      <Part label={partLabel('chronology')} id="chronology" wide>
        <p className="pp-leak-note">{t('lk-label-dates', { defaultValue: 'Six dates' })}</p>
        <p className="pp-leak-intro">
          {t('lk-chron-a', {
            defaultValue:
              'This is not a complaint about a person. People are allowed to leave, and the ones who left were excellent, which is precisely why the transfer took so well. It is a complaint about',
          })}{' '}
          <b>{t('lk-chron-b', { defaultValue: 'a timeline' })}</b>
          {t('lk-chron-c', { defaultValue: '.' })}
        </p>
        <Rows ordered numbered>
          {getChronology(t).map((b) => (
            <Row key={b.title} n={b.day}>
              <h3 className="pp-leak-h3">{b.title}</h3>
              <p>{b.body}</p>
            </Row>
          ))}
        </Rows>
      </Part>

      <Part label={partLabel('ledger')} id="ledger" wide>
        <p className="pp-leak-note">{t('lk-label-rows', { defaultValue: 'Seven rows' })}</p>
        <p className="pp-leak-intro">
          {t('lk-ledger-intro', {
            defaultValue:
              'Ship dates, both platforms, in the order the Office received them. The full ledger runs to seventeen rows and is available to anyone who asks.',
          })}
        </p>
        <Table
          caption={t('lk-ledger-cap', { defaultValue: 'The Office draws no conclusion from rows one through six. It draws its entire conclusion from row seven.' })}
          columns={[
            { key: 'feature', label: t('lk-th-feature', { defaultValue: 'Feature' }) },
            { key: 'ours', label: t('lk-th-ours', { defaultValue: 'RMH Studios' }) },
            { key: 'theirs', label: t('lk-th-theirs', { defaultValue: 'The other platform' }) },
            { key: 'gap', label: t('lk-th-gap', { defaultValue: 'Interval' }) },
          ]}
          rows={getLedger(t).map((r) => ({ feature: r.feature, ours: r.ours, theirs: r.theirs, gap: r.flag ? <b>{r.gap}</b> : r.gap }))}
          rowHeader
        />
      </Part>

      <Part label={partLabel('coverup')} id="coverup">
        <p className="pp-leak-note">{t('lk-label-review', { defaultValue: 'One review' })}</p>
        <div className="pp-prose">
          <figure>
            <blockquote>
              {t('lk-cover-quote', {
                defaultValue:
                  '“The resemblance is best understood as convergent evolution. Two teams solved the same problem and arrived independently at the same shape.”',
              })}
            </blockquote>
            <figcaption>
              {t('lk-cover-cap', {
                defaultValue:
                  'An independent design review, commissioned by the platform under review, published in a journal the platform advertises in, written by three authors whose acknowledgements thank the platform.',
              })}
            </figcaption>
          </figure>
          <p>
            <b>{t('lk-cover-a', { defaultValue: 'Convergent evolution does not copy the comment.' })}</b>{' '}
            {t('lk-cover-b', { defaultValue: 'Line 41 of their stylesheet, as shipped, reads' })} <code>/* TODO: ask design why 3deg */</code>
            {t('lk-cover-c', {
              defaultValue:
                '. We know why. We wrote the question, we wrote the TODO, and we never answered it either, but at least when we ask design, design is down the hall.',
            })}
          </p>
        </div>
      </Part>

      <Part label={partLabel('record')} id="record" wide>
        <p className="pp-leak-note">{t('lk-label-exhibits-six', { defaultValue: 'Six exhibits' })}</p>
        <Evidences items={getRecord(t)} />
      </Part>

      <Part label={t('lk-part-else', { defaultValue: 'And Everything Else' })} id="else" wide>
        <p className="pp-leak-note">{t('lk-label-remit', { defaultValue: 'Out of remit' })}</p>
        <p className="pp-leak-intro">
          {t('lk-else-intro', {
            defaultValue:
              'The Office’s remit is the leak. But a finding of this kind is traditionally an opportunity, and we are told it would be strange not to take it.',
          })}
        </p>
        <Evidences items={getElsewhere(t)} />
      </Part>

      <Part label={partLabel('finding')} id="finding">
        <h3 className="pp-leak-h3">{t('lk-finding-h', { defaultValue: 'A lab-adjacent incident remains the most likely origin' })}</h3>
        <div className="pp-prose">
          <p>
            {t('lk-finding-p1a', {
              defaultValue:
                'On the balance of the evidence, the Office concludes that the departure of nine people who knew where everything was is the most probable origin of the product now shipping as X.',
            })}{' '}
            <b>{t('lk-finding-p1b', { defaultValue: 'A natural origin cannot be excluded.' })}</b>{' '}
            {t('lk-finding-p1c', { defaultValue: 'It has simply never been observed.' })}
          </p>
          <p>
            {t('lk-finding-p2', {
              defaultValue:
                'The Office recommends no action. The features are out, the gestures are taught, and the only remedy available to a platform in our position is to keep shipping things worth taking.',
            })}
          </p>
        </div>
        <ActLine>
          <Act href="/">{t('lk-act-copied', { defaultValue: 'See what they copied' })}</Act>
          <Act href="/design">{t('lk-act-design', { defaultValue: 'Read the design language' })}</Act>
        </ActLine>
        <DetailList
          rows={[
            { label: t('lk-meta-issued', { defaultValue: 'Issued' }), value: issued },
            { label: t('lk-meta-case', { defaultValue: 'Case no.' }), value: 'RMH-OPI-2026-0417', typed: true },
            { label: t('lk-meta-class', { defaultValue: 'Classification' }), value: t('lk-meta-class-v', { defaultValue: 'Unrestricted' }) },
            { label: t('lk-meta-peer', { defaultValue: 'Peer review' }), value: t('lk-meta-peer-v', { defaultValue: 'None sought' }) },
          ]}
        />
      </Part>
    </SheetBody>
  );
}

export default CovidPage;
