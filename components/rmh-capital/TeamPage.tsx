/**
 * RMH Capital, Team: text only (no portraits exist, and a picture is never reused).
 *
 * A desktop is two whole screens, then the end panel:
 * 1. The page h1, its lede and the Chair and CEO (one step larger, first and alone) at the left; the section opener
 *    "Operating Committee" and the other nine in a 3x3 grid at the right.
 * 2. The section opener "Business leaders" and the six leaders in a 3x2 grid, then one row of three links.
 * A phone is as many whole screens as the same content needs (the lead, the Chair and one officer; four; four; the
 * leaders three and three with the link row), each filled from the top, rows sized to their content.
 *
 * Each person is named once: name, title in plain muted text, one role line. A leader also carries the business as
 * a text link; the title comes from content/businesses.ts with the brand where one exists. These people are fiction.
 *
 * design.md: section 3 (page title rc-t-display, section openers rc-t-section, the Chair rc-t-title, one name size
 * for the other fifteen), section 6 (a role line is a noun phrase, "and" spelled out), section 8 (text only).
 */
import { useSyncExternalStore } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { businessName, getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';

interface Officer {
  id: string;
  name: string;
  title: string;
  role: string;
}

interface Leader {
  id: BusinessId;
  name: string;
  title: string;
  role: string;
}

const LEADERS: BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/** A phone: the same content is split into more whole screens. */
const PHONE = '(max-width: 819px)';
const subscribe = (onChange: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(PHONE);
  q.addEventListener('change', onChange);
  return () => q.removeEventListener('change', onChange);
};
const isPhone = () =>
  typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia(PHONE).matches;
const never = () => false;

export default function TeamPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const phone = useSyncExternalStore(subscribe, isPhone, never);

  const ocName = t('ax-team-oc', { defaultValue: 'Operating Committee' });
  const leadersName = t('ax-team-leaders', { defaultValue: 'Business leaders' });

  const chair: Officer = {
    id: 'okpara',
    name: t('person-okpara', { defaultValue: 'Adaeze Okpara' }),
    title: t('ax-team-title-ceo', { defaultValue: 'Chair and CEO' }),
    role: t('ax-team-role-ceo-r3', { defaultValue: 'Leads the firm and its Board.' }),
  };
  const others: Officer[] = [
    {
      id: 'lindqvist',
      name: t('person-lindqvist', { defaultValue: 'Tomas Lindqvist' }),
      title: t('title-coo-r3', { defaultValue: 'President and Chief Operating Officer' }),
      role: t('ax-team-role-coo', { defaultValue: 'Operations and the operating plan.' }),
    },
    {
      id: 'castellanos',
      name: t('person-castellanos', { defaultValue: 'Miriam Castellanos' }),
      title: t('title-cfo', { defaultValue: 'Chief Financial Officer' }),
      role: t('ax-team-role-cfo', { defaultValue: 'Capital, liquidity and financial controls.' }),
    },
    {
      id: 'iwasaki',
      name: t('person-iwasaki', { defaultValue: 'Hana Iwasaki' }),
      title: t('title-cro', { defaultValue: 'Chief Risk Officer' }),
      role: t('ax-team-role-cro', { defaultValue: 'Risk across all six businesses.' }),
    },
    {
      id: 'bhattacharya',
      name: t('person-bhattacharya', { defaultValue: 'Priya Bhattacharya' }),
      title: t('title-gc-r3', { defaultValue: 'General Counsel and Chief Legal Officer' }),
      role: t('ax-team-role-gc', { defaultValue: 'Legal and corporate governance.' }),
    },
    {
      id: 'haddad',
      name: t('person-haddad', { defaultValue: 'Nadia Haddad' }),
      title: t('title-cco-compliance', { defaultValue: 'Chief Compliance Officer' }),
      role: t('ax-team-role-cco', { defaultValue: 'Compliance and surveillance.' }),
    },
    {
      id: 'barakat',
      name: t('person-barakat', { defaultValue: 'Yusuf Barakat' }),
      title: t('title-cclo', { defaultValue: 'Chief Client Officer' }),
      role: t('ax-team-role-cclo', { defaultValue: 'Client relationships across the firm.' }),
    },
    {
      id: 'mwangi',
      name: t('person-mwangi', { defaultValue: 'Samuel Mwangi' }),
      title: t('title-cto', { defaultValue: 'Chief Technology Officer' }),
      role: t('ax-team-role-cto-r4', { defaultValue: 'Technology, data and cybersecurity.' }),
    },
    {
      id: 'marchetti',
      name: t('person-marchetti', { defaultValue: 'Giulia Marchetti' }),
      title: t('title-cso', { defaultValue: 'Chief Strategy Officer' }),
      role: t('ax-team-role-cso', { defaultValue: 'Strategy and the three regions.' }),
    },
    {
      id: 'rahimi',
      name: t('person-rahimi', { defaultValue: 'Farid Rahimi' }),
      title: t('title-cpo', { defaultValue: 'Chief People Officer' }),
      role: t('ax-team-role-cpo', { defaultValue: 'Hiring and development.' }),
    },
  ];

  const roles: Record<BusinessId, string> = {
    'venture-capital': t('ax-team-brole-vc', { defaultValue: 'Funds companies from the first check.' }),
    'corporate-banking': t('ax-team-brole-cb', { defaultValue: 'Lends to companies and manages their cash.' }),
    'investment-banking': t('ax-team-brole-ib', { defaultValue: 'Advises on mergers, listings and financings.' }),
    markets: t('ax-team-brole-mk', { defaultValue: 'Underwrites and trades stocks and bonds.' }),
    'management-consulting': t('ax-team-brole-mc', {
      defaultValue: 'Advises management on strategy and operations.',
    }),
    'private-equity': t('ax-team-brole-pe', { defaultValue: 'Buys companies and builds them.' }),
  };
  const leaders: Leader[] = LEADERS.map((id) => {
    const biz = getBusiness(t, id);
    return { id, name: biz.leader.name, title: biz.leader.title, role: roles[id] };
  });

  const officer = (o: Officer) => (
    <li key={o.id} className="rc-team-person">
      <h3 className="rc-t-name rc-team-name">{o.name}</h3>
      <p className="rc-team-title">{o.title}</p>
      <p className="rc-team-role">{o.role}</p>
    </li>
  );
  const leader = (l: Leader) => (
    <li key={l.id} className="rc-team-person">
      <h3 className="rc-t-name rc-team-name">{l.name}</h3>
      <p className="rc-team-title">{l.title}</p>
      <p className="rc-team-role">{l.role}</p>
      <CapLink to={`/rmh-capital/businesses/${l.id}`} className="rc-link rc-team-biz">
        {businessName(t, l.id)}
      </CapLink>
    </li>
  );

  const h1 = (
    <Ink as="h1" id="rc-team-title" className="rc-t-display rc-team-h1">
      {t('ax-team-title', { defaultValue: 'Team' })}
    </Ink>
  );
  const lede = (
    <p className="rc-t-head rc-team-lede">
      {t('ax-team-lede', { defaultValue: 'The people who lead RMH Capital and its six businesses.' })}
    </p>
  );
  const ocHeading = (
    <Ink as="h2" id="rc-team-oc" className="rc-t-section rc-team-h2">
      {ocName}
    </Ink>
  );
  const chairBlock = (
    <div className="rc-team-chair">
      <h3 className="rc-t-title rc-team-chair-name">{chair.name}</h3>
      <p className="rc-team-title">{chair.title}</p>
      <p className="rc-team-role">{chair.role}</p>
    </div>
  );
  const leadersHeading = (
    <Ink as="h2" id="rc-team-leaders" className="rc-t-section rc-team-h2">
      {leadersName}
    </Ink>
  );
  const links: ReactNode = (
    <nav aria-label={t('ax-team-next', { defaultValue: 'Read next' })} className="rc-actions rc-team-links">
      <Cta to="/rmh-capital/platform" variant="line">
        {t('nav-platform', { defaultValue: 'Our platform' })}
      </Cta>
      <Cta to="/rmh-capital/history" variant="line">
        {t('nav-history', { defaultValue: 'History' })}
      </Cta>
      <Cta to="/rmh-capital/contact" variant="line">
        {t('contact-us', { defaultValue: 'Contact us' })}
      </Cta>
    </nav>
  );

  if (!phone) {
    return (
      <Tape axis={{ label: axes.team }} className="rc-team">
        <Panel size="screen" className="rc-team-screen" labelledBy="rc-team-title" tick={ocName}>
          <div className="rc-team-oc">
            <div className="rc-team-intro">
              {h1}
              {lede}
              {chairBlock}
            </div>
            <div className="rc-team-group">
              {ocHeading}
              <ul className="rc-team-grid">{others.map(officer)}</ul>
            </div>
          </div>
        </Panel>
        <Panel size="screen" className="rc-team-screen" labelledBy="rc-team-leaders" tick={leadersName}>
          <div className="rc-team-group">
            {leadersHeading}
            <ul className="rc-team-grid rc-team-grid--leaders">{leaders.map(leader)}</ul>
          </div>
          {links}
        </Panel>
      </Tape>
    );
  }

  const range = (from: string, to: string) =>
    t('ax-team-range-r5', { defaultValue: '{{from}} to {{to}}', from, to });
  const surname = (n: string) => n.split(' ').slice(-1)[0] ?? n;
  const ocB = others.slice(1, 5);
  const ocC = others.slice(5);
  const lA = leaders.slice(0, 3);
  const lB = leaders.slice(3);
  return (
    <Tape axis={{ label: axes.team }} className="rc-team">
      <Panel size="screen" className="rc-team-screen" labelledBy="rc-team-title" tick={ocName}>
        {h1}
        {lede}
        {ocHeading}
        {chairBlock}
        <ul className="rc-team-grid">{others.slice(0, 1).map(officer)}</ul>
      </Panel>
      <Panel
        size="screen"
        className="rc-team-screen"
        label={ocName}
        tick={range(surname(ocB[0]!.name), surname(ocB[ocB.length - 1]!.name))}
      >
        <ul className="rc-team-grid">{ocB.map(officer)}</ul>
      </Panel>
      <Panel
        size="screen"
        className="rc-team-screen"
        label={ocName}
        tick={range(surname(ocC[0]!.name), surname(ocC[ocC.length - 1]!.name))}
      >
        <ul className="rc-team-grid">{ocC.map(officer)}</ul>
      </Panel>
      <Panel size="screen" className="rc-team-screen" labelledBy="rc-team-leaders" tick={leadersName}>
        {leadersHeading}
        <ul className="rc-team-grid rc-team-grid--leaders">{lA.map(leader)}</ul>
      </Panel>
      <Panel
        size="screen"
        className="rc-team-screen"
        label={leadersName}
        tick={range(businessName(t, lB[0]!.id), businessName(t, lB[lB.length - 1]!.id))}
      >
        <ul className="rc-team-grid rc-team-grid--leaders">{lB.map(leader)}</ul>
        {links}
      </Panel>
    </Tape>
  );
}
