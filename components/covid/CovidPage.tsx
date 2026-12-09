import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Arrow, Crumbs } from '@/components/rmh-research/shared';
import { roman } from '@/components/rmh-research/ornament';

/**
 * /rmh-research/reports/feature-leak — "Feature Leak: The True Origins of X".
 *
 * An RMH Research report, set in the folio: a vellum leaf with the case's key figures and contents, one walnut scene (the
 * light-box table: the five numbered facts as prints on a back-lit table, the map plate of the two offices, and the nine
 * departures as a contact strip), then the chronology, the ledger, the cover-up and the record on vellum, and the finding.
 * It was the standalone /covid page, which redirects here, and it lost its own masthead, ticker and footer when it came
 * inside the site's chrome.
 *
 * MAINTAINERS: everything on this page is fiction, in the same in-universe register as /rmh-capital and /rmh-pmc — the
 * office, the case number, the exhibits, the ledger dates and the nine departures were written for the bit. It is played
 * entirely straight by editorial choice: the parody notice, the disclosure FAQ and the footer disclaimer were removed on
 * request. Keep the one hard rule that remains — no real person is ever named or depicted here (docs/people.md §4).
 *
 * Design: `components/rmh-research/pages/leak.css`, prefix `lk-`, on the folio's tokens. Tint: vermilion earth.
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
    <svg className="lk-map" viewBox="0 0 1600 720" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <rect className="lk-map-ground" width="1600" height="720" />
      {/* the water */}
      <path className="lk-map-water" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760 L1600 760 L1600 -40 Z" />
      <path className="lk-map-shore" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760" />
      {/* blocks — rotated a few degrees so the street grid isn't axis-aligned */}
      <g className="lk-map-blocks" transform="rotate(-7 800 360)">
        {BLOCKS.map((b, i) => (
          <rect key={i} x={b.x} y={b.y} width={b.w} height={b.h} opacity={b.o} />
        ))}
      </g>
      {/* the connector between the two sites */}
      <line className="lk-map-route" x1="416" y1="173" x2="1120" y2="533" />
      <circle className="lk-map-pin" cx="416" cy="173" r="15" />
      <circle className="lk-map-pin" cx="1120" cy="533" r="15" />
    </svg>
  );
}

/* ── Content ───────────────────────────────────────────────────────────────── */

const FIGURES: { figure: string; label: string }[] = [
  { figure: '01', label: 'index case — one departing engineer, one Thursday afternoon' },
  { figure: '17', label: 'RMH features that surfaced on a rival platform within nine months' },
  { figure: '09', label: 'staff who left for a company that had never heard of us' },
  { figure: '00', label: 'citations, credits, or thank-you notes received to date' },
];

/* The five numbered claims, in the clipped register of the page being
   parodied: one assertion each, emphasis in italics. */
const CASE: ReactNode[] = [
  <>
    The product possesses a design characteristic that is <em>not found in nature</em> — a
    three-degree card rake that no team has ever arrived at on its own.
  </>,
  <>
    Data shows that all seventeen affected features stem from{' '}
    <em>a single introduction into their codebase</em>. This runs contrary to previous copycat
    episodes, where there were multiple spillover events.
  </>,
  <>
    <em>San Francisco is home to the industry’s foremost engagement laboratory</em>, which has a
    history of conducting gain-of-function retention research at inadequate design-safety levels.
  </>,
  <>
    Engineers at that laboratory were <em>shipping RMH-like symptoms in the autumn of last year</em>
    , months before any of it was announced.
  </>,
  <>
    By nearly all measures of design, if there were evidence of independent origin{' '}
    <em>it would have already surfaced</em>. But it hasn’t.
  </>,
];

interface Beat {
  day: string;
  title: string;
  body: string;
}

const CHRONOLOGY: Beat[] = [
  {
    day: 'Day 0',
    title: 'Index case',
    body: 'A senior front-end engineer on the radial shell team accepts an offer from a company that, at the time, did not have a design system. We wished them well. We still do. We simply also kept a calendar.',
  },
  {
    day: 'Day 1 – 89',
    title: 'Incubation',
    body: 'No outward symptoms. Two commits to a private repository named north-star-v2, a name chosen by somebody who has never had to explain a name to a court.',
  },
  {
    day: 'Day 90',
    title: 'First symptoms',
    body: 'A rounded corner appears where a square corner had been for eleven years. Nobody on their design team claims it. Nobody on ours is surprised.',
  },
  {
    day: 'Day 140',
    title: 'Community spread',
    body: 'Four more engineers depart inside six weeks, three of them to the same floor of the same building. Recruiters call this “the market”. We call it the market, on our floor, holding our floor plan.',
  },
  {
    day: 'Day 210',
    title: 'Sustained transmission',
    body: 'The radial hub ships under a different name with a different easing curve and the same defect: a one-frame flash on first open that only occurs if you copied the animation instead of writing it.',
  },
  {
    day: 'Day 400',
    title: 'Endemic',
    body: 'Their onboarding now teaches our gestures to people who have never heard of us. That is the clinical definition of endemic. It is also the commercial definition of losing.',
  },
];

interface Row {
  feature: string;
  ours: string;
  theirs: string;
  gap: string;
  flag?: boolean;
}

const LEDGER: Row[] = [
  { feature: 'Radial navigation hub', ours: 'Mar 2024', theirs: 'Nov 2024', gap: '8 months' },
  { feature: 'Card-wheel timeline', ours: 'Jun 2024', theirs: 'Feb 2025', gap: '8 months' },
  { feature: 'Coin economy with tipping', ours: 'Sep 2023', theirs: 'Aug 2025', gap: '23 months' },
  { feature: 'Long-form composer', ours: 'Jan 2024', theirs: 'Jun 2024', gap: '5 months' },
  { feature: 'Passkey-first sign-in', ours: 'Feb 2025', theirs: 'Oct 2025', gap: '8 months' },
  { feature: 'Per-community theming', ours: 'Nov 2024', theirs: 'Jul 2025', gap: '8 months' },
  {
    feature: 'Off-by-one in the character counter',
    ours: 'Apr 2024',
    theirs: 'Apr 2025',
    gap: 'identical',
    flag: true,
  },
];

/** Named `Evidence` rather than `Record` so it doesn't shadow the built-in. */
interface Evidence {
  term: string;
  body: ReactNode[];
}

const RECORD: Evidence[] = [
  {
    term: 'Exit interviews',
    body: [
      <>
        Nine of them, each one cordial, each one ending with “I’m not allowed to say where.”
        Transcripts retained; names withheld, because the people are not the story and never were.
      </>,
    ],
  },
  {
    term: 'The farewell cake',
    body: [
      <>
        Photographed for morale purposes on the Thursday in question. The photograph is timestamped,
        and it is the only exhibit in this file we are genuinely proud of.
      </>,
    ],
  },
  {
    term: 'Stylesheet diff',
    body: [
      <>
        Ours and theirs, compared line by line. <b>Forty-one per cent</b> of their custom-property
        names match ours — including the one we spelled wrong and never fixed, because fixing it
        would have broken four pages.
      </>,
    ],
  },
  {
    term: 'Deleted screenshots',
    body: [
      <>
        Four build screenshots, posted publicly in the autumn, showing our empty-state copy still in
        frame: <em>“Nothing here yet. That is not a bug, it is an invitation.”</em>
      </>,
      <>
        All four have since been removed. We note this without further comment, in the way people
        say “without further comment” when they intend the comment to be obvious.
      </>,
    ],
  },
  {
    term: 'The off-by-one',
    body: [
      <>
        Both character counters permit one grapheme more than they advertise, and both fail on the
        same emoji. A defect is not a good idea that two teams can independently have. It is a
        fingerprint.
      </>,
    ],
  },
  {
    term: 'No litigation',
    body: [
      <>
        We are a personal web platform with a coin economy and eighteen browser games. Litigation is
        not on the roadmap. A page was on the roadmap. This is the page.
      </>,
    ],
  },
];

const ELSEWHERE: Evidence[] = [
  {
    term: 'Checkmark mandates',
    body: [
      <>
        Verification was quietly reassigned from “who you are” to “whose card is on file”, and the
        public was told this was democratisation. Ours stays free, unpurchasable, and boring — which
        is the entire job description of verification.
      </>,
    ],
  },
  {
    term: 'Rate limits',
    body: [
      <>
        Users were instructed to stand six hundred posts apart for their own protection. The measure
        appeared overnight, had no author, and was withdrawn without explanation — the three
        reliable properties of a policy nobody modelled.
      </>,
    ],
  },
  {
    term: 'The API lockdown',
    body: [
      <>
        An ecosystem of clients, researchers, and hobby projects was shut in overnight at a price
        set to make a point. We shipped a scoped developer API instead: keys anyone can request,
        quotas printed on the page, no negotiation.
      </>,
    ],
  },
  {
    term: 'Algorithmic suppression',
    body: [
      <>
        Reach was throttled for posts pointing anywhere else, and the throttle was denied while it
        was running. Our feed ranks a link away from us exactly as it ranks a link toward us. That
        is not generosity. It is the floor.
      </>,
    ],
  },
  {
    term: 'The rebrand',
    body: [
      <>
        A bird with fifteen years of public recognition was retired in favour of a single letter
        that was already somebody else’s trademark, twice. Our name is four syllables and still says
        what the thing is.
      </>,
    ],
  },
  {
    term: 'Suppression of dissent',
    body: [
      <>
        The accounts cataloguing all of this were quote-posted into the ground by the account with
        the most followers on the platform. This page has no followers. It will simply continue to
        be here.
      </>,
    ],
  },
];

const NAV: { href: string; label: string }[] = [
  { href: '#origin', label: 'The Origin' },
  { href: '#chronology', label: 'Chronology' },
  { href: '#ledger', label: 'The Ledger' },
  { href: '#coverup', label: 'The Cover-Up' },
  { href: '#record', label: 'The Record' },
  { href: '#finding', label: 'Findings' },
];

const SHARE_URL = 'https://rmhstudios.com/rmh-research/reports/feature-leak';
const SHARE_TEXT =
  'Feature Leak: The True Origins of X — a finding from the RMH Office of Platform Integrity';

const SHARE: { label: string; href: string; path: string }[] = [
  {
    label: 'Share on Facebook',
    href: `https://www.facebook.com/sharer/sharer.php?u=${encodeURIComponent(SHARE_URL)}`,
    path: 'M13.5 21v-7.2h2.6l.4-3h-3V8.9c0-.9.3-1.5 1.5-1.5h1.6V4.7c-.3 0-1.2-.1-2.3-.1-2.3 0-3.9 1.4-3.9 4v2.2H7.9v3h2.5V21z',
  },
  {
    label: 'Share on X',
    href: `https://twitter.com/intent/tweet?url=${encodeURIComponent(SHARE_URL)}&text=${encodeURIComponent(SHARE_TEXT)}`,
    path: 'M18.9 2H22l-7.5 8.6L23 22h-6.8l-5-6.6L5.3 22H2l8-9.2L1.5 2h7l4.5 6zM17 20h1.7L7.1 3.8H5.3z',
  },
  {
    label: 'Share on LinkedIn',
    href: `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(SHARE_URL)}`,
    path: 'M4.98 3.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM3 9h4v12H3zM9 9h3.8v1.7h.05c.53-1 1.83-2.05 3.77-2.05 4.03 0 4.78 2.65 4.78 6.1V21H17.4v-5.3c0-1.27-.02-2.9-1.77-2.9s-2.04 1.38-2.04 2.8V21H9z',
  },
  {
    label: 'Share by email',
    href: `mailto:?subject=${encodeURIComponent('Feature Leak: The True Origins of X')}&body=${encodeURIComponent(`${SHARE_TEXT}\n\n${SHARE_URL}`)}`,
    path: 'M3 5h18a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zm9 8L4.2 7.2v.1L12 13l7.8-5.7v-.1z',
  },
];

function Share() {
  return (
    <ul className="lk-share">
      {SHARE.map((s) => (
        <li key={s.label}>
          <a href={s.href} target="_blank" rel="noopener noreferrer" aria-label={s.label}>
            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <path d={s.path} />
            </svg>
          </a>
        </li>
      ))}
    </ul>
  );
}

function Rows({ items }: { items: Evidence[] }) {
  return (
    <div className="lk-rows">
      {items.map((r) => (
        <div className="lk-row" key={r.term}>
          <p className="lk-row-term">{r.term}</p>
          <div>
            {r.body.map((p, i) => (
              <p className="lk-row-body" key={i}>
                {p}
              </p>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

export function CovidPage() {
  const { t } = useTranslation('c-rmh-research');
  const PINS = [
    { id: 'a', x: '26%', y: '24%', label: t('lk-pin-ours', { defaultValue: 'RMH Studios, 4th floor' }) },
    { id: 'b', x: '58%', y: '74%', label: t('lk-pin-theirs', { defaultValue: 'The other platform, 11th floor' }) },
    { id: 'c', x: '40%', y: '46%', label: t('lk-pin-miles', { defaultValue: '0.4 miles' }) },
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
  return (
    <div className="lk">
      <header className="lk-head" aria-labelledby="cvd-title">
        <Crumbs
          items={[
            { label: t('nav-archive', { defaultValue: 'Archive' }), to: '/rmh-research/archive' },
            { label: t('lk-crumb', { defaultValue: 'Feature leak' }) },
          ]}
        />
        <p className="kicker lk-kicker">Case RMH-OPI-2026-0417 · Office of Platform Integrity</p>
        <h1 className="lk-h1 settle-title" id="cvd-title">
          Feature Leak
        </h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="lk-sub">
          The true origins of <em>X</em>
        </p>
        <dl className="lk-figures" aria-label={t('lk-figures-aria', { defaultValue: 'Key figures' })}>
          {FIGURES.map((f) => (
            <div key={f.figure}>
              <dt>{f.label}</dt>
              <dd className="num"><bdi dir="ltr">{f.figure}</bdi></dd>
            </div>
          ))}
        </dl>
        <nav className="lk-toc" aria-label={t('lk-toc-aria', { defaultValue: 'Sections of this finding' })}>
          <ol>
            {NAV.map((n, i) => (
              <li key={n.href}>
                <a href={n.href}>
                  <span>{n.label}</span>
                  <span className="lk-lead" aria-hidden="true" />
                  <span className="lk-toc-no">{roman(i + 1)}</span>
                </a>
              </li>
            ))}
          </ol>
        </nav>
        <div className="lk-sharebar">
          <span className="lk-sharebar-k">{t('lk-share-k', { defaultValue: 'Share this finding' })}</span>
          <Share />
        </div>
      </header>

      {/* ─── The light-box table: the origin ────────────────────────── */}
      <section id="origin" className="lk-band walnut" aria-labelledby="cvd-origin">
        <div className="lk-table">
          <div className="lk-table-head">
            <p className="kicker lk-label">{t('lk-label-exhibits', { defaultValue: 'Exhibits A to F' })}</p>
            <h2 className="lk-h2" id="cvd-origin">
              The Origin
            </h2>
            <p className="lk-intro">
              The “Convergent Evolution” design review — cited repeatedly by their communications team and the trade press to
              discredit the leak theory — was commissioned by the platform under review to push the preferred narrative that the
              resemblance <em>arose naturally</em>.
            </p>
          </div>
          <ol className="lk-facts">
            {CASE.map((claim, i) => (
              <li key={i} className="lk-fact">
                <span className="lk-callout num" aria-hidden="true">
                  {String.fromCharCode(65 + i)}
                </span>
                <p>{claim}</p>
              </li>
            ))}
          </ol>

          <figure className="lk-plate folio-print">
            <div className="folio-mat lk-plate-mat">
              <MapPlate />
              {PINS.map((p, i) => (
                <span key={p.id} className="lk-chip" style={{ insetInlineStart: p.x, top: p.y }}>
                  <span className="lk-chip-n" aria-hidden="true">
                    {i + 1}
                  </span>
                  <span className="lk-chip-t">{p.label}</span>
                </span>
              ))}
            </div>
            <ol className="lk-key" aria-hidden="true">
              {PINS.map((p) => (
                <li key={p.id}>{p.label}</li>
              ))}
            </ol>
            <figcaption className="folio-cap">
              <b>{t('lk-exhibit-f', { defaultValue: 'Exhibit F' })}</b>
              {t('lk-exhibit-f-cap', { defaultValue: 'Proximity of the two offices. The Office notes that this is walking distance, and that people walk.' })}
            </figcaption>
          </figure>

          <div className="lk-nine">
            <h3 className="lk-h3">{t('lk-nine-h', { defaultValue: 'Nine departures' })}</h3>
            <p className="lk-nine-note">
              {t('lk-nine-note', { defaultValue: 'Names withheld, because the people are not the story and never were.' })}
            </p>
            <p className="lk-nine-tally">
              <span className="num lk-nine-n">5</span> {t('lk-nine-tally', { defaultValue: 'of the nine left inside the first six months, four of them for the same floor.' })}
            </p>
            <ol className="lk-strip">
              {departures.map((d, i) => (
                <li key={i} className="lk-frame">
                  <span className="lk-frame-no">E-0{i + 1}</span>
                  <span className="lk-frame-day">{t('lk-nine-day', { defaultValue: 'Day {{n}}', n: d.day })}</span>
                  <span className="lk-redact" aria-hidden="true" />
                  <span className="lk-frame-k">{t('lk-nine-withheld', { defaultValue: 'Name withheld' })}</span>
                  <span className="lk-frame-team">{d.team}</span>
                  <span className="lk-frame-k">{floor(d.floor)}</span>
                </li>
              ))}
            </ol>
          </div>
        </div>
      </section>

      {/* ─── Chronology ─────────────────────────────────────────────── */}
      <section id="chronology" className="lk-sec" aria-labelledby="cvd-chronology">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-dates', { defaultValue: 'Six dates' })}</p>
          <h2 className="lk-h2" id="cvd-chronology">
            The Chronology
          </h2>
          <p className="lk-intro">
            This is not a complaint about a person. People are allowed to leave, and the ones who left were excellent — which is
            precisely why the transfer took so well. It is a complaint about <b>a timeline</b>.
          </p>
          <ol className="lk-chron">
            {CHRONOLOGY.map((b) => (
              <li key={b.day}>
                <span className="lk-chron-day">{b.day}</span>
                <div>
                  <h3 className="lk-h3">{b.title}</h3>
                  <p>{b.body}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      </section>

      {/* ─── The ledger ─────────────────────────────────────────────── */}
      <section id="ledger" className="lk-sec lk-sec--inset" aria-labelledby="cvd-ledger">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-rows', { defaultValue: 'Seven rows' })}</p>
          <h2 className="lk-h2" id="cvd-ledger">
            The Ledger
          </h2>
          <p className="lk-intro">
            Ship dates, both platforms, in the order the Office received them. The full ledger runs to seventeen rows and is
            available to anyone who asks.
          </p>
          <div className="lk-ledger-wrap" role="region" aria-label={t('lk-ledger-aria', { defaultValue: 'Feature ledger' })} tabIndex={0}>
            <table className="lk-ledger">
              <caption>{t('lk-ledger-cap', { defaultValue: 'The Office draws no conclusion from rows one through six. It draws its entire conclusion from row seven.' })}</caption>
              <thead>
                <tr>
                  <th scope="col">{t('lk-th-feature', { defaultValue: 'Feature' })}</th>
                  <th scope="col">{t('lk-th-ours', { defaultValue: 'RMH Studios' })}</th>
                  <th scope="col">{t('lk-th-theirs', { defaultValue: 'The other platform' })}</th>
                  <th scope="col">{t('lk-th-gap', { defaultValue: 'Interval' })}</th>
                </tr>
              </thead>
              <tbody>
                {LEDGER.map((r) => (
                  <tr key={r.feature} data-flag={r.flag ? '' : undefined}>
                    <th scope="row">{r.feature}</th>
                    <td>{r.ours}</td>
                    <td>{r.theirs}</td>
                    <td className="lk-gap">{r.flag ? <span aria-hidden="true">▲ </span> : null}{r.gap}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* ─── The cover-up ───────────────────────────────────────────── */}
      <section id="coverup" className="lk-sec" aria-labelledby="cvd-coverup">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-review', { defaultValue: 'One review' })}</p>
          <h2 className="lk-h2" id="cvd-coverup">
            The Cover-Up
          </h2>
          <figure className="lk-pull">
            <blockquote>
              “The resemblance is best understood as convergent evolution: two teams solving the same problem, arriving
              independently at the same shape.”
            </blockquote>
            <figcaption>
              — An independent design review, commissioned by the platform under review, published in a journal the platform
              advertises in, written by three authors whose acknowledgements thank the platform.
            </figcaption>
          </figure>
          <p className="lk-rebuttal">
            <b>Convergent evolution does not copy the comment.</b> Line 41 of their stylesheet, as shipped, reads{' '}
            <code>/* TODO: ask design why 3deg */</code>. We know why. We wrote the question, we wrote the TODO, and we never
            answered it either — but at least when we ask design, design is down the hall.
          </p>
        </div>
      </section>

      {/* ─── The record ─────────────────────────────────────────────── */}
      <section id="record" className="lk-sec lk-sec--inset" aria-labelledby="cvd-record">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-exhibits-six', { defaultValue: 'Six exhibits' })}</p>
          <h2 className="lk-h2" id="cvd-record">
            The Record
          </h2>
          <Rows items={RECORD} />
        </div>
      </section>

      {/* ─── Everything else ────────────────────────────────────────── */}
      <section className="lk-sec" aria-labelledby="cvd-else">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-remit', { defaultValue: 'Out of remit' })}</p>
          <h2 className="lk-h2" id="cvd-else">
            And Everything Else
          </h2>
          <p className="lk-intro">
            The Office’s remit is the leak. But a finding of this kind is traditionally an opportunity, and we are told it would be
            strange not to take it.
          </p>
          <Rows items={ELSEWHERE} />
        </div>
      </section>

      {/* ─── The finding ────────────────────────────────────────────── */}
      <section id="finding" className="lk-finding" aria-labelledby="cvd-conclusion">
        <div className="lk-wrap">
          <p className="kicker lk-label">{t('lk-label-findings', { defaultValue: 'Findings' })}</p>
          <h2 className="lk-h2 lk-h2--finding" id="cvd-conclusion">
            A lab-adjacent incident remains the most likely origin
          </h2>
          <span className="folio-rule" aria-hidden="true" />
          <div className="lk-finding-body">
            <p>
              On the balance of the evidence, the Office concludes that the departure of nine people who knew where everything was
              is the most probable origin of the product now shipping as X. <b>A natural origin cannot be excluded.</b> It has
              simply never been observed.
            </p>
            <p>
              The Office recommends no action. The features are out, the gestures are taught, and the only remedy available to a
              platform in our position is to keep shipping things worth taking.
            </p>
          </div>
          <div className="actions">
            <a className="btn" href="/">
              See what they copied
              <Arrow />
            </a>
            <a className="btn-quiet" href="/design">
              Read the design language
            </a>
          </div>
          <dl className="lk-docmeta">
            <div>
              <dt>Issued</dt>
              <dd>30 July 2026</dd>
            </div>
            <div>
              <dt>Case no.</dt>
              <dd>RMH-OPI-2026-0417</dd>
            </div>
            <div>
              <dt>Classification</dt>
              <dd>Unrestricted</dd>
            </div>
            <div>
              <dt>Peer review</dt>
              <dd>None sought</dd>
            </div>
          </dl>
        </div>
      </section>
    </div>
  );
}

export default CovidPage;
