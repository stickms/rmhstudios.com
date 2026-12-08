/**
 * RMH Ladder's addresses. The front pages (`FRONT_PAGES`) are the public site; everything else under /rmhladder is
 * the working app, whose tabs are gated by who is reading: everyone sees Jobs, a signed-in member sees their own
 * desk, an admin also sees the operations pages. The layout reads these lists; so do the nav-label test and the
 * menu overlay.
 */
import {
  Bell,
  BriefcaseBusiness,
  Building2,
  ChartColumn,
  FileText,
  Gauge,
  GitPullRequestArrow,
  Handshake,
  Scale,
  Settings,
  ShieldCheck,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { isFrontPage } from '@/lib/rmhladder/front-pages';

export { FRONT_PAGES, isFrontPage, type FrontPage } from '@/lib/rmhladder/front-pages';

export type NavItem = { label: string; to: string; icon: LucideIcon };

export const PUBLIC_NAV: NavItem[] = [{ label: 'Jobs', to: '/rmhladder/jobs', icon: BriefcaseBusiness }];

export const PERSONAL_NAV: NavItem[] = [
  { label: 'Resume', to: '/rmhladder/resume', icon: FileText },
  { label: 'Referrals', to: '/rmhladder/referrals', icon: Handshake },
  { label: 'Pipeline', to: '/rmhladder/pipeline', icon: GitPullRequestArrow },
  { label: 'Offers', to: '/rmhladder/offers', icon: Scale },
  { label: 'Insights', to: '/rmhladder/insights', icon: ChartColumn },
  { label: 'Alerts', to: '/rmhladder/alerts', icon: Bell },
  { label: 'Settings', to: '/rmhladder/settings', icon: Settings },
];

export const ADMIN_NAV: NavItem[] = [
  { label: 'Review', to: '/rmhladder/review', icon: ShieldCheck },
  { label: 'Companies', to: '/rmhladder/companies', icon: Building2 },
  { label: 'Health', to: '/rmhladder/health', icon: Gauge },
];

/** Whether a pathname is part of the public front (the landing or a front page) rather than the working app. */
export function isFrontPath(pathname: string): boolean {
  const p = pathname.replace(/\/+$/, '');
  if (p === '/rmhladder') return true;
  const m = /^\/rmhladder\/([^/]+)$/.exec(p);
  return m ? isFrontPage(m[1]!) : false;
}

const JOB_DETAIL = /^\/rmhladder\/jobs\/.+/;

/**
 * Pages that carry their own ground, type and title below the bar (the redesigned desk pages). They get the dark desk
 * strip of tabs and nothing else from the app frame; the pages still on the older frame keep its title and parchment.
 */
const OWN_GROUND = /^\/rmhladder\/(jobs|pipeline|offers|referrals)(\/|$)/;

export function ownsItsGround(pathname: string): boolean {
  return OWN_GROUND.test(pathname.replace(/\/+$/, '') + '/');
}

export function isJobDetailPath(pathname: string): boolean {
  return JOB_DETAIL.test(pathname);
}

/** The app tab a pathname belongs to, if any. */
export function activeAppTab(pathname: string, items: NavItem[]): NavItem | undefined {
  return items.find(({ to }) => pathname === to || pathname.startsWith(`${to}/`));
}

/**
 * Which of the rail mark's seven rungs a page lights (the stage of the pipeline it serves, counted from the foot).
 * The four front pages and the staff pages light none; 0 means "no rung".
 */
export function litRung(pathname: string): number {
  const p = pathname.replace(/\/+$/, '');
  const stage: Record<string, number> = {
    '/rmhladder/jobs': 1,
    '/rmhladder/resume': 2,
    '/rmhladder/settings': 2,
    '/rmhladder/alerts': 3,
    '/rmhladder/pipeline': 4,
    '/rmhladder/referrals': 5,
    '/rmhladder/insights': 6,
    '/rmhladder/offers': 7,
  };
  for (const [to, rung] of Object.entries(stage)) {
    if (p === to || p.startsWith(`${to}/`)) return rung;
  }
  return 0;
}
